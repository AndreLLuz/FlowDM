unsafe fn options_tab_visibility(h: Hwnd) {
    let tab = (*APP).options_tab;
    let starts = [5000, 5100, 5200, 5300, 5400, 5500, 5600, 5700, 5800];

    // Close combo popups before changing pages; their drop-down windows can
    // otherwise remain painted after their parent control is hidden.
    for id in [5203, 531, 541, 5704] {
        let control = item(h, id);
        if !control.is_null() {
            SendMessageW(control, 0x14f, 0, 0);
        }
    }

    // Hide every page first, then reveal only the selected one. This avoids
    // old page controls painting over the active page during fast tab changes.
    for start in starts {
        for id in start..(start + 100) {
            show(h, id, false);
        }
    }
    for id in [531, 532, 533, 534, 537, 541] {
        show(h, id, false);
    }
    if let Some(start) = starts.get(tab) {
        for id in *start..(*start + 100) {
            show(h, id, true);
        }
    }
    show(h, 531, tab == 4);
    show(h, 532, tab == 3);
    show(h, 534, tab == 2);
    show(h, 537, tab == 0);
    show(h, 541, tab == 3);
    for i in 0..9 {
        let name = [
            ui_text("Geral"),
            ui_text("Tipos de arquivos"),
            ui_text("Salvar"),
            ui_text("Downloads"),
            ui_text("Conexão"),
            ui_text("Proxy/Socks"),
            ui_text("Sites e Usuários"),
            ui_text("Dial Up / VPN"),
            ui_text("Sons"),
        ][i];
        let caption = if tab == i {
            format!("• {name}")
        } else {
            name.to_owned()
        };
        set_text(item(h, 590 + i as i32), &caption);
    }
    repaint_options(h);
}
unsafe fn custom_save_categories_path() -> PathBuf {
    (*APP).persistence_dir.join("custom-save-categories.json")
}
unsafe fn load_custom_save_categories() -> Vec<CustomSaveCategory> {
    std::fs::read_to_string(custom_save_categories_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}
unsafe fn save_custom_save_categories(categories: &[CustomSaveCategory]) -> bool {
    serde_json::to_vec_pretty(categories)
        .ok()
        .map(|bytes| std::fs::write(custom_save_categories_path(), bytes).is_ok())
        .unwrap_or(false)
}

fn default_downloads_folder() -> String {
    let mut path = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    path.push("Downloads");
    let mut result = path.to_string_lossy().into_owned();
    if !result.ends_with('\\') {
        result.push('\\');
    }
    result
}

fn read_ie_proxy_setting(value_name: &str) -> Option<String> {
    let output = std::process::Command::new("reg.exe")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
            "/v",
            value_name,
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .find_map(|line| {
            let mut fields = line.split_whitespace();
            let name = fields.next()?;
            if !name.eq_ignore_ascii_case(value_name) {
                return None;
            }
            fields.next()?;
            let value = fields.collect::<Vec<_>>().join(" ");
            (!value.is_empty()).then_some(value)
        })
}

unsafe fn import_system_proxy_settings(h: Hwnd) {
    for radio_id in 5510..=5513 {
        set_check(h, radio_id, radio_id == 5511);
    }
    enable_manual_proxy(h, false);
}
unsafe fn enable_manual_proxy(h: Hwnd, manual: bool) {
    for id in [5523, 5528, 5529, 5530, 5532, 5533, 5540] {
        enable(h, id, manual);
    }
}
unsafe fn load_proxy_controls(h: Hwnd) {
    let proxy = read_download_proxy(&(*APP).persistence_dir).unwrap_or_default();
    for id in 5510..=5513 {
        set_check(h, id, id == [5510, 5511, 5513][proxy.mode as usize]);
    }
    for (id, value) in [
        (5523, &proxy.host),
        (5528, &proxy.port),
        (5529, &proxy.username),
        (5530, &proxy.password),
        (5540, &proxy.bypass),
    ] {
        set_text(item(h, id), value);
    }
    set_check(h, 5532, proxy.http);
    set_check(h, 5533, proxy.https);
    enable_manual_proxy(h, proxy.mode == 2);
}
unsafe fn save_proxy_controls(h: Hwnd) -> std::io::Result<()> {
    // Refuse to overwrite an unreadable credential file.
    read_download_proxy(&(*APP).persistence_dir)?;
    let proxy = crate::transport::DownloadProxy {
        mode: if check(h, 5513) {
            2
        } else if check(h, 5511) {
            1
        } else {
            0
        },
        host: get_text(item(h, 5523)).trim().to_owned(),
        port: get_text(item(h, 5528)).trim().to_owned(),
        username: get_text(item(h, 5529)),
        password: get_text(item(h, 5530)),
        http: check(h, 5532),
        https: check(h, 5533),
        bypass: get_text(item(h, 5540)),
    };
    save_download_proxy(&(*APP).persistence_dir, &proxy)
}

unsafe fn update_proxy_socks_controls(h: Hwnd) {
    let socks_available = !check(h, 5560) || !check(h, 5565) || !check(h, 5570);
    enable(h, 5575, socks_available);
    let socks_active = socks_available && check(h, 5575);
    for id in [5576, 5577, 5578, 5579, 5580, 5581, 5582] {
        enable(h, id, socks_active);
    }
}

unsafe fn open_proxy_advanced_dialog() {
    if !(*APP).proxy_advanced_window.is_null() {
        present_window((*APP).proxy_advanced_window);
        return;
    }
    let h = window("Ajustes proxy avançados", 450, 565, (*APP).options, false);
    (*APP).proxy_advanced_window = h;
    for (title, check_id, edit_base, y) in [
        ("Usar proxy HTTP", 5560, 5561, 12),
        ("Usar proxy HTTPS", 5565, 5566, 103),
        ("Usar proxy FTP", 5570, 5571, 194),
    ] {
        checkbox(h, title, check_id, [20, y + 2, 400, 24]);
        for (offset, caption, x, width) in [
            (0, "Proxy", 20, 140),
            (1, "Porta", 172, 50),
            (2, "Usuário", 228, 82),
            (3, "Senha", 320, 92),
        ] {
            label(
                h,
                caption,
                5590 + ((check_id - 5560) / 5) * 4 + offset,
                [x, y + 27, width, 22],
            );
        }
        for (offset, x, width) in [(0, 20, 140), (1, 172, 50), (2, 228, 82), (3, 320, 92)] {
            edit(h, "", edit_base + offset, [x, y + 49, width, 25]);
        }
        set_check(h, check_id, true);
    }
    checkbox(h, "Usar socks", 5575, [20, 287, 180, 24]);
    label(h, "Endereço servidor socks", 5586, [20, 311, 140, 22]);
    label(h, "Porta", 5587, [172, 311, 50, 22]);
    label(h, "Usuário", 5588, [228, 311, 82, 22]);
    label(h, "Senha", 5589, [320, 311, 92, 22]);
    edit(h, "", 5576, [20, 333, 140, 25]);
    edit(h, "", 5577, [172, 333, 50, 25]);
    edit(h, "", 5578, [228, 333, 82, 25]);
    edit(h, "", 5579, [320, 333, 92, 25]);
    radio(h, "Socks 5", 5580, [20, 363, 100, 24], true);
    radio(h, "Socks 4", 5581, [20, 390, 100, 24], false);
    checkbox(h, "Proxy DNS", 5582, [132, 363, 140, 24]);
    label(
        h,
        "Nota: O FlowDM usará SOCKS somente nos protocolos desmarcados acima.",
        5602,
        [20, 416, 405, 34],
    );
    set_check(h, 5580, true);
    button(h, "Obter do sistema", 5583, [20, 462, 125, 28]);
    button(h, ui_text("OK"), 5584, [145, 510, 82, 28]);
    button(h, ui_text("Cancelar"), 5585, [246, 510, 90, 28]);
    update_proxy_socks_controls(h);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe extern "system" fn initial_folder_callback(
    h: Hwnd,
    message: u32,
    _selection: isize,
    initial_path: isize,
) -> i32 {
    if message == 1 {
        SendMessageW(h, 0x467, 1, initial_path); // BFFM_SETSELECTIONW
    }
    0
}

unsafe fn browse_for_folder(owner: Hwnd, target_id: i32, initial: PathBuf) -> Option<String> {
    let initial_text = initial.to_string_lossy().into_owned();
    let initial_wide = wide(&initial_text);
    let title = wide(ui_text("Selecionar pasta"));
    let mut display_name = vec![0u16; 32768];
    let mut info = BrowseInfoW {
        owner,
        root: null_mut(),
        display_name: display_name.as_mut_ptr(),
        title: title.as_ptr(),
        flags: 0x1 | 0x40,
        callback: Some(initial_folder_callback),
        param: initial_wide.as_ptr() as isize,
        image: 0,
    };
    let pidl = SHBrowseForFolderW(&mut info);
    if pidl.is_null() {
        return None;
    }
    let mut selected = vec![0u16; 32768];
    let result = if SHGetPathFromIDListW(pidl, selected.as_mut_ptr()) != 0 {
        let len = selected
            .iter()
            .position(|ch| *ch == 0)
            .unwrap_or(selected.len());
        let mut text = String::from_utf16_lossy(&selected[..len]);
        if !text.ends_with('\\') {
            text.push('\\');
        }
        set_text(item(owner, target_id), &text);
        Some(text)
    } else {
        None
    };
    CoTaskMemFree(pidl);
    result
}

unsafe fn browse_for_category_folder(owner: Hwnd) {
    let mut initial = std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    initial.push("Documents");
    let _ = browse_for_folder(owner, 5229, initial);
}

unsafe fn refresh_save_category_view(h: Hwnd) {
    let selected = SendMessageW(item(h, 5203), 0x147, 0, 0); // CB_GETCURSEL
    if selected < 0 {
        return;
    }
    let index = selected as usize;
    if index < CATS.len() {
        let name = CATS[index];
        set_text(
            item(h, 5205),
            &format!("Pasta de download padrão para categoria \"{}\" ", name).trim_end(),
        );
        let folder = (*APP)
            .queue_plan
            .category_dirs
            .get(index)
            .cloned()
            .unwrap_or_else(|| default_downloads_folder());
        let shown = if index < FOLDERS.len()
            && PathBuf::from(&folder) == queues::category_default_folder(&default_folder(), index)
        {
            format!("{}\\", FOLDERS[index])
        } else {
            folder
        };
        set_text(item(h, 5206), &shown);
        if index == 0 {
            set_text(
                item(h, 5214),
                "Tipos de arquivos que não estão listados em qualquer outra categoria",
            );
        } else {
            let (extensions, _, _) = category_properties(index);
            set_text(item(h, 5214), &extensions);
        }
        set_check(h, 534, (*APP).remember_path);
        enable(h, 5204, (1..=5).contains(&index));
        return;
    }
    let categories = load_custom_save_categories();
    let Some(category) = categories.get(index - CATS.len()) else {
        return;
    };
    set_text(
        item(h, 5205),
        &format!(
            "Pasta de download padrão para categoria \"{}\" ",
            category.name
        )
        .trim_end(),
    );
    set_text(item(h, 5206), &category.folder);
    set_text(item(h, 5214), &category.extensions);
    set_check(h, 534, category.remember_last_path);
    enable(h, 5204, true);
}

unsafe fn open_new_save_category_dialog() {
    if !(*APP).add_save_category_window.is_null() {
        present_window((*APP).add_save_category_window);
        SetFocus(item((*APP).add_save_category_window, 5221));
        return;
    }
    let h = window(
        ui_text("Adicionando a categoria na lista de categorias do FlowDM."),
        525,
        410,
        (*APP).options,
        false,
    );
    (*APP).add_save_category_window = h;
    label(h, ui_text("Nome de categoria"), 5220, [14, 18, 390, 22]);
    ctrl(
        h,
        "EDIT",
        "",
        5221,
        TABSTOP | 0x00800000 | 0x0080,
        [14, 42, 390, 30],
    );
    button(h, ui_text("OK"), 5232, [420, 42, 88, 32]);
    button(h, ui_text("Cancelar"), 5233, [420, 84, 88, 32]);
    label(
        h,
        ui_text("Colocar nesta categoria os seguintes tipos de arquivos:"),
        5222,
        [14, 82, 390, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5223,
        TABSTOP | 0x00800000 | 0x0004 | 0x0040,
        [14, 106, 390, 36],
    );
    label(
        h,
        ui_text("Nota: separe as extensões de arquivo com espaços (ex.: avi mpg mpeg)"),
        5224,
        [14, 145, 390, 24],
    );
    label(
        h,
        "────────────────────────────────────────",
        5234,
        [14, 171, 494, 12],
    );
    checkbox_multiline(
        h,
        ui_text("Automaticamente coloque nesta categoria os arquivos dos seguintes sites:"),
        5225,
        [14, 187, 494, 28],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5226,
        TABSTOP | 0x00800000 | 0x0004 | 0x0040,
        [14, 218, 494, 36],
    );
    label(
        h,
        ui_text("Separe os nomes por espaços. Você pode usar asterisco como curinga."),
        5227,
        [14, 257, 494, 24],
    );
    enable(h, 5226, false);
    enable(h, 5227, false);
    label(
        h,
        "────────────────────────────────────────",
        5235,
        [14, 285, 494, 12],
    );
    label(
        h,
        ui_text("Salvar futuros downloads desta categoria na seguinte pasta:"),
        5228,
        [14, 302, 494, 22],
    );
    edit(h, &default_downloads_folder(), 5229, [14, 327, 390, 32]);
    button(h, ui_text("Procurar..."), 5231, [415, 327, 93, 32]);
    checkbox(
        h,
        ui_text("Lembrar o último caminho usado"),
        5230,
        [14, 366, 390, 26],
    );
    set_check(h, 5230, false);
    for id in [
        5220, 5221, 5222, 5223, 5224, 5225, 5226, 5227, 5228, 5229, 5230, 5231, 5232, 5233,
    ] {
        set_small_control_font(h, id, if id == 5224 || id == 5227 { 9 } else { 10 });
    }
    theme();
    ShowWindow(h, 5);
    SetFocus(item(h, 5221));
    present_window(h);
}

unsafe fn open_edit_standard_category(index: usize) {
    if !(1..=5).contains(&index) {
        return;
    }
    (*APP).editing_standard_category = index as isize;
    open_new_save_category_dialog();
    let h = (*APP).add_save_category_window;
    if h.is_null() {
        return;
    }
    SetWindowTextW(h, wide("Editando as propriedades da categoria.").as_ptr());
    let (extensions, auto_sites, sites) = category_properties(index);
    set_text(item(h, 5221), CATS[index]);
    SendMessageW(item(h, 5221), 0x00cf, 1, 0);
    set_text(item(h, 5223), &extensions);
    set_check(h, 5225, auto_sites);
    set_text(item(h, 5226), &sites);
    enable(h, 5226, auto_sites);
    enable(h, 5227, auto_sites);
    set_text(item(h, 5229), &(*APP).queue_plan.category_dirs[index]);
    set_check(h, 5230, (*APP).remember_path);
    SetFocus(item(h, 5223));
}

unsafe fn commit_standard_category_edit(h: Hwnd, index: usize) {
    let mut values = load_category_overrides();
    let updated = StandardCategoryOverride {
        index,
        extensions: get_text(item(h, 5223))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        auto_sites: check(h, 5225),
        sites: get_text(item(h, 5226))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
    };
    if let Some(existing) = values.iter_mut().find(|value| value.index == index) {
        *existing = updated;
    } else {
        values.push(updated);
    }
    if !save_category_overrides(&values) {
        MessageBoxW(
            h,
            wide("Não foi possível salvar as propriedades da categoria.").as_ptr(),
            wide("FlowDM").as_ptr(),
            0x10,
        );
        return;
    }
    let folder = get_text(item(h, 5229)).trim().to_owned();
    if !folder.is_empty() {
        (*APP).queue_plan.category_dirs[index] = folder.trim_end_matches('\\').to_owned();
        (*APP).remembered_paths[index] = (*APP).queue_plan.category_dirs[index].clone();
        (*APP).queue_dirty = true;
    }
    (*APP).remember_path = check(h, 5230);
    refresh_save_category_view((*APP).options);
    (*APP).editing_standard_category = -1;
    close_window(h);
}

unsafe fn commit_new_save_category(h: Hwnd) {
    let name = get_text(item(h, 5221)).trim().to_owned();
    if name.is_empty() {
        MessageBoxW(
            h,
            wide(ui_text("Digite o nome da categoria.")).as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    if name
        .chars()
        .any(|ch| ch == '\r' || ch == '\n' || ch == '\t')
    {
        MessageBoxW(
            h,
            wide(ui_text(
                "O nome da categoria não pode conter quebras de linha.",
            ))
            .as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    let mut categories = load_custom_save_categories();
    if CATS.iter().any(|item| item.eq_ignore_ascii_case(&name))
        || categories
            .iter()
            .any(|item| item.name.eq_ignore_ascii_case(&name))
    {
        MessageBoxW(
            h,
            wide(ui_text("Já existe uma categoria com esse nome.")).as_ptr(),
            wide(ui_text("Categoria")).as_ptr(),
            0x30,
        );
        SetFocus(item(h, 5221));
        return;
    }
    let mut folder = get_text(item(h, 5229)).trim().to_owned();
    if folder.is_empty() {
        folder = default_downloads_folder();
    }
    let category = CustomSaveCategory {
        name: name.clone(),
        extensions: get_text(item(h, 5223))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        auto_sites: check(h, 5225),
        sites: get_text(item(h, 5226))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" "),
        folder,
        remember_last_path: check(h, 5230),
    };
    categories.push(category.clone());
    if !save_custom_save_categories(&categories) {
        MessageBoxW(
            h,
            wide(ui_text("Não foi possível salvar a categoria.")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x10,
        );
        return;
    }
    let parent = (*APP).options;
    if !parent.is_null() {
        let combo = item(parent, 5203);
        let index = SendMessageW(combo, 0x14a, 0, wide(&name).as_ptr() as isize);
        if index >= 0 {
            SendMessageW(combo, 0x14e, index as usize, 0);
        }
        refresh_save_category_view(parent);
    }
    close_window(h);
}
