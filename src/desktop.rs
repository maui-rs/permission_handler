use anyhow::Result;
use serde_json::{Value, json};

#[cfg(windows)]
async fn check(name: &str, request: bool) -> Result<&'static str> {
    use windows::{
        Security::Authorization::AppCapabilityAccess::{
            AppCapability, AppCapabilityAccessStatus as S,
        },
        core::HSTRING,
    };
    let capability = match name {
        "camera" => "webcam",
        "microphone" | "speech" => "microphone",
        "location" | "locationWhenInUse" | "locationAlways" => "location",
        "contacts" => "contacts",
        "calendar" | "calendarFullAccess" => "appointments",
        "photos" => "picturesLibrary",
        "bluetooth" | "bluetoothScan" | "bluetoothConnect" => "bluetooth",
        "sensors" => "activity",
        "videos" => "videosLibrary",
        "audio" => "musicLibrary",
        "storage" => "broadFileSystemAccess",
        native => native,
    };
    let Ok(c) = AppCapability::Create(&HSTRING::from(capability)) else {
        return Ok("unsupported");
    };
    let status = if request {
        c.RequestAccessAsync()?.await?
    } else {
        c.CheckAccess()?
    };
    Ok(match status {
        S::Allowed => "granted",
        S::DeniedByUser => "permanentlyDenied",
        S::DeniedBySystem => "restricted",
        S::NotDeclaredByApp => "invalid",
        _ => "denied",
    })
}
#[cfg(not(windows))]
async fn check(name: &str, _request: bool) -> Result<&'static str> {
    let path = match name {
        "camera" => "/dev/video0",
        "microphone" => "/dev/snd",
        "bluetooth" => "/sys/class/bluetooth",
        _ => return Ok("unsupported"),
    };
    match std::fs::metadata(path) {
        Ok(_) => Ok("unsupported"),
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => Ok("restricted"),
        _ => Ok("unsupported"),
    }
}
pub async fn invoke(r: Value) -> Result<Value> {
    match r["op"].as_str() {
        Some("settings") => {
            #[cfg(windows)]
            {
                use windows::{Foundation::Uri, System::Launcher, core::HSTRING};
                let url = Uri::CreateUri(&HSTRING::from("ms-settings:privacy"))?;
                Ok(json!(Launcher::LaunchUriAsync(&url)?.await?))
            }
            #[cfg(not(windows))]
            {
                let mut child = match std::process::Command::new("gnome-control-center")
                    .arg("privacy")
                    .spawn()
                {
                    Ok(c) => c,
                    Err(_) => return Ok(json!(false)),
                };
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                Ok(json!(true))
            }
        }
        Some("rationale") => Ok(json!(false)),
        Some("service") => Ok(json!("notApplicable")),
        _ => {
            let mut out = Vec::new();
            for name in r["permissions"].as_array().into_iter().flatten() {
                out.push(check(name.as_str().unwrap_or_default(), r["op"] == "request").await?);
            }
            Ok(json!(out))
        }
    }
}
