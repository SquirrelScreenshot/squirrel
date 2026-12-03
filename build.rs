// Embeds the logo as the .exe icon (what Explorer, the taskbar and shortcuts show).
fn main() {
    let icon = "assets/squirrel.ico";
    println!("cargo:rerun-if-changed={icon}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Missing only before the first `cargo run --example export_icons`, which itself needs this script to build.
    if !std::path::Path::new(icon).exists() {
        println!("cargo:warning={icon} missing; run `cargo run --example export_icons`");
        return;
    }
    winresource::WindowsResource::new()
        .set_icon(icon)
        .compile()
        .expect("embed exe icon");
}
