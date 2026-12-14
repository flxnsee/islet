use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = "../islet-app/tauri.conf.json";
    let icon = "../islet-app/icons/icon.ico";
    println!("cargo:rerun-if-changed={config}");
    println!("cargo:rerun-if-changed={icon}");
    println!("cargo:rerun-if-env-changed=ISLET_SETUP_MSI");
    let app: serde_json::Value = serde_json::from_slice(&fs::read(config)?)?;
    println!(
        "cargo:rustc-env=APP_ID={}",
        app["identifier"].as_str().ok_or("missing app id")?
    );
    println!("cargo:rerun-if-env-changed=ISLET_COMPONENT");

    // Workspace builds can run the window without producing a distributable installer.
    println!("cargo:rustc-check-cfg=cfg(bundled)");
    if let Some(file) = env::var_os("ISLET_SETUP_MSI") {
        let path = PathBuf::from(file).canonicalize()?;
        println!(
            "cargo:rustc-env=ISLET_COMPONENT={}",
            env::var("ISLET_COMPONENT")?
        );
        println!("cargo:rerun-if-changed={}", path.display());
        println!("cargo:rustc-env=ISLET_SETUP_MSI={}", path.display());
        println!("cargo:rustc-cfg=bundled");
    }
    tauri_winres::WindowsResource::new()
        .set_icon(icon)
        .set(
            "ProductName",
            app["productName"].as_str().ok_or("missing product name")?,
        )
        .set("FileDescription", "Islet Setup")
        .set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
          <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
            <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
          </requestedPrivileges></security></trustInfo>
        </assembly>"#,
        )
        .compile()?;
    Ok(())
}
