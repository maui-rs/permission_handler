use ::permission_handler::PermissionHandler;
use maui::{FontWeight, Window, div, prelude::*, px, rgb};
use std::rc::Rc;
#[derive(Default)]
pub struct AppView {
    status: String,
    busy: bool,
}
async fn perform(api: Rc<PermissionHandler>, action: usize) -> anyhow::Result<String> {
    match action {
        0 => Ok(format!(
            "Camera    {:?}",
            api.status(permission_handler::Permission::Camera).await?
        )),
        1 => Ok(format!(
            "Camera    {:?}",
            api.request(permission_handler::Permission::Camera).await?
        )),
        2 => Ok(format!("Opened    {}", api.open_settings().await?)),
        _ => unreachable!(),
    }
}
impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut actions = div().flex().flex_wrap().gap(px(10.));
        for (i, label) in ["Check", "Request", "App settings"].into_iter().enumerate() {
            let button = div()
                .id(("action", i))
                .rounded(px(12.))
                .px(px(17.))
                .py(px(13.))
                .bg(rgb(if i == 0 { 0x2457d7 } else { 0xe6edff }))
                .text_color(rgb(if i == 0 { 0xffffff } else { 0x163f9d }))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |view, _, _, cx| {
                    if view.busy {
                        return;
                    }
                    let Some(api) = cx.service::<PermissionHandler>() else {
                        view.status = "Service unavailable on this device".into();
                        cx.notify();
                        return;
                    };
                    view.busy = true;
                    cx.notify();
                    cx.spawn(async move |this, cx| {
                        let result = perform(api, i).await.unwrap_or_else(|e| e.to_string());
                        let _ = this.update(cx, |view, cx| {
                            view.status = result;
                            view.busy = false;
                            cx.notify()
                        });
                    })
                    .detach()
                }));
            actions = actions.child(button);
        }
        let safe = window.safe_area_padding();
        div().id("example").size_full().overflow_y_scroll().p(px(28.)).pt(safe.top+px(28.)).pb(safe.bottom+px(28.)).pl(safe.left+px(28.)).pr(safe.right+px(28.)).bg(rgb(0xf5f7fc)).text_size(px(15.)).text_color(rgb(0x18243d))
            .child(div().flex().flex_col().gap(px(18.)).max_w(px(620.)).mx_auto().mt(px(30.))
                .child(div().text_color(rgb(0x315ab8)).font_weight(FontWeight::SEMIBOLD).child("MAUI   /   permission_handler"))
                .child(div().text_size(px(29.)).font_weight(FontWeight::BOLD).child("Camera permission"))
                .child(div().text_color(rgb(0x4e607c)).child("Check access or ask the system for camera permission. No image is captured."))
                .child(actions)
                .child(div().rounded(px(16.)).bg(rgb(0xffffff)).p(px(20.)).min_h(px(92.)).child(if self.busy{"Working…".into()}else if self.status.is_empty(){"Ready".into()}else{self.status.clone()})))
    }
}
