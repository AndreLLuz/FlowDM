#[cfg(all(test, windows))]
#[test]
fn local_peer_requires_installation_image() {
    let exe = std::env::current_exe().unwrap();
    let root = exe.parent().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap();
    assert!(local::allowed_image(&exe, root, &[name]));
    assert!(local::peer_allowed(std::process::id(), &[name]));
    assert!(!local::peer_allowed(
        std::process::id(),
        &["fluxodm-native-host.exe"]
    ));
    assert!(!local::allowed_image(
        &exe,
        root,
        &["fluxodm-native-host.exe"]
    ));
    assert!(!local::allowed_image(&exe, &root.join("foreign"), &[name]));
}

#[cfg(all(test, windows))]
mod tests {
    use super::is_main_window_candidate;
    #[test]
    fn main_window_match_accepts_current_and_legacy_titles_and_rejects_dialogs() {
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — gerenciador de downloads v0.1.4",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — download manager v0.1.4",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flux Download Manager v0.1.2",
            false
        ));
        assert!(is_main_window_candidate(
            "FluxoDM.Native",
            "Flow Download Manager v0.1.3",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "Informação do arquivo de download",
            false
        ));
        assert!(!is_main_window_candidate(
            "FluxoDM.Native",
            "FlowDM — gerenciador de downloads v0.1.3",
            true
        ));
        assert!(!is_main_window_candidate(
            "Other.Class",
            "FlowDM — gerenciador de downloads v0.1.3",
            false
        ));
    }
}
