//! Embed the Windows application icon so taskbar / shortcuts show the brand logo.

fn main() {
    #[cfg(windows)]
    {
        let manifest_dir = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let workspace = manifest_dir
            .parent()
            .and_then(|p| p.parent())
            .expect("crate lives under crates/");
        let icon = workspace.join("resources").join("icons").join("app.ico");
        println!("cargo:rerun-if-changed={}", icon.display());
        if icon.is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon.to_string_lossy().as_ref());
            if let Err(error) = res.compile() {
                // Soft-fail so CI without the icon asset can still type-check.
                println!("cargo:warning=failed to embed app icon: {error}");
            }
        } else {
            println!(
                "cargo:warning=app icon missing at {}; Windows builds will use the default exe icon",
                icon.display()
            );
        }
    }
}
