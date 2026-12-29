#[cfg(test)]
#[test]
fn delete_torrent_files_only_removes_listed_files() {
    let root = std::env::temp_dir().join(format!("flowdm-item04-{}", std::process::id()));
    let dest = root.join("dest");
    std::fs::create_dir_all(dest.join("sub")).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("a.iso"), b"a").unwrap();
    std::fs::write(dest.join("sub/b.txt"), b"b").unwrap();
    std::fs::write(dest.join("keep.txt"), b"k").unwrap();
    std::fs::write(root.join("outside.txt"), b"o").unwrap();
    let files = vec![
        crate::torrent::FileEntry { name: "a.iso".into(), length: 1 },
        crate::torrent::FileEntry { name: "sub/b.txt".into(), length: 1 },
        crate::torrent::FileEntry { name: "../outside.txt".into(), length: 1 },
    ];
    let result = delete_torrent_files(&dest, source, &files);
    assert!(result.is_err(), "escaping path must be refused");
    assert!(!dest.join("a.iso").exists());
    assert!(!dest.join("sub").exists(), "emptied folder pruned");
    assert!(dest.join("keep.txt").exists(), "unlisted file kept");
    assert!(root.join("outside.txt").exists(), "outside file kept");
    assert!(dest.exists(), "folder with unlisted user data kept");
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(test)]
#[test]
fn delete_torrent_removes_its_owned_destination_when_empty() {
    let root = std::env::temp_dir().join(format!("flowdm-item08-empty-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let dest = root.join("Sintel");
    std::fs::create_dir_all(&dest).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("Sintel.mp4"), b"owned torrent file").unwrap();
    let files = vec![crate::torrent::FileEntry { name: "Sintel.mp4".into(), length: 18 }];
    delete_torrent_files(&dest, source, &files).unwrap();
    assert!(!dest.exists(), "owned folder should be removed after becoming empty");
    assert!(root.exists(), "parent folder is not part of the task destination");
    std::fs::remove_dir_all(&root).ok();
}

#[cfg(test)]
#[test]
fn delete_torrent_preserves_unlisted_user_files_and_folder() {
    let root = std::env::temp_dir().join(format!("flowdm-item08-preserve-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let dest = root.join("Sintel");
    std::fs::create_dir_all(&dest).unwrap();
    let source = "magnet:?xt=urn:btih:0000000000000000000000000000000000000000";
    crate::torrent::write_resume_marker(&dest, source).unwrap();
    std::fs::write(dest.join("Sintel.mp4"), b"owned torrent file").unwrap();
    std::fs::write(dest.join("user.txt"), b"user data").unwrap();
    let files = vec![crate::torrent::FileEntry { name: "Sintel.mp4".into(), length: 18 }];
    delete_torrent_files(&dest, source, &files).unwrap();
    assert!(dest.is_dir());
    assert_eq!(std::fs::read(dest.join("user.txt")).unwrap(), b"user data");
    assert!(!dest.join("Sintel.mp4").exists());
    std::fs::remove_dir_all(&root).ok();
}
