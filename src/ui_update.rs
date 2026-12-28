// The release list includes experimental releases, unlike /releases/latest.
const UPDATE_API: &str = "https://api.github.com/repos/AndreLLuz/FlowDM/releases?per_page=30";
const UPDATE_ROOT: &str = "https://github.com/AndreLLuz/FlowDM/releases";
// PBS_SMOOTH only. PBS_MARQUEE caused an animated blue block while the size was unknown.
const UPDATE_PROGRESS_STYLE: u32 = 0x0001;

#[derive(Clone, Debug, PartialEq, Eq)]
struct UpdateRelease {
    version: String,
    digest: String,
}

fn update_version(value: &str) -> Option<[u64; 3]> {
    let value = value.strip_prefix('v').unwrap_or(value);
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() != 3 || parts.iter().any(|p| p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some([parts[0].parse().ok()?, parts[1].parse().ok()?, parts[2].parse().ok()?])
}

fn select_update(current: &str, enabled: bool, releases: &serde_json::Value) -> Option<UpdateRelease> {
    if !enabled { return None; }
    let current = update_version(current)?;
    releases.as_array()?.iter().filter_map(|release| {
        if release.get("draft")?.as_bool()? { return None; }
        let tag = release.get("tag_name")?.as_str()?;
        let version = update_version(tag)?;
        if version <= current { return None; }
        let name = format!("{}.{}.{}", version[0], version[1], version[2]);
        if tag != format!("v{name}") { return None; }
        let asset_name = format!("FlowDM-Setup-{name}-x64.exe");
        let asset = release.get("assets")?.as_array()?.iter().find(|asset| {
            asset.get("name").and_then(|v| v.as_str()) == Some(asset_name.as_str())
        })?;
        let digest = asset.get("digest")?.as_str()?.strip_prefix("sha256:")?;
        if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) { return None; }
        Some((version, UpdateRelease { version: name, digest: digest.to_ascii_lowercase() }))
    }).max_by_key(|(version, _)| *version).map(|(_, release)| release)
}

impl UpdateRelease {
    fn page(&self) -> String { format!("{UPDATE_ROOT}/tag/v{}", self.version) }
    fn installer_url(&self) -> String {
        format!("{UPDATE_ROOT}/download/v{0}/FlowDM-Setup-{0}-x64.exe", self.version)
    }
}

fn update_preference(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("check-updates-at-startup.txt"))
        .map(|value| value.trim() != "0").unwrap_or(true)
}

fn write_update_preference(dir: &Path, enabled: bool) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("check-updates-at-startup.txt"), if enabled { "1" } else { "0" })
}

fn update_powershell(script: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let mut command = std::process::Command::new(PathBuf::from(system).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"));
    command.args(["-NoProfile", "-NonInteractive", "-Command", script]).creation_flags(0x08000000);
    command
}

enum UpdateEvent {
    Checked(Option<UpdateRelease>, bool),
    DownloadProgress { received: u64, total: u64 },
    Downloaded(Option<PathBuf>),
}

unsafe fn check_for_update(manual: bool) {
    if (*APP).update_busy || !(*APP).update_window.is_null() || (*APP).closing { return; }
    if !manual && !update_preference(&(*APP).persistence_dir) { return; }
    (*APP).update_busy = true;
    let (tx, rx) = std::sync::mpsc::channel();
    (*APP).update_events = Some(rx);
    std::thread::spawn(move || {
        let result = update_powershell("$ErrorActionPreference='Stop'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; $r=Invoke-WebRequest -UseBasicParsing -Uri $env:FLOWDM_UPDATE_API -UserAgent 'FlowDM' -TimeoutSec 15; $r.Content")
            .env("FLOWDM_UPDATE_API", UPDATE_API).output().ok()
            .filter(|output| output.status.success() && output.stdout.len() <= 4 * 1024 * 1024)
            .and_then(|output| serde_json::from_slice(&output.stdout).ok())
            .and_then(|releases| select_update(env!("CARGO_PKG_VERSION"), true, &releases));
        let _ = tx.send(UpdateEvent::Checked(result, manual));
    });
}

unsafe fn show_update(release: UpdateRelease) {
    let title = ui_format("update_title", &[env!("CARGO_PKG_VERSION").into(), release.version.clone()]);
    let h = window(&title, 560, 315, (*APP).main, false);
    (*APP).update_window = h;
    (*APP).update_release = Some(release);
    let logo = ctrl(h, "STATIC", "", 19210, 0x3, [24, 22, 56, 56]);
    SendMessageW(logo, 0x0170, LoadIconW(GetModuleHandleW(null()), 1usize as *const u16) as usize, 0);
    label(h, &title, 19211, [94, 22, 430, 34]);
    ctrl(h, "STATIC", &format!("v{}  →  {}", env!("CARGO_PKG_VERSION"), (*APP).update_release.as_ref().unwrap().version), 19213, 0x180, [95, 58, 430, 24]);
    ctrl(h, "STATIC", "", 19214, 0x10, [24, 92, 512, 2]);
    label(h, ui_text("update_available"), 19201, [24, 112, 512, 42]);
    ctrl(h, "STATIC", ui_text("update_news"), 19202, 0x180, [24, 260, 190, 26]);
    ctrl(h, "STATIC", "", 19206, 0x180, [24, 220, 512, 24]);
    label(h, "", 19215, [24, 160, 360, 28]);
    ctrl(h, "STATIC", "", 19216, 0x82, [400, 160, 136, 28]);
    let progress = ctrl(h, "msctls_progress32", "", 19205, UPDATE_PROGRESS_STYLE, [24, 195, 512, 16]);
    SendMessageW(progress, 0x0406, 0, 1000);
    ShowWindow(item(h, 19215), 0);
    ShowWindow(item(h, 19216), 0);
    ShowWindow(progress, 0);
    button(h, ui_text("update_now"), 19203, [220, 255, 160, 36]);
    button(h, ui_text("update_dismiss"), 19204, [388, 255, 148, 36]);
    theme();
    ShowWindow(h, 5);
}

unsafe fn update_show_downloading(received: u64, total: u64) {
    let h = (*APP).update_window;
    if h.is_null() { return; }
    show(h, 19215, true);
    show(h, 19216, true);
    show(h, 19205, true);
    let (position, text) = update_download_progress(received, total);
    let (percent, metrics) = text.split_once(" · ").unwrap_or((&text, ""));
    set_text(item(h, 19215), ui_text("receiving"));
    set_text(item(h, 19216), percent);
    set_text(item(h, 19206), metrics);
    // Unknown size is shown as an empty, determinate bar with “—%”; never animate a marquee.
    SendMessageW(item(h, 19205), 0x0402, position, 0);
}

unsafe fn update_show_ready(version: &str) {
    let h = (*APP).update_window;
    if h.is_null() { return; }
    set_text(item(h, 19215), "✓");
    set_text(item(h, 19201), ui_text("update_ready"));
    set_text(item(h, 19206), &ui_format("update_title", &[env!("CARGO_PKG_VERSION").into(), version.to_owned()]));
    show(h, 19205, false);
    show(h, 19216, false);
    show(h, 19206, false);
    let restart = update_restart_action_label(ui_text("update_restart"), ui_text("update_now"));
    set_text(item(h, 19203), &restart);
    enable(h, 19203, true);
}

unsafe fn poll_update() {
    let event = (*APP).update_events.as_ref().and_then(|rx| rx.try_recv().ok());
    let Some(event) = event else { return; };
    if (*APP).closing { return; }
    match event {
        UpdateEvent::Checked(Some(release), manual) => {
            (*APP).update_events = None;
            (*APP).update_busy = false;
            if manual || update_preference(&(*APP).persistence_dir) { show_update(release); }
        }
        UpdateEvent::Checked(None, true) => {
            (*APP).update_events = None;
            (*APP).update_busy = false;
            help_open_url(FLUXODM_RELEASES);
        }
        UpdateEvent::Checked(None, false) => {
            (*APP).update_events = None;
            (*APP).update_busy = false;
        }
        UpdateEvent::DownloadProgress { received, total } => {
            update_show_downloading(received, total);
        }
        UpdateEvent::Downloaded(Some(path)) => {
            (*APP).update_events = None;
            (*APP).update_busy = false;
            (*APP).update_installer = Some(path);
            if (*APP).update_window.is_null() {
                request_shutdown();
            } else {
                let version = (*APP).update_release.as_ref().map(|release| release.version.clone()).unwrap_or_default();
                update_show_ready(&version);
            }
        }
        UpdateEvent::Downloaded(None) => {
            (*APP).update_events = None;
            (*APP).update_busy = false;
            if !(*APP).update_window.is_null() {
                set_text(item((*APP).update_window, 19201), ui_text("update_failed"));
                set_text(item((*APP).update_window, 19206), "");
                show((*APP).update_window, 19215, false);
                show((*APP).update_window, 19216, false);
                show((*APP).update_window, 19205, false);
                SendMessageW(item((*APP).update_window, 19205), 0x0402, 0, 0);
                enable((*APP).update_window, 19203, true);
                enable((*APP).update_window, 19204, true);
            } else {
                MessageBoxW((*APP).main, wide(ui_text("update_failed")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
            }
        }
    }
}

unsafe fn begin_update() {
    let Some(release) = (*APP).update_release.clone() else { return; };
    if (*APP).update_installer.is_some() {
        request_shutdown();
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return; };
    // A portable or development copy must not be replaced by an installer.
    if exe.with_file_name("portable.flag").exists() || !exe.with_file_name("unins000.exe").is_file() {
        MessageBoxW((*APP).update_window, wide(ui_text("update_manual_only")).as_ptr(), wide("FlowDM").as_ptr(), 0x40);
        help_open_url(&release.page());
        return;
    }
    if (*APP).update_busy { return; }
    let h = (*APP).update_window;
    (*APP).update_busy = true;
    update_show_downloading(0, 0);
    enable(h, 19203, false);
    let (tx, rx) = std::sync::mpsc::channel();
    (*APP).update_events = Some(rx);
    std::thread::spawn(move || {
        let mut random = [0u8; 16];
        use ring::rand::SecureRandom;
        let result = (|| {
            ring::rand::SystemRandom::new().fill(&mut random).ok()?;
            let suffix = random.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
            let dir = std::env::temp_dir().join(format!("FlowDM-update-{suffix}"));
            std::fs::create_dir(&dir).ok()?;
            let path = dir.join("setup.exe");
            let progress_path = dir.join("progress.txt");
            let script = r#"
$ErrorActionPreference='Stop'
$ProgressPreference='SilentlyContinue'
$request = [Net.HttpWebRequest]::Create($env:FLOWDM_UPDATE_URL)
$request.UserAgent = 'FlowDM'
$request.Timeout = 900000
$request.ReadWriteTimeout = 900000
$response = $request.GetResponse()
$total = $response.ContentLength
$source = $response.GetResponseStream()
$target = [IO.File]::Create($env:FLOWDM_UPDATE_FILE)
$buffer = New-Object byte[] 65536
$received = 0L
$reported = 0L
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    while (($count = $source.Read($buffer, 0, $buffer.Length)) -gt 0) {
        $target.Write($buffer, 0, $count)
        $received += $count
        if (($received - $reported) -ge 524288 -or $clock.ElapsedMilliseconds -ge 200) {
            $totalText = if ($total -gt 0) { [string]$total } else { '0' }
            [IO.File]::WriteAllText($env:FLOWDM_UPDATE_PROGRESS, ($received.ToString() + [Environment]::NewLine + $totalText), [Text.Encoding]::ASCII)
            $reported = $received
            $clock.Restart()
        }
    }
    $target.Flush()
} finally {
    $target.Dispose()
    $source.Dispose()
    $response.Dispose()
}
$totalText = if ($total -gt 0) { [string]$total } else { '0' }
[IO.File]::WriteAllText($env:FLOWDM_UPDATE_PROGRESS, ($received.ToString() + [Environment]::NewLine + $totalText), [Text.Encoding]::ASCII)
if ((Get-FileHash -LiteralPath $env:FLOWDM_UPDATE_FILE -Algorithm SHA256).Hash -ne $env:FLOWDM_UPDATE_HASH) { exit 1 }
"#;
            let mut child = match update_powershell(script)
                .env("FLOWDM_UPDATE_URL", release.installer_url())
                .env("FLOWDM_UPDATE_FILE", &path)
                .env("FLOWDM_UPDATE_PROGRESS", &progress_path)
                .env("FLOWDM_UPDATE_HASH", &release.digest)
                .spawn() {
                Ok(child) => child,
                Err(_) => {
                    let _ = std::fs::remove_dir(&dir);
                    return None;
                }
            };
            let mut last_progress = None;
            loop {
                if let Ok(contents) = std::fs::read_to_string(&progress_path) {
                    let mut lines = contents.lines();
                    let received = lines.next().and_then(|value| value.parse::<u64>().ok());
                    let total = lines.next().and_then(|value| value.parse::<u64>().ok());
                    if let (Some(received), Some(total)) = (received, total) {
                        if last_progress != Some((received, total)) {
                            let _ = tx.send(UpdateEvent::DownloadProgress { received, total });
                            last_progress = Some((received, total));
                        }
                    }
                }
                match child.try_wait() {
                    Ok(Some(status)) => {
                        let _ = std::fs::remove_file(&progress_path);
                        if status.success() {
                            return Some(path);
                        }
                        let _ = std::fs::remove_file(&path);
                        let _ = std::fs::remove_dir(&dir);
                        return None;
                    }
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(150)),
                    Err(_) => {
                        let _ = child.kill();
                        let _ = std::fs::remove_file(&progress_path);
                        let _ = std::fs::remove_file(&path);
                        let _ = std::fs::remove_dir(&dir);
                        return None;
                    }
                }
            }
        })();
        let _ = tx.send(UpdateEvent::Downloaded(result));
    });
}

fn update_download_progress(received: u64, total: u64) -> (usize, String) {
    if total == 0 {
        return (0, format!("—% · {} / —", size(received)));
    }
    let downloaded = (received as u128).min(total as u128);
    let per_mille = (downloaded * 1000 / total as u128) as usize;
    let percent = (downloaded * 100 / total as u128) as u64;
    (per_mille, format!("{percent}% · {} / {}", size(received.min(total)), size(total)))
}

fn update_restart_action_label(restart: &str, fallback: &str) -> String {
    restart.split_once(". ").map(|(_, action)| action.trim_end_matches(['?', '؟', '！', '!']).trim())
        .filter(|action| !action.is_empty()).unwrap_or(fallback).to_owned()
}

unsafe fn launch_update_installer() {
    let Some(path) = (*APP).update_installer.take() else { return; };
    let Ok(exe) = std::env::current_exe() else { return; };
    let Some(dir) = exe.parent() else { return; };
    // Wait for normal shutdown to finish before Setup touches the executable.
    let script = r#"
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.Windows.Forms
try {
    $parent = Get-Process -Id ([int]$env:FLOWDM_UPDATE_PID) -ErrorAction SilentlyContinue
    if ($parent) { $parent.WaitForExit() }
    if ((Get-FileHash -LiteralPath $env:FLOWDM_UPDATE_FILE -Algorithm SHA256).Hash -ne $env:FLOWDM_UPDATE_HASH) { throw 'Hash mismatch' }
    $arguments = '/SILENT /SP- /NORESTART /NOCLOSEAPPLICATIONS /NORESTARTAPPLICATIONS /DIR="' + $env:FLOWDM_UPDATE_DIR + '"'
    $setup = Start-Process -FilePath $env:FLOWDM_UPDATE_FILE -ArgumentList $arguments -Wait -PassThru
    if ($setup.ExitCode -ne 0) { throw 'Installer failed' }
    if ([System.Windows.Forms.MessageBox]::Show($env:FLOWDM_UPDATE_RESTART, 'FlowDM', 'OKCancel', 'Question') -eq 'OK') {
        Start-Process -FilePath $env:FLOWDM_UPDATE_EXE
    }
} catch {
    [void][System.Windows.Forms.MessageBox]::Show($env:FLOWDM_UPDATE_ERROR, 'FlowDM')
} finally {
    Remove-Item -LiteralPath $env:FLOWDM_UPDATE_FILE -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath (Split-Path -Parent $env:FLOWDM_UPDATE_FILE) -ErrorAction SilentlyContinue
}
"#;
    let digest = (*APP).update_release.as_ref().map(|r| r.digest.as_str()).unwrap_or("");
    if update_powershell(script).env("FLOWDM_UPDATE_PID", std::process::id().to_string())
        .env("FLOWDM_UPDATE_FILE", path).env("FLOWDM_UPDATE_DIR", dir).env("FLOWDM_UPDATE_EXE", &exe)
        .env("FLOWDM_UPDATE_HASH", digest).env("FLOWDM_UPDATE_RESTART", ui_text("update_restart"))
        .env("FLOWDM_UPDATE_ERROR", ui_text("update_failed")).spawn().is_err() {
        MessageBoxW((*APP).main, wide(ui_text("update_failed")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;
    #[test]
    fn download_progress_formats_percent_and_downloaded_over_total() {
        assert_eq!(update_download_progress(5 * 1024 * 1024, 10 * 1024 * 1024),
            (500, "50% · 5,000 MB / 10,000 MB".to_string()));
        assert_eq!(update_download_progress(25, 100).0, 250);
        assert_eq!(update_download_progress(100, 100).0, 1000);
        assert_eq!(update_download_progress(20, 10).0, 1000);
        assert_eq!(update_download_progress(0, 0), (0, "—% · 0,000 MB / —".to_string()));
    }
    #[test]
    fn unknown_download_size_keeps_bar_empty_without_marquee_style() {
        let (position, text) = update_download_progress(3 * 1024 * 1024, 0);
        assert_eq!(position, 0);
        assert_eq!(text, "—% · 3,000 MB / —");
        assert_eq!(UPDATE_PROGRESS_STYLE & 0x0008, 0, "PBS_MARQUEE must stay disabled");
    }
    #[test]
    fn ready_update_button_uses_the_localized_restart_action() {
        assert_eq!(update_restart_action_label("Installation complete. Restart FlowDM now?", "Update now"), "Restart FlowDM now");
        assert_eq!(update_restart_action_label("Instalação concluída. Reiniciar FlowDM agora?", "Atualizar agora"), "Reiniciar FlowDM agora");
        assert_eq!(update_restart_action_label("Reinicie agora", "Atualizar agora"), "Atualizar agora");
    }
    #[test]
    fn ready_update_message_describes_restart_not_download() {
        let pt: serde_json::Value = serde_json::from_str(include_str!("../locales/pt-BR.json")).unwrap();
        let en: serde_json::Value = serde_json::from_str(include_str!("../locales/en.json")).unwrap();
        let pt_message = pt["update_ready"].as_str().unwrap().to_lowercase();
        let en_message = en["update_ready"].as_str().unwrap().to_lowercase();
        assert!(pt_message.contains("reiniciar"));
        assert!(!pt_message.contains("baixar e instalar"));
        assert!(en_message.contains("restart"));
        assert!(!en_message.contains("download and install"));
    }
    #[test]
    fn numeric_versions_compare_correctly() {
        assert!(update_version("v0.1.10") > update_version("0.1.9"));
        for invalid in ["v1", "v0.1.2-beta", "v0.1.x", "v0.1.2.3"] { assert!(update_version(invalid).is_none()); }
    }
    #[test]
    fn update_notification_requires_newer_valid_release_and_enabled_preference() {
        let release = |tag: &str, draft: bool| serde_json::json!({"tag_name":tag,"draft":draft,"prerelease":true,
            "assets":[{"name":format!("FlowDM-Setup-{}-x64.exe",tag.trim_start_matches('v')),"digest":format!("sha256:{}", "a".repeat(64))}]});
        let releases = serde_json::json!([release("v0.1.9",false),release("v0.1.10",false),release("v0.2.0",true)]);
        assert_eq!(select_update("0.1.7", true, &releases).unwrap().version, "0.1.10");
        assert!(select_update("0.1.10", true, &releases).is_none());
        assert!(select_update("0.1.7", false, &releases).is_none());
        assert!(select_update("0.1.7", true, &serde_json::Value::Null).is_none());
    }
}
