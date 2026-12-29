/// Owned resumable transfer metadata and the exclusive handle to its `.part` file.
#[derive(Debug)]
pub struct TransferState {
    pub bytes: u64,
    pub total: Option<u64>,
    pub validator: Option<String>,
    // The URL whose representation originally supplied the partial. Keep it
    // across a renewed signed URL and across recovery snapshots.
    source_url: Option<String>,
    segments: Option<Vec<SegmentProgress>>,
    destination: PathBuf,
    part: PathBuf,
    file: Option<File>,
    server_modified: Option<std::time::SystemTime>,
    use_server_creation_date: bool,
}
impl TransferState {
    pub fn can_replace_link(&self, current: &str, candidate: &str) -> bool {
        self.file.is_some()
            && self.bytes > 0
            && self.total.is_some_and(|total| self.bytes <= total)
            && strong_etag(self.validator.clone()).is_some()
            && same_resume_resource(self.source_url.as_deref().unwrap_or(current), candidate)
    }
    pub fn prepare_link_replacement(&mut self, current: &str, candidate: &str) -> io::Result<()> {
        if !self.can_replace_link(current, candidate) || current == candidate {
            return Err(invalid("Novo endereço incompatível com o parcial: é necessário o mesmo servidor, caminho e ETag forte."));
        }
        if self.source_url.is_none() {
            self.source_url = Some(current.to_owned());
        }
        Ok(())
    }
    fn is_replaced_link(&self, url: &str) -> bool {
        self.source_url
            .as_deref()
            .is_some_and(|source| source != url)
    }
    pub(crate) fn can_retry_network(&self, url: &str) -> bool {
        self.file.is_some()
            && self
                .total
                .is_some_and(|total| total > 0 && self.bytes <= total)
            && valid_resume_validator(url, self.validator.as_deref())
    }

    pub(crate) fn sync_partial(&self) -> io::Result<()> {
        if let Some(file) = &self.file {
            file.sync_all()?;
        }
        Ok(())
    }
    pub fn discard_partial(&mut self) -> io::Result<()> {
        // Never delete the final destination. A completed transfer has no owned partial.
        if self.file.is_none() {
            return Ok(());
        }
        drop(self.file.take());
        match fs::remove_file(&self.part) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        remove_recovery(&self.destination)?;
        self.bytes = 0;
        self.total = None;
        self.validator = None;
        self.source_url = None;
        self.segments = None;
        Ok(())
    }
    pub fn new(destination: &Path) -> io::Result<Self> {
        validate_destination(destination)?;
        let part = part_path(destination);
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .share_mode(0)
            .open(&part)?;
        Ok(Self {
            bytes: 0,
            total: None,
            validator: None,
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
    pub fn new_in_temporary_directory(
        destination: &Path,
        temporary_directory: &Path,
    ) -> io::Result<Self> {
        validate_destination(destination)?;
        if !temporary_directory.is_absolute() {
            return Err(invalid(
                "A pasta temporária precisa ser um caminho absoluto.",
            ));
        }
        fs::create_dir_all(temporary_directory)?;
        let part = temporary_part_path(destination, temporary_directory);
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .create_new(true)
            .share_mode(0)
            .open(&part)?;
        Ok(Self {
            bytes: 0,
            total: None,
            validator: None,
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
    pub fn set_server_creation_date_enabled(&mut self, enabled: bool) {
        self.use_server_creation_date = enabled;
    }

    pub fn open_empty_partial(destination: &Path) -> io::Result<Self> {
        validate_destination(destination)?;
        let part = part_path(destination);
        let file = OpenOptions::new()
            .write(true)
            .read(true)
            .share_mode(0)
            .open(&part)?;
        if file.metadata()?.len() != 0 {
            return Err(invalid("Parcial sem descritor não está vazio."));
        }
        Ok(Self {
            bytes: 0,
            total: None,
            validator: None,
            source_url: None,
            segments: None,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: None,
            use_server_creation_date: false,
        })
    }
}
