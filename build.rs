fn main() {
    maui_plugin::swiftpm::build(
        "Mauipermission_handler",
        &[
            ("macos", "platforms/apple"),
            ("ios", "platforms/apple"),
            ("tvos", "platforms/apple"),
            ("watchos", "platforms/apple"),
        ],
    );
}
