pub fn part_path_public(destination: &Path) -> PathBuf {
    load_recovery(destination)
        .map(|descriptor| descriptor.part_path)
        .unwrap_or_else(|_| part_path(destination))
}
pub fn temporary_part_path_public(destination: &Path, temporary_directory: &Path) -> PathBuf {
    temporary_part_path(destination, temporary_directory)
}
fn part_path(destination: &Path) -> PathBuf {
    let mut p = destination.as_os_str().to_os_string();
    p.push(".part");
    PathBuf::from(p)
}
fn temporary_part_path(destination: &Path, temporary_directory: &Path) -> PathBuf {
    let digest = ring::digest::digest(
        &ring::digest::SHA256,
        destination.to_string_lossy().as_bytes(),
    );
    let suffix: String = digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    temporary_directory.join(format!("flowdm-{suffix}.part"))
}
