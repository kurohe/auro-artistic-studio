//! Names the targets that can load compiled add-ons (desktops).

fn main() {
    println!("cargo:rustc-check-cfg=cfg(desktop_addons)");
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    if os != "android" && os != "ios" && arch != "wasm32" {
        println!("cargo:rustc-cfg=desktop_addons");
    }
}
