//! Gives the Windows program its icon, its version and its manifest. The updater of an installed
//! copy compares that version before it accepts a new build.

const ICON: &str = "assets/pulsar.ico";
const MANIFEST: &str = "packaging/windows/pulsar.manifest";

/// `LOAD_LIBRARY_SEARCH_SYSTEM32`
const SYSTEM_FOLDER_ONLY: &str = "0x800";

fn main() -> std::io::Result<()> {
    println!("cargo::rerun-if-changed={ICON}");
    println!("cargo::rerun-if-changed={MANIFEST}");

    let target = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target != "windows" {
        return Ok(());
    }

    // Windows would look beside the program for its libraries first. In a folder with downloads,
    // anything can lie there under the name of one.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|environment| environment == "msvc") {
        println!("cargo::rustc-link-arg-bins=/DEPENDENTLOADFLAG:{SYSTEM_FOLDER_ONLY}");
    }

    winresource::WindowsResource::new()
        .set_icon_with_id(ICON, "101")
        .set_manifest_file(MANIFEST)
        .set("ProductName", "Pulsar")
        .set("FileDescription", "Pulsar")
        .set("OriginalFilename", "Pulsar.exe")
        .compile()
}
