//! User-initiated permission requests. The application owns all manifest declarations.
mod bridge;
#[cfg(any(
    windows,
    target_os = "freebsd",
    all(target_os = "linux", not(target_env = "ohos"))
))]
mod desktop;
#[cfg(target_env = "ohos")]
pub mod ohos;
use anyhow::{Result, ensure};
use maui_plugin::Services;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Permission<'a> {
    Calendar,
    Camera,
    Contacts,
    Location,
    LocationAlways,
    LocationWhenInUse,
    MediaLibrary,
    Microphone,
    Phone,
    Photos,
    PhotosAddOnly,
    Reminders,
    Sensors,
    Sms,
    Speech,
    Storage,
    IgnoreBatteryOptimizations,
    Notification,
    AccessMediaLocation,
    ActivityRecognition,
    Bluetooth,
    ManageExternalStorage,
    SystemAlertWindow,
    RequestInstallPackages,
    AppTrackingTransparency,
    CriticalAlerts,
    AccessNotificationPolicy,
    BluetoothScan,
    BluetoothAdvertise,
    BluetoothConnect,
    NearbyWifiDevices,
    Videos,
    Audio,
    ScheduleExactAlarm,
    SensorsAlways,
    CalendarWriteOnly,
    CalendarFullAccess,
    Assistant,
    BackgroundRefresh,
    AccessLocalNetwork,
    /// Use a platform identifier, including any ohos.permission.* declaration.
    #[serde(untagged)]
    Native(&'a str),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Denied,
    Granted,
    Restricted,
    Limited,
    PermanentlyDenied,
    Provisional,
    Unsupported,
    Invalid,
}
impl Status {
    pub fn is_granted(self) -> bool {
        self == Self::Granted
    }
    pub fn has_access(self) -> bool {
        matches!(self, Self::Granted | Self::Limited | Self::Provisional)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ServiceStatus {
    Enabled,
    Disabled,
    NotApplicable,
}
#[derive(Clone)]
pub struct PermissionHandler {
    bridge: bridge::Bridge,
    busy: Rc<std::cell::Cell<bool>>,
    checks: Rc<async_lock::Mutex<()>>,
    changes: Rc<maui_plugin::Events<(String, Status)>>,
    observed: Rc<std::cell::RefCell<BTreeMap<String, Status>>>,
}
impl PermissionHandler {
    /// Emits the first observed state and later transitions. Observed permissions are refreshed on resume.
    pub fn subscribe(&self) -> maui_plugin::Receiver<(String, Status)> {
        self.changes
            .subscribe(std::num::NonZeroUsize::new(64).unwrap())
    }
    fn record(&self, name: String, status: Status) {
        let old = self.observed.borrow_mut().insert(name.clone(), status);
        if old != Some(status) {
            self.changes.emit_latest((name, status));
        }
    }
    /// Recheck all previously queried permissions, without showing a dialog.
    pub async fn refresh(&self) -> Result<BTreeMap<String, Status>> {
        // An OS prompt can resume the application before returning its reply.
        // Snapshot observations only after all preceding checks have finished.
        let _guard = self.checks.lock().await;
        let keys: Vec<_> = self.observed.borrow().keys().cloned().collect();
        self.check_locked(keys.iter().map(|name| Permission::Native(name)), false)
            .await?;
        Ok(self.observed.borrow().clone())
    }
    async fn check<'a>(
        &self,
        items: impl IntoIterator<Item = Permission<'a>>,
        request: bool,
    ) -> Result<BTreeMap<Permission<'a>, Status>> {
        struct Pending<'a>(&'a std::cell::Cell<bool>);
        impl Drop for Pending<'_> {
            fn drop(&mut self) {
                self.0.set(false);
            }
        }
        let _pending = if request {
            ensure!(
                !self.busy.replace(true),
                "another permission request is in progress"
            );
            Some(Pending(&self.busy))
        } else {
            None
        };
        let _guard = self.checks.lock().await;
        self.check_locked(items, request).await
    }
    async fn check_locked<'a>(
        &self,
        items: impl IntoIterator<Item = Permission<'a>>,
        request: bool,
    ) -> Result<BTreeMap<Permission<'a>, Status>> {
        let mut seen = BTreeSet::new();
        let items: Vec<_> = items.into_iter().filter(|v| seen.insert(*v)).collect();
        if items.is_empty() {
            return Ok(BTreeMap::new());
        }
        for p in &items {
            if let Permission::Native(s) = p {
                ensure!(
                    !s.is_empty()
                        && s.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c)),
                    "invalid native permission"
                )
            }
        }
        let op = if request { "request" } else { "status" };
        let results: Vec<Status> = serde_json::from_value(
            self.bridge
                .call(json!({"op":op,"permissions":items}))
                .await?,
        )?;
        ensure!(
            results.len() == items.len(),
            "incomplete permission response"
        );
        let mut map = BTreeMap::new();
        for (p, status) in items.into_iter().zip(results) {
            self.record(
                serde_json::to_value(p)?.as_str().unwrap_or_default().into(),
                status,
            );
            map.insert(p, status);
        }
        Ok(map)
    }
    pub async fn status(&self, p: Permission<'_>) -> Result<Status> {
        Ok(self.check([p], false).await?[&p])
    }
    pub async fn request(&self, p: Permission<'_>) -> Result<Status> {
        Ok(self.check([p], true).await?[&p])
    }
    pub async fn statuses<'a>(
        &self,
        items: impl IntoIterator<Item = Permission<'a>>,
    ) -> Result<BTreeMap<Permission<'a>, Status>> {
        self.check(items, false).await
    }
    pub async fn request_all<'a>(
        &self,
        items: impl IntoIterator<Item = Permission<'a>>,
    ) -> Result<BTreeMap<Permission<'a>, Status>> {
        self.check(items, true).await
    }
    pub async fn service_status(&self, p: Permission<'_>) -> Result<ServiceStatus> {
        Ok(serde_json::from_value(
            self.bridge
                .call(json!({"op":"service","permission":p}))
                .await?,
        )?)
    }
    pub async fn should_show_rationale(&self, p: Permission<'_>) -> Result<bool> {
        Ok(serde_json::from_value(
            self.bridge
                .call(json!({"op":"rationale","permission":p}))
                .await?,
        )?)
    }
    pub async fn open_settings(&self) -> Result<bool> {
        Ok(serde_json::from_value(
            self.bridge.call(json!({"op":"settings"})).await?,
        )?)
    }
}
pub fn register(s: &mut Services) -> Result<(), &'static str> {
    let handler = Rc::new(PermissionHandler {
        bridge: bridge::Bridge::new(s)?,
        busy: Default::default(),
        checks: Default::default(),
        changes: s.events(),
        observed: Default::default(),
    });
    let weak = Rc::downgrade(&handler);
    s.on_lifecycle(move |event| {
        let weak = weak.clone();
        async move {
            use maui_plugin::Lifecycle;
            // Desktop backends report activation per window. Mobile and web
            // already deliver app transitions, so do not query twice on resume.
            let active = event == Lifecycle::Active
                || (cfg!(any(
                    windows,
                    target_os = "macos",
                    target_os = "freebsd",
                    all(target_os = "linux", not(target_env = "ohos"))
                )) && matches!(event, Lifecycle::WindowActivationChanged { active: true }));
            if active && let Some(handler) = weak.upgrade() {
                let _ = handler.refresh().await;
            }
        }
    });
    s.register(handler)
        .map_err(|_| "duplicate PermissionHandler")
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resuming_rechecks_observed_permissions_without_prompting() {
        use maui_plugin::{Lifecycle, host::testing::MockHost};
        let host = Rc::new(MockHost::default());
        let mut services = host.services();
        services
            .register_plugin("permission_handler", register)
            .unwrap();
        let handler = services.get::<PermissionHandler>().unwrap();
        handler.record("camera".into(), Status::Denied);
        let changes = handler.subscribe();
        let mut task = services.lifecycle(Lifecycle::Active).pop().unwrap();
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(task.as_mut().poll(&mut cx).is_pending());
        let call = host.next().unwrap();
        assert_eq!(
            call.args,
            vec![json!({"op":"status","permissions":["camera"]})]
        );
        assert!(call.reply(Ok(json!(["granted"]))));
        assert!(task.as_mut().poll(&mut cx).is_ready());
        assert_eq!(
            changes.try_recv().unwrap(),
            ("camera".into(), Status::Granted)
        );
        services.shutdown();
        assert!(changes.is_closed());
    }
    #[cfg(any(
        windows,
        target_os = "macos",
        target_os = "freebsd",
        all(target_os = "linux", not(target_env = "ohos"))
    ))]
    #[test]
    fn desktop_only_refreshes_when_a_window_becomes_active() {
        use maui_plugin::{Lifecycle, host::testing::MockHost};
        let host = Rc::new(MockHost::default());
        let mut services = host.services();
        services
            .register_plugin("permission_handler", register)
            .unwrap();
        let handler = services.get::<PermissionHandler>().unwrap();
        handler.record("camera".into(), Status::Denied);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        for active in [false, true] {
            let mut task = services
                .lifecycle(Lifecycle::WindowActivationChanged { active })
                .pop()
                .unwrap();
            assert_eq!(task.as_mut().poll(&mut cx).is_pending(), active);
            if active {
                assert!(host.next().unwrap().reply(Ok(json!(["granted"]))));
                assert!(task.as_mut().poll(&mut cx).is_ready());
            }
            assert!(host.next().is_none());
        }
        assert_eq!(handler.observed.borrow()["camera"], Status::Granted);
    }

    #[test]
    fn resume_during_a_prompt_waits_for_completion_or_cancellation() {
        use maui_plugin::{Lifecycle, host::testing::MockHost};
        for cancel in [true, false] {
            let host = Rc::new(MockHost::default());
            let mut services = host.services();
            services
                .register_plugin("permission_handler", register)
                .unwrap();
            let handler = services.get::<PermissionHandler>().unwrap();
            handler.record("camera".into(), Status::Denied);
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            let mut prompt = Box::pin(handler.request(Permission::Microphone));
            assert!(prompt.as_mut().poll(&mut cx).is_pending());
            let pending = host.next().unwrap();
            let mut resume = services.lifecycle(Lifecycle::Active).pop().unwrap();
            assert!(resume.as_mut().poll(&mut cx).is_pending());
            assert!(host.next().is_none());
            if cancel {
                drop(prompt);
                assert!(!pending.reply(Ok(json!(["granted"]))));
            } else {
                assert!(pending.reply(Ok(json!(["granted"]))));
                assert!(prompt.as_mut().poll(&mut cx).is_ready());
            }
            assert!(resume.as_mut().poll(&mut cx).is_pending());
            let refresh = host.next().unwrap();
            let keys = if cancel {
                json!(["camera"])
            } else {
                json!(["camera", "microphone"])
            };
            assert_eq!(
                refresh.args,
                vec![json!({"op":"status","permissions":keys})]
            );
            let updated = if cancel {
                json!(["granted"])
            } else {
                json!(["granted", "denied"])
            };
            assert!(refresh.reply(Ok(updated)));
            assert!(resume.as_mut().poll(&mut cx).is_ready());
            assert_eq!(handler.observed.borrow()["camera"], Status::Granted);
        }
    }
    #[test]
    fn subscribers_only_see_the_initial_state_and_changes() {
        let mut services = Services::default();
        register(&mut services).unwrap();
        let handler = services.get::<PermissionHandler>().unwrap();
        let events = handler.subscribe();
        handler.record("camera".into(), Status::Denied);
        handler.clone().record("camera".into(), Status::Denied);
        handler.record("camera".into(), Status::Granted);
        assert_eq!(
            events.try_recv().unwrap(),
            ("camera".into(), Status::Denied)
        );
        assert_eq!(
            events.try_recv().unwrap(),
            ("camera".into(), Status::Granted)
        );
        assert!(events.try_recv().is_err());
    }
    #[test]
    fn statuses_and_empty_batch() {
        assert!(Status::Limited.has_access());
        assert!(!Status::Restricted.has_access());
        assert_eq!(
            json!(Permission::Native("ohos.permission.CAMERA")),
            "ohos.permission.CAMERA"
        );
        let mut s = Services::default();
        register(&mut s).unwrap();
        let h = s.get::<PermissionHandler>().unwrap();
        futures_lite::future::block_on(async {
            assert!(h.request_all([]).await.unwrap().is_empty());
            assert!(h.status(Permission::Native("")).await.is_err());
            assert!(!h.should_show_rationale(Permission::Camera).await.unwrap());
        });
    }
}
