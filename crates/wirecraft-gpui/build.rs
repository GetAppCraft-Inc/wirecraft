//! Gives the Windows program its icon and version details.

fn main() {
    // Windows gives the main thread 1 MB of stack, too little for laying out deeply nested panels
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    println!("cargo:rerun-if-changed=icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon_with_id("icon.ico", "1").set("ProductName", "WireCraft").set("FileDescription", "WireCraft");
        if let Err(e) = res.compile() {
            println!("cargo:warning=no program icon: {e}");
        }
    }
}
