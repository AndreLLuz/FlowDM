fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let root = std::path::PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let manifest = root.join("app.manifest");
        let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let rc = out.join("fluxodm.rc");
        let res = out.join("fluxodm.res");
        std::fs::write(
            &rc,
            format!(
                "1 ICON \"{}\"\n2 ICON \"{}\"\n3 ICON \"{}\"\n4 ICON \"{}\"\n",
                root.join("assets/fluxodm.ico")
                    .display()
                    .to_string()
                    .replace('\\', "/"),
                root.join("assets/fluxodm-classic.ico")
                    .display()
                    .to_string()
                    .replace('\\', "/"),
                root.join("assets/download-minimize.ico")
                    .display()
                    .to_string()
                    .replace('\\', "/"),
                root.join("assets/download-tray.ico")
                    .display()
                    .to_string()
                    .replace('\\', "/")
            ),
        )
        .unwrap();
        let compiler = std::env::var_os("RC")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                let sdk = std::path::Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
                std::fs::read_dir(sdk)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path().join("x64/rc.exe"))
                    .filter(|p| p.is_file())
                    .max()
                    .unwrap_or_else(|| "rc.exe".into())
            });
        assert!(std::process::Command::new(compiler)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(&rc)
            .status()
            .expect("Windows SDK rc.exe required")
            .success());
        println!("cargo:rustc-link-arg={}", res.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
        println!("cargo:rerun-if-changed=app.manifest");
        println!("cargo:rerun-if-changed=assets/fluxodm.ico");
        println!("cargo:rerun-if-changed=assets/fluxodm-classic.ico");
        println!("cargo:rerun-if-changed=assets/download-minimize.ico");
        println!("cargo:rerun-if-changed=assets/download-tray.ico");
        println!("cargo:rerun-if-env-changed=RC");
    }
}
