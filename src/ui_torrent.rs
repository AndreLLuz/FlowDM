// Included in ui.rs to reuse the native control/theme helpers.
unsafe fn open_torrent_with_source(source: &str) {
    open_torrent();
    let h = (*APP).torrent_window;
    if !h.is_null() && (*APP).torrent_worker.is_none() {
        set_text(item(h, 701), source.trim());
    }
}
unsafe fn open_torrent() {
    if (*APP).closing {return;}
    if !(*APP).torrent_window.is_null() {ShowWindow((*APP).torrent_window,5); return;}
    let h=window("Torrent / Magnet — experimental",850,690,(*APP).main,false);
    (*APP).torrent_window=h;
    label(h,"Link magnet ou caminho completo de um arquivo .torrent:",700,[20,15,800,22]);
    edit(h,&startup_argument("--torrent").unwrap_or_default(),701,[20,40,790,28]);
    label(h,"Salvar em uma NOVA subpasta (sem sobrescrever arquivos):",702,[20,77,790,22]);
    let folder=format!("{}\\Torrents-{}",default_folder().display(),std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs());
    edit(h,&startup_argument("--torrent-output").unwrap_or(folder),703,[20,102,790,28]);
    button(h,"Ler metadados",704,[20,142,150,30]);
    button(h,"Cancelar / Novo",705,[190,142,150,30]);
    label(h,"Arquivos: Ctrl+clique seleciona individualmente; Shift seleciona intervalo.",706,[20,182,790,22]);
    ctrl(h,"LISTBOX","",707,TABSTOP|0x00800000|0x00200000|0x0801,[20,208,790,165]);
    label(h,"Limites em KiB/s (0 = sem limite):",708,[20,383,275,22]);
    label(h,"Download",709,[300,383,85,22]); edit(h,"0",710,[390,378,95,28]);
    label(h,"Upload",711,[510,383,65,22]); edit(h,"256",712,[580,378,90,28]);
    button(h,"Aplicar",713,[690,378,120,30]);
    button(h,"Iniciar selecionados",714,[20,421,200,32]);
    button(h,"Pausar",715,[240,421,140,32]);
    button(h,"Continuar",716,[400,421,140,32]);
    label(h,"BitTorrent envia partes aos peers durante o download. Ao concluir, o envio será parado.",717,[20,465,790,24]);
    label(h,"Informe a origem e leia os metadados. Um torrent por vez nesta versão.",718,[20,496,790,135]);
    button(h,"Fechar janela",719,[650,637,160,30]);
    for id in [713,714,715,716] {enable(h,id,false);}
    if (*APP).torrent_worker.is_some() {
        enable(h,704,false);
        set_text(item(h,718),"Transferência em andamento. Aguarde a atualização dos dados.");
    }
    theme(); ShowWindow(h,5);
}
unsafe fn torrent_command(h:Hwnd,id:i32) {
    use crate::torrent::{Command,Worker};
    match id {
        704=>{
            if (*APP).torrent_worker.is_some() {return;}
            let source=get_text(item(h,701)).trim().to_owned();
            let dest=PathBuf::from(get_text(item(h,703)).trim());
            match Worker::prepare(source,dest) {
                Ok(worker)=>{
                    (*APP).torrent_worker=Some(worker);
                    (*APP).torrent_file_count=0;
                    SendMessageW(item(h,707),0x184,0,0);
                    for id in [701,703,704,714,715,716] {enable(h,id,false);}
                    set_text(item(h,718),"Preparando metadados…");
                }
                Err(e)=> {set_text(item(h,718),&format!("{e:#}"));}
            }
        }
        705=>{
            if let Some(worker)=&(*APP).torrent_worker {
                worker.stop();
                set_text(item(h,718),"Encerrando torrent; arquivos já recebidos serão preservados.");
            }
        }
        713|714=>{
            let parse=|id| -> Option<u32> { get_text(item(h,id)).trim().parse::<u32>().ok()?.checked_mul(1024) };
            let (Some(down),Some(up))=(parse(710),parse(712)) else {
                set_text(item(h,718),"Limites inválidos: use números inteiros de 0 a 4194303 KiB/s."); return;
            };
            if let Some(worker)=&(*APP).torrent_worker {
                if id==714 {
                    let files=(0..(*APP).torrent_file_count).filter(|&i|SendMessageW(item(h,707),0x187,i,0)>0).collect::<Vec<_>>();
                    if files.is_empty() {set_text(item(h,718),"Selecione ao menos um arquivo.");return;}
                    worker.send(Command::Start{files,down,up});
                    enable(h,714,false);enable(h,707,false); enable(h,713,true);
                    set_text(item(h,718),"Iniciando torrent…");
                } else {worker.send(Command::Limits{down,up});}
            }
        }
        715=>if let Some(worker)=&(*APP).torrent_worker {worker.send(Command::Pause);},
        716=>if let Some(worker)=&(*APP).torrent_worker {worker.send(Command::Resume);},
        719=>close_window(h),
        _=>{}
    }
}
unsafe fn poll_torrent() {
    use crate::torrent::Event;
    let h=(*APP).torrent_window;
    if let Some(worker)=&(*APP).torrent_worker {
        while let Ok(event)=worker.events.try_recv() {
            if h.is_null() {continue;}
            match event {
                Event::Prepared(files)=>{
                    (*APP).torrent_file_count=files.len();
                    SendMessageW(item(h,707),0x184,0,0);
                    for f in files {
                        let line=format!("{}  —  {}",f.name,size(f.length));
                        SendMessageW(item(h,707),0x180,0,wide(&line).as_ptr() as isize);
                    }
                    SendMessageW(item(h,707),0x185,1,-1);
                    enable(h,707,true);enable(h,714,true);
                    set_text(item(h,718),"Metadados prontos. Selecione os arquivos e clique em Iniciar selecionados.");
                }
                Event::Status(text)|Event::Error(text)=>set_text(item(h,718),&text),
                Event::Stats{text,paused,complete}=>{
                    set_text(item(h,718),&text);
                    enable(h,715,!paused&&!complete);enable(h,716,paused&&!complete);
                }
                Event::Stopped=>{}
            }
        }
    }
    if (*APP).torrent_worker.as_ref().is_some_and(|w|w.finished()) {
        if let Some(mut worker)=(*APP).torrent_worker.take(){worker.join();}
        if !h.is_null() {
            for id in [701,703,704] {enable(h,id,true);}
            for id in [713,714,715,716] {enable(h,id,false);}
        }
    }
}
