#[repr(C)]
struct PropertyFileInfo {
    icon: Handle,
    icon_index: i32,
    attributes: u32,
    display_name: [u16; 260],
    type_name: [u16; 80],
}
#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(
        path: *const u16,
        attributes: u32,
        info: *mut PropertyFileInfo,
        size: u32,
        flags: u32,
    ) -> usize;
}
#[link(name = "user32")]
extern "system" {
    fn DestroyIcon(icon: Handle) -> i32;
}
unsafe fn properties_file_icon(h: Hwnd, name: &str) -> Handle {
    let mut info: PropertyFileInfo = zeroed();
    SHGetFileInfoW(
        wide(name).as_ptr(),
        0x80,
        &mut info,
        size_of::<PropertyFileInfo>() as u32,
        0x100 | 0x10,
    );
    if !info.icon.is_null() {
        let control = ctrl(h, "STATIC", "", 1982, 3, [24, 15, 44, 44]);
        SendMessageW(control, 0x170, info.icon as usize, 0);
    }
    info.icon
}
unsafe fn properties_can_change_source(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && !matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
        && !(*APP)
            .jobs
            .get(&d.id)
            .is_some_and(|job| job.worker.is_some() || job.state.is_some())
        && !crate::transport::part_path_public(Path::new(&d.destination)).exists()
        && !crate::transport::resume_path(Path::new(&d.destination)).exists()
        && !(*APP).replacement_targets.contains_key(&d.id)
}
unsafe fn can_refresh_download_link(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && matches!(d.status, Status::Paused | Status::Queued | Status::Error)
        && (*APP).jobs.get(&d.id).is_some_and(|job| {
            job.worker.is_none()
                && job
                    .state
                    .as_ref()
                    .is_some_and(|state| state.can_replace_link(&d.url, &d.url))
        })
}

unsafe fn arm_link_refresh(h: Hwnd, d: &Download) {
    if !can_refresh_download_link(d) {
        return;
    }
    (*APP).waiting_for_slot.remove(&d.id);
    (*APP).requeue_after_stop.remove(&d.id);
    if let Some(task) = (*APP).downloads.iter_mut().find(|task| task.id == d.id) {
        task.status = Status::Paused;
        task.pause_reason = PauseReason::Manual;
    }
    (*APP).persistence_dirty = true;
    (*APP).link_refresh_capture = Some(h);
    SendMessageW(item(h, 1961), 0xcf, 0, 0);
    enable(h, 1983, true);
    enable(h, 1984, true);
    set_text(
        item(h, 1967),
        "Aguardando novo link. Clique no download original no navegador ou cole o endereço acima.",
    );
    present_window(h);
}

unsafe fn capture_refreshed_download_link(url: &str, headers: Option<&str>) -> bool {
    let Some(h) = (*APP).link_refresh_capture else {
        return false;
    };
    let Some(&(id, _)) = (*APP).property_windows.get(&h) else {
        (*APP).link_refresh_capture = None;
        return false;
    };
    let Some(d) = (*APP).downloads.iter().find(|d| d.id == id) else {
        return false;
    };
    if !can_refresh_download_link(d)
        || d.url == url
        || !(*APP)
            .jobs
            .get(&id)
            .and_then(|job| job.state.as_ref())
            .is_some_and(|state| state.can_replace_link(&d.url, url))
    {
        return false;
    }
    (*APP).link_refresh_capture = None;
    (*APP)
        .pending_browser_headers
        .insert(h, (url.to_owned(), headers.unwrap_or_default().to_owned()));
    set_text(item(h, 1961), url);
    set_text(
        item(h, 1967),
        "Novo endereço capturado. Clique em Retomar novo endereço para verificar o parcial.",
    );
    present_window(h);
    true
}

unsafe fn resume_with_new_address(h: Hwnd, idx: usize, old: Download) {
    let candidate = get_text(item(h, 1961)).trim().to_owned();
    if !can_refresh_download_link(&old)
        || !crate::browser_bridge::valid_url(&candidate)
        || candidate == old.url
    {
        set_text(
            item(h, 1967),
            "Informe um novo endereço HTTP/HTTPS válido para o parcial.",
        );
        return;
    }
    let headers = (*APP)
        .pending_browser_headers
        .get(&h)
        .filter(|(url, _)| url == &candidate)
        .map(|(_, headers)| headers.clone())
        .unwrap_or_default();
    let options = crate::transport::HttpRequestOptions {
        reference: old.reference.clone(),
        username: old.http_username.clone(),
        password: old.http_password.clone(),
        browser_headers: headers.clone(),
        proxy: Default::default(),
        site_credentials: Vec::new(),
    };
    if let Err(error) = options.validate(&candidate) {
        set_text(item(h, 1967), &error.to_string());
        return;
    }
    let state = (*APP)
        .jobs
        .get_mut(&old.id)
        .and_then(|job| job.state.as_mut())
        .unwrap();
    if let Err(error) = state.prepare_link_replacement(&old.url, &candidate) {
        set_text(item(h, 1967), &error.to_string());
        return;
    }
    let d = &mut (&mut (*APP).downloads)[idx];
    d.url = candidate;
    d.browser_headers = headers;
    d.status = Status::Paused;
    d.pause_reason = PauseReason::Manual;
    d.error.clear();
    d.set_resume_capability(None);
    (*APP).waiting_for_slot.remove(&old.id);
    (*APP).requeue_after_stop.remove(&old.id);
    (*APP).persistence_dirty = true;
    // Persist the proposed URL and the original partial identity before any
    // new bytes can arrive. A restart repeats the same validation.
    if let Err(error) = save_persisted_downloads() {
        (&mut (*APP).downloads)[idx] = old;
        set_text(
            item(h, 1967),
            &format!("Não foi possível salvar o novo endereço: {error}"),
        );
        return;
    }
    (*APP).link_refresh_capture = None;
    close_window(h);
    set_text(
        item((*APP).main, 13),
        "Verificando novo endereço e os bytes do parcial antes de retomar…",
    );
    start_real(idx);
    rebuild_list();
    update_controls();
}
unsafe fn properties_can_change_http_options(d: &Download) -> bool {
    d.real
        && !torrent_source(&d.url)
        && !matches!(
            d.status,
            Status::Running | Status::Stopping | Status::Complete
        )
        && !(*APP)
            .jobs
            .get(&d.id)
            .is_some_and(|job| job.worker.is_some())
}
unsafe fn properties_command(h: Hwnd, id: i32) {
    let Some(&(download_id, _)) = (*APP).property_windows.get(&h) else {
        return;
    };
    let Some(idx) = (*APP).downloads.iter().position(|d| d.id == download_id) else {
        close_window(h);
        return;
    };
    let old = (&(*APP).downloads)[idx].clone();
    match id {
        1983 => arm_link_refresh(h, &old),
        1984 => resume_with_new_address(h, idx, old),
        1969 if properties_can_change_source(&old) => {
            let current = PathBuf::from(get_text(item(h, 1959)));
            if let (Some(parent), Some(name)) = (current.parent(), current.file_name()) {
                if let Some(folder) = browse_for_folder(h, 1959, parent.to_path_buf()) {
                    set_text(
                        item(h, 1959),
                        &Path::new(&folder).join(name).to_string_lossy(),
                    );
                }
            }
        }
        1980 => {
            if !file_action(&old, 140, h) {
                MessageBoxW(
                    h,
                    wide(ui_text("Arquivo não encontrado ou excluído")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
        }
        1968 => {
            let destination = get_text(item(h, 1959));
            let url = get_text(item(h, 1961));
            let description = get_text(item(h, 1963));
            let editable_options = properties_can_change_http_options(&old);
            let mut options = crate::transport::HttpRequestOptions {
                reference: old.reference.clone(),
                username: old.http_username.clone(),
                password: old.http_password.clone(),
                browser_headers: old.browser_headers.clone(),
                proxy: Default::default(),
                site_credentials: Vec::new(),
            };
            if editable_options {
                options.reference = get_text(item(h, 1974)).trim().to_owned();
                options.username = get_text(item(h, 1976));
                let password = get_text(item(h, 1978));
                options.password = if password.is_empty() {
                    None
                } else {
                    Some(password)
                };
                let origin_changed = url::Url::parse(&url).ok().map(|u| u.origin())
                    != url::Url::parse(&old.url).ok().map(|u| u.origin());
                if origin_changed && !old.http_username.is_empty() && !options.username.is_empty() {
                    MessageBoxW(h, wide(ui_text("Limpe o usuário e a senha antes de alterar o servidor. Depois configure as credenciais do novo endereço.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                if old.downloaded() > 0
                    && (options.username != old.http_username || options.reference != old.reference)
                {
                    MessageBoxW(h, wide(ui_text("Para alterar usuário ou referência com progresso parcial, cancele o download primeiro. Você pode corrigir a senha do mesmo usuário.")).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
                    return;
                }
                if let Err(e) = options.validate(&url) {
                    MessageBoxW(
                        h,
                        wide(&e.to_string()).as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
            }
            let changed = destination != old.destination || url != old.url;
            if changed {
                if !properties_can_change_source(&old)
                    || !crate::browser_bridge::valid_url(&url)
                    || (*APP).downloads.iter().any(|d| {
                        d.id != download_id && d.destination.eq_ignore_ascii_case(&destination)
                    })
                {
                    MessageBoxW(
                        h,
                        wide(ui_text(
                            "Endereço ou destino inválido, ocupado ou protegido pelo download.",
                        ))
                        .as_ptr(),
                        wide("FlowDM").as_ptr(),
                        0x30,
                    );
                    return;
                }
                if !valid_new_download(h, &url, &destination) {
                    return;
                }
            }
            if old.real && !torrent_source(&old.url) {
                let d = &mut (&mut (*APP).downloads)[idx];
                d.description = description;
                if editable_options {
                    d.reference = options.reference;
                    d.http_username = options.username;
                    d.http_password = options.password;
                }
                if changed {
                    d.destination = destination;
                    d.url = url;
                    d.name = Path::new(&d.destination)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned();
                    d.total = 0;
                    d.total_known = false;
                    d.cancelled_bytes = 0;
                    d.last_rate = 0;
                    d.last_remaining = 0;
                    d.set_resume_capability(None);
                    d.status = Status::Queued;
                    d.error.clear();
                    d.last_attempt_at.clear();
                    d.started_at.clear();
                }
                (*APP).persistence_dirty = true;
                rebuild_list();
                update_controls();
            }
            close_window(h);
        }
        _ => {}
    }
}
unsafe fn open_download_properties(d: Download) {
    if let Some((&h, _)) = (*APP)
        .property_windows
        .iter()
        .find(|(_, (id, _))| *id == d.id)
    {
        present_window(h);
        return;
    }
    let extension = Path::new(&d.name)
        .extension()
        .and_then(|value| value.to_str())
        .map(|value| format!("{} file", value.to_uppercase()))
        .unwrap_or_else(|| ui_text("Tipo desconhecido").to_owned());
    let size_text = if d.total_known {
        format!("{} ({} Bytes)", size(d.total), d.total)
    } else {
        ui_text("Desconhecido").to_owned()
    };
    let result = if !d.error.trim().is_empty() {
        d.error.clone()
    } else if d.status == Status::Cancelled {
        ui_text("O download foi cancelado pelo usuário.").to_owned()
    } else if d.status == Status::Paused {
        ui_text("Download pausado.").to_owned()
    } else {
        status(&d)
    };
    let h = window(
        ui_text("Propriedades do arquivo"),
        700,
        570,
        (*APP).main,
        false,
    );
    let icon = properties_file_icon(h, &d.name);
    (*APP).property_windows.insert(h, (d.id, icon));
    label(h, &d.name, 1951, [82, 22, 590, 30]);
    label(h, ui_text("Tipo:"), 1952, [24, 68, 145, 24]);
    label(h, &extension, 1953, [170, 68, 490, 24]);
    label(h, ui_text("Estado:"), 1954, [24, 98, 145, 24]);
    let progress =
        if matches!(d.status, Status::Paused | Status::Cancelled) && d.total_known && d.total > 0 {
            format!("{}%", decimal(d.list_fraction() * 100.0, 2))
        } else {
            status(&d)
        };
    label(h, &progress, 1955, [170, 98, 490, 24]);
    label(h, ui_text("Tamanho:"), 1956, [24, 128, 145, 24]);
    label(h, &size_text, 1957, [170, 128, 490, 24]);
    label(h, ui_text("Salvar em:"), 1958, [24, 165, 145, 24]);
    edit(h, &d.destination, 1959, [170, 160, 380, 30]);
    button(h, ui_text("Procurar..."), 1969, [560, 160, 110, 30]);
    label(h, ui_text("Endereço:"), 1960, [24, 205, 145, 24]);
    edit(h, &d.url, 1961, [170, 200, 500, 30]);
    label(h, ui_text("Descrição:"), 1962, [24, 245, 145, 24]);
    edit(h, &d.description, 1963, [170, 240, 500, 30]);
    let editable = properties_can_change_source(&d);
    let editable_description = d.real && !torrent_source(&d.url);
    let refreshable = can_refresh_download_link(&d);
    SendMessageW(item(h, 1959), 0xcf, (!editable) as usize, 0);
    SendMessageW(
        item(h, 1961),
        0xcf,
        (!(editable || refreshable)) as usize,
        0,
    );
    SendMessageW(item(h, 1963), 0xcf, (!editable_description) as usize, 0);
    enable(h, 1969, editable);
    if !editable {
        label(
            h,
            if refreshable {
                "Destino protegido. O novo endereço será verificado antes de retomar."
            } else {
                ui_text(
                    "Destino e endereço protegidos enquanto houver arquivo parcial ou concluído.",
                )
            },
            1970,
            [24, 272, 646, 30],
        );
    }
    label(h, ui_text("Página de origem:"), 1971, [24, 310, 145, 24]);
    label(
        h,
        if d.reference.is_empty() {
            ui_text("Desconhecido")
        } else {
            &d.reference
        },
        1972,
        [170, 310, 500, 24],
    );
    label(
        h,
        tr((*APP).language, "reference"),
        1973,
        [24, 344, 145, 24],
    );
    edit(h, &d.reference, 1974, [170, 340, 500, 30]);
    label(h, ui_text("Usuário"), 1975, [24, 382, 145, 24]);
    edit(h, &d.http_username, 1976, [170, 378, 215, 30]);
    label(h, ui_text("Senha"), 1977, [400, 382, 80, 24]);
    ctrl(
        h,
        "EDIT",
        d.http_password.as_deref().unwrap_or(""),
        1978,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [480, 378, 190, 30],
    );
    for id in [1974, 1976, 1978] {
        enable(h, id, properties_can_change_http_options(&d));
    }
    label(
        h,
        ui_text("Senha apenas nesta sessão. Autenticação Basic por HTTPS."),
        1979,
        [24, 412, 646, 24],
    );
    label(h, ui_text("Última tentativa:"), 1964, [24, 449, 145, 24]);
    label(h, &d.last_attempt_at, 1965, [170, 449, 490, 24]);
    label(h, ui_text("Resultado:"), 1966, [24, 478, 145, 24]);
    label(h, &result, 1967, [170, 478, 500, 42]);
    button(h, "Capturar novo endereço", 1983, [24, 530, 195, 30]);
    button(h, "Retomar novo endereço", 1984, [226, 530, 187, 30]);
    enable(h, 1983, refreshable);
    enable(h, 1984, refreshable);
    button(h, ui_text("Abrir"), 1980, [420, 530, 120, 30]);
    enable(h, 1980, completed_local_file(&d).is_some());
    button(h, ui_text("OK"), 1968, [550, 530, 120, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
