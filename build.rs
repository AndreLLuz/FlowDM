use std::path::{Path, PathBuf};

fn compile_resource(compiler: &Path, source: &Path, output: &Path) {
    let status = std::process::Command::new(compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(output)
        .arg(source)
        .status()
        .expect("Windows SDK rc.exe required");
    assert!(
        status.success(),
        "resource compilation failed for {}",
        source.display()
    );
}

fn write_version_resource(
    out: &Path,
    stem: &str,
    version: &str,
    product_name: &str,
    description: &str,
    internal_name: &str,
    original_filename: &str,
) -> PathBuf {
    let mut components = version
        .split('.')
        .map(|part| part.parse::<u16>().expect("Cargo version must be numeric"))
        .collect::<Vec<_>>();
    assert!(
        (2..=4).contains(&components.len()),
        "Cargo version must have 2 to 4 numeric parts"
    );
    components.resize(4, 0);
    let fixed_version = format!(
        "{},{},{},{}",
        components[0], components[1], components[2], components[3]
    );
    let source = out.join(format!("{stem}.rc"));
    let output = out.join(format!("{stem}.res"));
    let resource = format!(
        r#"1 VERSIONINFO
FILEVERSION {fixed_version}
PRODUCTVERSION {fixed_version}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "CompanyName", "Andre Luz\0"
            VALUE "FileDescription", "{description}\0"
            VALUE "FileVersion", "{version}\0"
            VALUE "InternalName", "{internal_name}\0"
            VALUE "OriginalFilename", "{original_filename}\0"
            VALUE "ProductName", "{product_name}\0"
            VALUE "ProductVersion", "{version}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
    );
    let mut encoded = vec![0xff, 0xfe];
    for unit in resource.encode_utf16() {
        encoded.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&source, encoded).expect("write Windows version resource");
    output
}

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let root = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
        let manifest = root.join("app.manifest");
        let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let icons_rc = out.join("fluxodm-icons.rc");
        let icons_res = out.join("fluxodm-icons.res");
        std::fs::write(
            &icons_rc,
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
            .map(PathBuf::from)
            .unwrap_or_else(|| {
                let sdk = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
                std::fs::read_dir(sdk)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|entry| entry.path().join("x64/rc.exe"))
                    .filter(|path| path.is_file())
                    .max()
                    .unwrap_or_else(|| "rc.exe".into())
            });
        compile_resource(&compiler, &icons_rc, &icons_res);

        let version = std::env::var("CARGO_PKG_VERSION").expect("Cargo package version required");
        let app_version = write_version_resource(
            &out,
            "fluxodm-version",
            &version,
            "FlowDM",
            "FlowDM — gerenciador de downloads",
            "fluxodm",
            "fluxodm.exe",
        );
        let host_version = write_version_resource(
            &out,
            "fluxodm-native-host-version",
            &version,
            "FlowDM Native Host",
            "FlowDM browser integration host",
            "fluxodm-native-host",
            "fluxodm-native-host.exe",
        );
        let app_rc = out.join("fluxodm-version.rc");
        let host_rc = out.join("fluxodm-native-host-version.rc");
        compile_resource(&compiler, &app_rc, &app_version);
        compile_resource(&compiler, &host_rc, &host_version);

        println!("cargo:rustc-link-arg={}", icons_res.display());
        println!("cargo:rustc-link-arg-bin=fluxodm={}", app_version.display());
        println!(
            "cargo:rustc-link-arg-bin=fluxodm-native-host={}",
            host_version.display()
        );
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
