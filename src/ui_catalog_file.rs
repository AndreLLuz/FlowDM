fn write_catalog_file(dir: &Path, downloads: &[Download]) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let contents = write_catalog(downloads)?;
    let path = catalog_path(dir);
    let tmp = dir.join("downloads-v1.dat.new");
    {
        let mut output = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&tmp)?;
        output.write_all(&contents)?;
        output.sync_all()?;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    }
    let source = wide(&tmp.to_string_lossy());
    let destination = wide(&path.to_string_lossy());
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn read_catalog_file(dir: &Path) -> io::Result<Vec<Download>> {
    let mut file = std::fs::File::open(catalog_path(dir))?;
    if file.metadata()?.len() > CATALOG_MAX_SIZE {
        return Err(invalid_catalog("Histórico muito grande."));
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    read_catalog(&data)
}
