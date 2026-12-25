# Permission Handler

[English](https://github.com/maui-rs/permission_handler/blob/main/README.md) · 简体中文

在 [MAUI](https://maui.rs) 中查询和申请权限、检查系统服务状态及打开应用设置。

## 开始使用

在 MAUI 项目目录下运行以下命令：

```sh
maui add permission_handler
```

## 用法

在视图中通过 `cx.service` 取得插件服务。以下代码使用 MAUI 的应用上下文 `cx`。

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

从系统设置返回后，调用 `refresh()` 可重新检查已查询的权限，不弹出授权窗口。订阅者会收到首次查询结果和后续变化。iOS 的 `Permission::Assistant` 需要启用 Siri 并配置 `NSSiriUsageDescription`。

## 平台与配置

支持 Android、iOS、macOS、tvOS、watchOS、Windows、Linux、FreeBSD、鸿蒙、Web 和微信小程序。

在用户使用相关功能时申请权限。使用 `statuses` 或 `request_all` 批量查询或申请。`service_status` 用于区分服务关闭和权限被拒绝，`subscribe` 用于接收插件检测到的状态变化。

- Android 需在 AndroidManifest.xml 中声明 `android.permission.CAMERA` 等权限。再次申请前可通过 `should_show_rationale` 判断是否需要解释用途。
- Apple 平台需配置 `NSCameraUsageDescription` 等用途说明，部分能力还需额外授权。
- 鸿蒙可使用 `Permission::Native("ohos.permission.CAMERA")` 或 `permission_handler::ohos` 中的常量。在 module.json5 中声明权限、用途和使用场景。只处理权限时无需安装独立的 `ohos` 包。
- Windows、Web 和微信小程序分别受系统能力、浏览器权限和小程序授权范围限制。请区分 `Unsupported`、`Invalid` 和用户拒绝。Linux 和 FreeBSD 没有通用的权限申请弹窗。
