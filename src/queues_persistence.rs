fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}
fn string(buf: &mut Vec<u8>, value: &str) -> io::Result<()> {
    if value.len() > 32768 {
        return Err(invalid("Campo muito grande."));
    }
    buf.extend_from_slice(&(value.len() as u32).to_le_bytes());
    buf.extend_from_slice(value.as_bytes());
    Ok(())
}
struct Reader<'a> {
    body: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(count)
            .ok_or_else(|| invalid("Comprimento inválido."))?;
        let part = self
            .body
            .get(self.at..end)
            .ok_or_else(|| invalid("Dados truncados."))?;
        self.at = end;
        Ok(part)
    }
    fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> io::Result<String> {
        let len = self.u32()? as usize;
        if len > 32768 {
            return Err(invalid("String grande."));
        }
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| invalid("UTF-8 inválido."))
    }
}
pub fn serialize(plan: &QueuePlan) -> io::Result<Vec<u8>> {
    plan.validate()?;
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.push(plan.global_concurrency);
    out.extend_from_slice(&plan.default_queue.to_le_bytes());
    out.extend_from_slice(&plan.next_queue_id.to_le_bytes());
    for path in &plan.category_dirs {
        string(&mut out, path)?;
    }
    out.push(plan.queues.len() as u8);
    for q in &plan.queues {
        out.extend_from_slice(&q.id.to_le_bytes());
        string(&mut out, &q.name)?;
        out.push(q.concurrency);
        out.push(u8::from(q.start_on_launch));
        out.extend_from_slice(&q.scheduled_start.unwrap_or(u16::MAX).to_le_bytes());
        out.extend_from_slice(&q.scheduled_stop.unwrap_or(u16::MAX).to_le_bytes());
        out.push(q.weekdays);
        out.extend_from_slice(&(q.order.len() as u32).to_le_bytes());
        for id in &q.order {
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
    let mut detached: Vec<_> = plan.detached.iter().copied().collect();
    detached.sort_unstable();
    out.extend_from_slice(&(detached.len() as u32).to_le_bytes());
    for id in detached {
        out.extend_from_slice(&id.to_le_bytes());
    }
    if out.len() as u64 > MAX_BYTES - 32 {
        return Err(invalid("Filas muito grandes."));
    }
    out.extend_from_slice(ring::digest::digest(&ring::digest::SHA256, &out).as_ref());
    Ok(out)
}
pub fn deserialize(data: &[u8]) -> io::Result<QueuePlan> {
    if data.len() < 60 || data.len() as u64 > MAX_BYTES {
        return Err(invalid("Arquivo de filas inválido."));
    }
    let (body, checksum) = data.split_at(data.len() - 32);
    if ring::digest::digest(&ring::digest::SHA256, body).as_ref() != checksum {
        return Err(invalid("Checksum das filas não corresponde."));
    }
    let mut r = Reader { body, at: 0 };
    if r.take(8)? != MAGIC {
        return Err(invalid("Versão das filas incompatível."));
    }
    let version = r.u32()?;
    if version != 1 && version != VERSION {
        return Err(invalid("Versão das filas incompatível."));
    }
    let global_concurrency = r.u8()?;
    let default_queue = r.u64()?;
    let next_queue_id = r.u64()?;
    let mut paths = Vec::new();
    for _ in 0..7 {
        paths.push(r.string()?);
    }
    let count = r.u8()? as usize;
    if count == 0 || count > MAX_QUEUES {
        return Err(invalid("Número de filas inválido."));
    }
    let mut queues = Vec::new();
    for _ in 0..count {
        let id = r.u64()?;
        let name = r.string()?;
        let concurrency = r.u8()?;
        let start_on_launch = match r.u8()? {
            0 => false,
            1 => true,
            _ => return Err(invalid("Booleano inválido.")),
        };
        let start = r.u16()?;
        let stop = r.u16()?;
        let weekdays = r.u8()?;
        let size = r.u32()? as usize;
        if size > MAX_TASKS {
            return Err(invalid("Muitas tarefas."));
        }
        let mut order = Vec::with_capacity(size);
        for _ in 0..size {
            order.push(r.u64()?);
        }
        queues.push(Queue {
            id,
            name,
            concurrency,
            order,
            active: false,
            start_on_launch,
            scheduled_start: (start != u16::MAX).then_some(start),
            scheduled_stop: (stop != u16::MAX).then_some(stop),
            weekdays,
        });
    }
    let mut detached = HashSet::new();
    if version >= 2 {
        let count = r.u32()? as usize;
        if count > MAX_TASKS {
            return Err(invalid("Muitas tarefas sem fila."));
        }
        for _ in 0..count {
            if !detached.insert(r.u64()?) {
                return Err(invalid("Tarefa sem fila repetida."));
            }
        }
    }
    if r.at != body.len() {
        return Err(invalid("Dados extras nas filas."));
    }
    let plan = QueuePlan {
        queues,
        detached,
        global_concurrency,
        default_queue,
        next_queue_id,
        category_dirs: paths
            .try_into()
            .map_err(|_| invalid("Categorias inválidas."))?,
    };
    plan.validate()?;
    Ok(plan)
}
pub fn queue_path(dir: &Path) -> PathBuf {
    dir.join("queues-v1.dat")
}
pub fn read_plan(dir: &Path) -> io::Result<QueuePlan> {
    let file = std::fs::File::open(queue_path(dir))?;
    if file.metadata()?.len() > MAX_BYTES {
        return Err(invalid("Arquivo de filas muito grande."));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    deserialize(&bytes)
}
pub fn write_plan(dir: &Path, plan: &QueuePlan) -> io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let bytes = serialize(plan)?;
    let tmp = dir.join("queues-v1.dat.new");
    let target = queue_path(dir);
    {
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(old: *const u16, new: *const u16, flags: u32) -> i32;
    }
    let source: Vec<u16> = tmp.as_os_str().encode_wide().chain(Some(0)).collect();
    let destination: Vec<u16> = target.as_os_str().encode_wide().chain(Some(0)).collect();
    if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
