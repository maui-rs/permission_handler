// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "Mauipermission_handler",
    platforms: [.iOS(.v15), .macOS(.v12), .tvOS(.v15), .watchOS("26.0")],
    products: [.library(name: "Mauipermission_handler", type: .static, targets: ["Mauipermission_handler"])],
    targets: [.target(name: "Mauipermission_handler", path: "Sources")]
)
