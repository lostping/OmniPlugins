//! Build script helper: embeds the plugin icon (`assets/icons/<crate>.ico`) and the version
//! information (company, product, description, version) into Windows binaries.
//!
//! Use it from a check crate's `build.rs`:
//!
//! ```no_run
//! // build.rs
//! omni_build::windows_resources();
//! ```
//!
//! On other targets it does nothing. If the resource compiler is missing, the build continues
//! with a warning (the binary then simply has no icon).

/// Embeds icon and version info when building for Windows on a Windows host.
/// Builds on other hosts or for other targets are left untouched.
pub fn windows_resources() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed();
    }
}

#[cfg(windows)]
fn embed() {
    use std::path::PathBuf;

    let env = |key: &str| std::env::var(key).unwrap_or_default();
    let name = env("CARGO_PKG_NAME");
    let manifest = PathBuf::from(env("CARGO_MANIFEST_DIR"));
    let icon = manifest
        .join("../../assets/icons")
        .join(format!("{name}.ico"));
    println!("cargo:rerun-if-changed={}", icon.display());

    let mut res = winresource::WindowsResource::new();
    if icon.exists() {
        res.set_icon(&icon.to_string_lossy());
    } else {
        println!("cargo:warning=no icon {} for {name}", icon.display());
    }
    res.set("CompanyName", "lostping.de")
        .set("ProductName", "lostping OmniPlugins")
        .set("FileDescription", &env("CARGO_PKG_DESCRIPTION"))
        .set("InternalName", &name)
        .set("OriginalFilename", &format!("{name}.exe"))
        .set("LegalCopyright", "lostping.de, GPL-3.0-or-later");
    if let Err(e) = res.compile() {
        println!("cargo:warning=icon/version info not embedded into {name}: {e}");
    }
}
