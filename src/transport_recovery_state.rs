impl TransferState {
    pub fn snapshot_for_recovery(&mut self, url: &str) -> io::Result<Option<RecoveryDescriptor>> {
        if self.file.is_none()
            || (self.bytes == 0 && self.segments.is_none())
            || self.validator.is_none()
            || self.total.is_none()
        {
            return Ok(None);
        }
        let total = self.total.unwrap();
        if total == 0 || self.bytes > total {
            return Ok(None);
        }
        let segments: Vec<(u64, u64, u64)> = if let Some(segments) = &self.segments {
            segments
                .iter()
                .map(|s| (s.start, s.end, s.received))
                .collect()
        } else {
            vec![(0, total - 1, self.bytes)]
        };
        self.file.as_ref().unwrap().sync_all()?;
        let file = self.file.as_mut().unwrap();
        let part_size = file.metadata()?.len();
        let part_last_write = file_time(file)?;
        let fingerprint = fingerprint_file(file, &fingerprint_spans(part_size, &segments)?)?;
        let metadata = RecoveryDescriptor {
            url: self.source_url.as_deref().unwrap_or(url).to_owned(),
            total: Some(total),
            validator: self.validator.clone(),
            segments,
            bytes: self.bytes,
            part_size,
            part_last_write,
            fingerprint,
            part_path: self.part.clone(),
            server_modified: self.server_modified,
        };
        verify_descriptor(&metadata, &self.destination)?;
        Ok(Some(metadata))
    }
    #[cfg(test)]
    pub fn open_recovery(destination: &Path, descriptor: &RecoveryDescriptor) -> io::Result<Self> {
        Self::open_recovery_with_ignored_mtime(destination, descriptor, false)
    }
    pub fn open_recovery_with_ignored_mtime(destination: &Path, descriptor: &RecoveryDescriptor, ignore_mtime: bool) -> io::Result<Self> {
        verify_descriptor(descriptor, destination)?;
        let part = descriptor.part_path.clone();
        let mut file = OpenOptions::new()
            .write(true)
            .read(true)
            .share_mode(0)
            .open(&part)?;
        if file.metadata()?.len() != descriptor.part_size
            || (!ignore_mtime && file_time(&file)? != descriptor.part_last_write)
            || fingerprint_file(
                &mut file,
                &fingerprint_spans(descriptor.part_size, &descriptor.segments)?,
            )? != descriptor.fingerprint
        {
            return Err(invalid(
                "Parcial modificado após salvar; recuperação recusada.",
            ));
        }
        let segments = if descriptor.segments.len() == 1 {
            None
        } else {
            Some(
                descriptor
                    .segments
                    .iter()
                    .map(|&(start, end, received)| SegmentProgress {
                        start,
                        end,
                        received,
                    })
                    .collect(),
            )
        };
        Ok(Self {
            bytes: descriptor.bytes,
            total: descriptor.total,
            validator: descriptor.validator.clone(),
            source_url: Some(descriptor.url.clone()),
            segments,
            destination: destination.to_owned(),
            part,
            file: Some(file),
            server_modified: descriptor.server_modified,
            use_server_creation_date: false,
        })
    }
}
