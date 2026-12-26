# Permission Handler

English · [简体中文](https://github.com/maui-rs/permission_handler/blob/main/README-ZH.md)

Check and request permissions, inspect related system services and open app settings.

## Getting started

Run this command in your MAUI project directory.

```sh
maui add permission_handler
```

## Usage

Use `cx.service` in a MAUI view to obtain the plugin service. The snippet uses the application context `cx`.

```rust
use permission_handler::{Permission, PermissionHandler, Status};

let permissions = cx.service::<PermissionHandler>().expect("permission_handler");
let mut status = permissions.status(Permission::Camera).await?;
if status == Status::Denied {
    status = permissions.request(Permission::Camera).await?;
}
if status.is_granted() {
    // Camera access is available.
}
```

When the app resumes or a desktop window regains focus, the plugin rechecks previously queried permissions without prompting. Call `refresh()` to recheck them at any time. Subscribers receive the initial state and subsequent changes. For `Permission::Assistant` on iOS, configure Siri and `NSSiriUsageDescription`.

## Platforms and configuration

This plugin supports Android, iOS, macOS, tvOS, watchOS, Windows, Linux, FreeBSD, HarmonyOS, Web and WeChat Mini Programs.

Request a permission when the user starts the related action. Use `statuses` or `request_all` for a group. `service_status` can distinguish a disabled service from a denied permission. `subscribe` reports changes observed by the plugin.

- Android requires a matching entry such as `android.permission.CAMERA` in AndroidManifest.xml. Check `should_show_rationale` before repeating a request.
- Apple platforms require a purpose string for protected resources, for example `NSCameraUsageDescription`. Some capabilities also require entitlements.
- HarmonyOS accepts `Permission::Native("ohos.permission.CAMERA")` and the constants in `permission_handler::ohos`. Declare the permission, reason and usage scene in module.json5. The separate `ohos` package is optional.
- Windows capabilities, browser permissions and WeChat scopes depend on the host. Treat `Unsupported` and `Invalid` as distinct from a user denial. Linux and FreeBSD do not expose a general permission prompt.
