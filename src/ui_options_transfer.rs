unsafe fn open_progress_options() {
    if !(*APP).progress_options.is_null() {
        present_window((*APP).progress_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window(
        "Personalizar diálogo de progresso de download",
        440,
        350,
        (*APP).options,
        false,
    );
    (*APP).progress_options = h;
    label(h, "Iniciar visualização:", 5340, [12, 12, 390, 24]);
    let combo = ctrl(
        h,
        "COMBOBOX",
        "",
        5341,
        TABSTOP | 0x200003,
        [12, 40, 210, 24],
    );
    for text in [
        "Tamanho normal",
        "Minimizado",
        "Não mostrar",
        "Minimizar para a barra",
    ] {
        SendMessageW(combo, 0x143, 0, wide(text).as_ptr() as isize);
    }
    SendMessageW(combo, 0x14e, preferences.progress_start as usize, 0);
    label(h, "Nota: A opção \"Iniciar visualização\" não se relaciona ao processamento de filas. Quando o FlowDM está processando filas, o diálogo \"Progresso do download\" sempre inicia minimizado na Área de Notificação do sistema.", 5342, [12, 74, 400, 92]);
    checkbox(
        h,
        "Mostrar aba \"Limitar velocidade\"",
        5343,
        [12, 176, 390, 25],
    );
    set_check(h, 5343, preferences.progress_show_speed);
    checkbox(
        h,
        "Mostrar aba \"Opções ao concluir\"",
        5344,
        [12, 208, 390, 25],
    );
    set_check(h, 5344, preferences.progress_show_completion);
    checkbox(
        h,
        "Mostrar botões \"Ocultar aba\"",
        5345,
        [12, 240, 390, 25],
    );
    set_check(h, 5345, preferences.progress_show_hide_buttons);
    button(h, "OK", 5346, [130, 290, 82, 28]);
    button(h, "Cancelar", 5347, [230, 290, 90, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_start_download_options() {
    if !(*APP).start_download_options.is_null() {
        present_window((*APP).start_download_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window(
        "Personalizar diálogo \"Iniciar download\"",
        500,
        330,
        (*APP).options,
        false,
    );
    (*APP).start_download_options = h;
    checkbox(
        h,
        "Ver mensagem de início de download",
        5350,
        [18, 22, 450, 27],
    );
    set_check(h, 5350, preferences.start_show_confirmation);
    checkbox(
        h,
        "Não começar a baixar, somente adicionar arquivos à fila",
        5351,
        [48, 51, 430, 28],
    );
    set_check(h, 5351, preferences.start_queue_only);
    enable(h, 5351, preferences.start_show_confirmation);
    label(
        h,
        "────────────────────────────────────────────────────────────────",
        5357,
        [18, 80, 455, 1],
    );
    label(h, "As opções de painel final por grupo e visualização Detalhes não se aplicam: o FlowDM ainda não tem inclusão em lote nem diálogo Salvar como separado.", 5358, [18, 100, 455, 76]);
    button(h, "OK", 5355, [170, 230, 82, 28]);
    button(h, "Cancelar", 5356, [265, 230, 90, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn open_antivirus_options() {
    if !(*APP).antivirus_options.is_null() {
        present_window((*APP).antivirus_options);
        return;
    }
    let preferences = read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    let h = window("Procurar vírus", 650, 510, (*APP).options, false);
    (*APP).antivirus_options = h;
    label(
        h,
        "Executável do programa antivírus",
        5360,
        [12, 12, 500, 24],
    );
    edit(
        h,
        &preferences.antivirus_executable,
        5361,
        [12, 40, 470, 28],
    );
    button(h, "Procurar", 5362, [495, 40, 120, 28]);
    label(
        h,
        "Parâmetros da linha de comando (use [File] para o arquivo)",
        5363,
        [12, 76, 590, 24],
    );
    edit(
        h,
        &preferences.antivirus_arguments,
        5364,
        [12, 104, 603, 28],
    );
    label(h, "Se você quiser executar um programa antivírus ao concluir o download, digite ou defina o caminho completo do executável. Se o FlowDM conhecer os parâmetros necessários do antivírus, eles serão definidos automaticamente. Caso contrário, defina-os em \"Parâmetros da linha de comando\" conforme a documentação do antivírus.\nO arquivo verificado entre parâmetros deve ser escrito como\n[File]\n(você também deve digitar colchetes). Se nenhum parâmetro for definido, o FlowDM executará o programa antivírus anexando o caminho completo do arquivo baixado.\n\nOs antivírus modernos possuem proteção em tempo real, que verifica operações com arquivos e inclui os downloads do FlowDM. Configure uma verificação adicional apenas quando necessário. Em alguns casos, a proteção em tempo real pode deixar a montagem dos arquivos mais lenta. Siga a documentação do antivírus ao adicionar exceções e configurar esta janela.", 5365, [12, 144, 603, 365]);
    button(h, "OK", 5366, [190, 445, 82, 30]);
    button(h, "Cancelar", 5367, [290, 445, 90, 30]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
unsafe fn browse_antivirus(owner: Hwnd) {
    let filter = wide("Executáveis (*.exe)\0*.exe\0Todos os arquivos (*.*)\0*.*\0");
    let mut file = vec![0u16; 32768];
    let initial = wide("C:\\Program Files (x86)");
    let title = wide("Selecionar antivírus");
    let mut data = OpenFileNameW {
        size: size_of::<OpenFileNameW>() as u32,
        owner,
        instance: null_mut(),
        filter: filter.as_ptr(),
        custom_filter: null_mut(),
        max_custom_filter: 0,
        filter_index: 1,
        file: file.as_mut_ptr(),
        max_file: file.len() as u32,
        file_title: null_mut(),
        max_file_title: 0,
        initial_dir: initial.as_ptr(),
        title: title.as_ptr(),
        flags: 0x1000 | 0x800 | 0x80000,
        file_offset: 0,
        file_extension: 0,
        default_extension: null(),
        custom_data: 0,
        hook: null_mut(),
        template_name: null(),
        reserved: null_mut(),
        reserved_dword: 0,
        flags_ex: 0,
    };
    if get_open_file_name_native(&mut data) != 0 {
        let len = file.iter().position(|c| *c == 0).unwrap_or(file.len());
        set_text(item(owner, 5361), &String::from_utf16_lossy(&file[..len]));
    }
}

fn split_antivirus_arguments(template: &str, file: &Path) -> Vec<String> {
    let mut arguments = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut started = false;
    for character in template.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            value if value.is_whitespace() && !quoted => {
                if started {
                    arguments.push(std::mem::take(&mut current));
                    started = false;
                }
            }
            value => {
                current.push(value);
                started = true;
            }
        }
    }
    if started {
        arguments.push(current);
    }
    let path = file.to_string_lossy();
    let has_file = arguments.iter().any(|argument| argument.contains("[File]"));
    for argument in &mut arguments {
        *argument = argument.replace("[File]", &path);
    }
    if !has_file {
        arguments.push(path.into_owned());
    }
    arguments
}

fn launch_configured_antivirus(directory: &Path, file: &Path) -> std::io::Result<bool> {
    use std::os::windows::process::CommandExt;
    let preferences = read_download_preferences(directory)?;
    if preferences.antivirus_executable.trim().is_empty() {
        return Ok(false);
    }
    let executable = PathBuf::from(preferences.antivirus_executable.trim());
    if !executable.is_absolute() || !executable.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "O executável antivírus configurado não foi encontrado.",
        ));
    }
    std::process::Command::new(executable)
        .args(split_antivirus_arguments(
            &preferences.antivirus_arguments,
            file,
        ))
        .creation_flags(0x08000000)
        .spawn()?;
    Ok(true)
}

#[cfg(test)]
mod antivirus_argument_tests {
    use super::split_antivirus_arguments;
    use std::path::Path;
    #[test]
    fn substitutes_file_as_one_argument_and_appends_when_omitted() {
        let file = Path::new("C:\\Downloads\\two words.zip");
        assert_eq!(
            split_antivirus_arguments("--quiet [File]", file),
            vec!["--quiet", "C:\\Downloads\\two words.zip"]
        );
        assert_eq!(
            split_antivirus_arguments("--scan=\"[File]\"", file),
            vec!["--scan=C:\\Downloads\\two words.zip"]
        );
        assert_eq!(
            split_antivirus_arguments("--quiet", file),
            vec!["--quiet", "C:\\Downloads\\two words.zip"]
        );
    }
}
const SERVER_CONNECTION_CHOICES: [u8; 6] = crate::transport::HTTP_CONNECTION_CHOICES;
const SERVER_PROTOCOLS: [&str; 5] = ["http://", "https://", "ftp://", "rtmp://", "mms://"];

unsafe fn update_dialup_controls(h: Hwnd) {
    let requested = check(h, 5701);
    let has_profile = SendMessageW(item(h, 5704), 0x147, 0, 0) >= 0;
    let active = requested && has_profile;
    enable(h, 5704, requested);
    for control in [5706, 5708, 5709, 5712, 5713, 5716] {
        enable(h, control, active);
    }
}

const SOUND_EVENTS: [&str; 4] = [
    "Download concluído",
    "Falha no download",
    "Fila iniciada",
    "Fila encerrada",
];

fn decoded_sound_event(data: &[u8], row: usize) -> Option<(bool, String)> {
    let values: Vec<(bool, String)> = serde_json::from_slice(data).ok()?;
    values.get(row).cloned()
}

fn configured_sound_event(data: &[u8], row: usize) -> Option<String> {
    let (enabled, path) = decoded_sound_event(data, row)?;
    (enabled && !path.trim().is_empty()).then_some(path)
}

#[cfg(test)]
mod sound_event_tests {
    use super::{configured_sound_event, decoded_sound_event};

    #[test]
    fn sound_event_requires_enabled_and_nonempty_path() {
        let data = br#"[[true,"C:\\sounds\\done.wav"],[false,"C:\\sounds\\fail.wav"]]"#;
        assert_eq!(
            configured_sound_event(data, 0).as_deref(),
            Some("C:\\sounds\\done.wav")
        );
        assert_eq!(configured_sound_event(data, 1), None);
        assert_eq!(configured_sound_event(data, 2), None);
    }

    #[test]
    fn sound_event_ignores_malformed_or_empty_configuration() {
        assert_eq!(decoded_sound_event(b"not json", 0), None);
        assert_eq!(configured_sound_event(br#"[[true,"  "]]"#, 0), None);
    }
}

unsafe fn play_sound_event(row: usize) {
    if row >= SOUND_EVENTS.len() {
        return;
    }
    let path = (*APP).persistence_dir.join("sound-events.json");
    let Some(sound) = std::fs::read(path)
        .ok()
        .and_then(|bytes| configured_sound_event(&bytes, row))
    else {
        return;
    };
    let _ = PlaySoundW(wide(&sound).as_ptr(), null_mut(), 0x20000 | 1 | 2);
}

const BROWSE_SOUND_EVENT_MESSAGE: u32 = 0x8004;

#[repr(C)]
struct SoundListChange {
    header: NmHdr,
    row: i32,
    subitem: i32,
    new_state: u32,
    old_state: u32,
    changed: u32,
    action_point: Point,
    param: isize,
}

unsafe fn sound_file(list: Hwnd, row: usize) -> String {
    let mut buffer = vec![0u16; 32768];
    let mut entry: LvItem = zeroed();
    entry.sub = 1;
    entry.text = buffer.as_mut_ptr();
    entry.text_max = buffer.len() as i32;
    let count = SendMessageW(list, 0x1073, row, &mut entry as *mut _ as isize).max(0) as usize;
    String::from_utf16_lossy(&buffer[..count])
}

unsafe fn selected_sound_row(h: Hwnd) -> usize {
    SendMessageW(item(h, 5804), 0x100c, usize::MAX, 2).max(0) as usize
}

unsafe fn update_sound_buttons(h: Hwnd) {
    let list = item(h, 5804);
    let row = selected_sound_row(h);
    enable(h, 5821, !sound_file(list, row).is_empty());
}

unsafe fn browse_sound(h: Hwnd) {
    browse_sound_for_row(h, selected_sound_row(h));
}

unsafe fn browse_sound_for_row(h: Hwnd, row: usize) {
    if row >= SOUND_EVENTS.len() {
        return;
    }
    let list = item(h, 5804);
    let mut selected: LvItem = zeroed();
    selected.state = 2;
    selected.state_mask = 2;
    SendMessageW(list, 0x102b, row, &selected as *const _ as isize);
    let filter = wide("Arquivos de som WAV (*.wav)\0*.wav\0");
    let initial = wide(&default_downloads_folder());
    let title = wide("Selecionar arquivo de som");
    let mut file = vec![0u16; 32768];
    let mut data: OpenFileNameW = zeroed();
    data.size = size_of::<OpenFileNameW>() as u32;
    data.owner = h;
    data.filter = filter.as_ptr();
    data.filter_index = 1;
    data.file = file.as_mut_ptr();
    data.max_file = file.len() as u32;
    data.initial_dir = initial.as_ptr();
    data.title = title.as_ptr();
    data.flags = 0x1000 | 0x800 | 0x80000 | 8;
    if get_open_file_name_native(&mut data) != 0 {
        let len = file.iter().position(|&c| c == 0).unwrap_or(file.len());
        cell(list, row, 1, &String::from_utf16_lossy(&file[..len]), false);
        let mut state: LvItem = zeroed();
        state.state = 0x2002;
        state.state_mask = 0xf002;
        (*APP).sound_programmatic_update = true;
        SendMessageW(list, 0x102b, row, &state as *const _ as isize);
        (*APP).sound_programmatic_update = false;
        update_sound_buttons(h);
    }
}

unsafe fn preview_sound(h: Hwnd) {
    let path = sound_file(item(h, 5804), selected_sound_row(h));
    if !path.is_empty() && PlaySoundW(wide(&path).as_ptr(), null_mut(), 0x20000 | 1 | 2) == 0 {
        MessageBoxW(
            h,
            wide("Não foi possível reproduzir o arquivo de som.").as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
    }
}

unsafe fn save_sound_options(h: Hwnd) -> std::io::Result<()> {
    let list = item(h, 5804);
    let values: Vec<(bool, String)> = (0..SOUND_EVENTS.len())
        .map(|row| {
            let checked = SendMessageW(list, 0x102c, row, 0xf000) == 0x2000;
            (checked, sound_file(list, row))
        })
        .collect();
    let bytes = serde_json::to_vec(&values).map_err(std::io::Error::other)?;
    std::fs::write((*APP).persistence_dir.join("sound-events.json"), bytes)
}

unsafe fn load_download_limits(h: Hwnd) {
    let config = (*APP).volume_quota.config();
    set_check(h, 5408, config.enabled);
    set_text(item(h, 5410), &config.size_mb.to_string());
    set_text(item(h, 5416), &config.period_hours.to_string());
    set_check(h, 5412, config.warn);
    if let Some(error) = (*APP).volume_quota.error() {
        if !(*APP).main.is_null() {
            set_text(item((*APP).main, 13), &error);
        }
    }
}
unsafe fn save_download_limits(h: Hwnd) -> bool {
    let limits_active = check(h, 5408);
    let size = get_text(item(h, 5410)).trim().parse::<u64>();
    let hours = get_text(item(h, 5416)).trim().parse::<u64>();
    let (size_mb, period_hours) = match (size, hours) {
        (Ok(size), Ok(hours)) if size > 0 && hours > 0 => (size, hours),
        _ if !limits_active => (200, 5),
        _ => {
            MessageBoxW(
                h,
                wide("Informe valores positivos para o tamanho máximo e a quantidade de horas.")
                    .as_ptr(),
                wide("FlowDM").as_ptr(),
                0x30,
            );
            return false;
        }
    };
    let limits = crate::volume_quota::QuotaConfig {
        enabled: limits_active,
        size_mb,
        period_hours,
        warn: check(h, 5412),
    };
    if let Err(error) = limits
        .validate()
        .and_then(|_| (*APP).volume_quota.configure(limits))
    {
        MessageBoxW(
            h,
            wide(&format!("Não foi possível salvar os limites: {error}")).as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    true
}
unsafe fn update_download_limit_controls(h: Hwnd) {
    let active = check(h, 5408);
    for id in [5409, 5410, 5411, 5412, 5413, 5416, 5417] {
        enable(h, id, active);
    }
}

unsafe fn selected_server_exception(h: Hwnd) -> Option<usize> {
    let row = SendMessageW(item(h, 5404), 0x100c, usize::MAX, 2);
    (row >= 0 && (row as usize) < (*APP).server_exceptions.len()).then_some(row as usize)
}

unsafe fn save_server_exceptions(h: Hwnd, values: crate::server_connections::Rules) -> bool {
    let result = crate::server_connections::save(&(*APP).persistence_dir, &values);
    if let Err(error) = result {
        MessageBoxW(
            h,
            wide(&ui_format(
                "Não foi possível salvar: {e}",
                &[error.to_string()],
            ))
            .as_ptr(),
            wide("FlowDM").as_ptr(),
            0x30,
        );
        return false;
    }
    (*APP).server_exceptions = values;
    refresh_server_exceptions((*APP).options);
    true
}

unsafe fn refresh_server_exceptions(h: Hwnd) {
    let list = item(h, 5404);
    SendMessageW(list, 0x1009, 0, 0);
    for (row, (server, count)) in (*APP).server_exceptions.iter().enumerate() {
        cell(list, row, 0, server, true);
        let displayed = crate::server_connections::normalize_count(*count)
            .map(u64::from)
            .unwrap_or(*count);
        cell(list, row, 1, &displayed.to_string(), false);
    }
    enable(h, 5406, false);
    enable(h, 5407, false);
    InvalidateRect(list, null(), 1);
}

unsafe fn open_server_exception(index: Option<usize>) {
    if !(*APP).server_exception_window.is_null() {
        present_window((*APP).server_exception_window);
        return;
    }
    let h = window("Conexões por servidor", 405, 195, (*APP).options, false);
    (*APP).server_exception_window = h;
    (*APP).server_exception_edit = index;
    label(h, "Servidor", 5420, [94, 12, 280, 24]);
    let protocol = ctrl(
        h,
        "COMBOBOX",
        "",
        5421,
        TABSTOP | 0x200003,
        [14, 40, 76, 28],
    );
    for name in SERVER_PROTOCOLS {
        SendMessageW(protocol, 0x143, 0, wide(name).as_ptr() as isize);
    }
    edit(h, "", 5422, [98, 40, 292, 28]);
    label(
        h,
        "Você pode usar o asterisco como padrão.",
        5423,
        [98, 72, 293, 25],
    );
    label(h, "Número máximo de conexões", 5424, [20, 111, 260, 24]);
    let count = ctrl(
        h,
        "COMBOBOX",
        "",
        5425,
        TABSTOP | 0x200003,
        [299, 106, 91, 28],
    );
    for value in SERVER_CONNECTION_CHOICES {
        SendMessageW(count, 0x143, 0, wide(&value.to_string()).as_ptr() as isize);
    }
    SendMessageW(protocol, 0x14e, 0, 0);
    SendMessageW(count, 0x14e, 0, 0);
    if let Some((server, number)) = index.and_then(|i| (&(*APP).server_exceptions).get(i).cloned())
    {
        for (i, prefix) in SERVER_PROTOCOLS.iter().enumerate() {
            if server
                .get(..prefix.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
            {
                let host = &server[prefix.len()..];
                SendMessageW(protocol, 0x14e, i, 0);
                set_text(item(h, 5422), host);
                break;
            }
        }
        let selection = crate::server_connections::normalize_count(number)
            .and_then(|n| SERVER_CONNECTION_CHOICES.iter().position(|v| *v == n))
            .unwrap_or(usize::MAX);
        SendMessageW(count, 0x14e, selection, 0);
    }
    button(h, "OK", 5426, [108, 153, 82, 28]);
    button(h, "Cancelar", 5427, [218, 153, 92, 28]);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}

unsafe fn selected_site_user(h: Hwnd) -> Option<usize> {
    let row = SendMessageW(item(h, 5604), 0x100c, usize::MAX, 2);
    (row >= 0 && (row as usize) < (*APP).site_users.len()).then_some(row as usize)
}

unsafe fn refresh_site_users(h: Hwnd) {
    let list = item(h, 5604);
    SendMessageW(list, 0x1009, 0, 0);
    for (row, (site, user, password)) in (*APP).site_users.iter().enumerate() {
        cell(list, row, 0, site, true);
        cell(list, row, 1, user, false);
        cell(
            list,
            row,
            2,
            if password.is_empty() { "" } else { "*****" },
            false,
        );
    }
    enable(h, 5606, false);
    enable(h, 5607, false);
    InvalidateRect(list, null(), 1);
}

unsafe fn open_site_user(index: Option<usize>) {
    if !(*APP).site_user_window.is_null() {
        present_window((*APP).site_user_window);
        return;
    }
    let h = window("Usuário", 510, 190, (*APP).options, false);
    (*APP).site_user_window = h;
    (*APP).site_user_edit = index;
    label(h, "Servidor/Caminho", 5650, [98, 10, 390, 22]);
    let protocol = ctrl(
        h,
        "COMBOBOX",
        "",
        5651,
        TABSTOP | 0x200003,
        [14, 36, 78, 28],
    );
    for name in ["https://", "http://"] {
        SendMessageW(protocol, 0x143, 0, wide(name).as_ptr() as isize);
    }
    SendMessageW(protocol, 0x14e, 0, 0);
    edit(h, "", 5652, [98, 36, 395, 27]);
    label(h, "Nota: Informe o caminho se usar nomes de usuário diferentes para pastas do mesmo servidor.", 5653, [98, 69, 395, 41]);
    label(h, "Usuário", 5654, [105, 115, 70, 24]);
    edit(h, "", 5655, [181, 112, 170, 26]);
    label(h, "Senha", 5656, [105, 150, 70, 24]);
    ctrl(
        h,
        "EDIT",
        "",
        5657,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [181, 147, 170, 26],
    );
    button(h, "OK", 5658, [400, 112, 90, 26]);
    button(h, "Cancelar", 5659, [400, 147, 90, 26]);
    if let Some((site, user, password)) = index.and_then(|i| (&(*APP).site_users).get(i).cloned()) {
        for (i, prefix) in ["https://", "http://"].iter().enumerate() {
            if let Some(path) = site.strip_prefix(prefix) {
                SendMessageW(protocol, 0x14e, i, 0);
                set_text(item(h, 5652), path);
                break;
            }
        }
        set_text(item(h, 5655), &user);
        set_text(item(h, 5657), &password);
    }
    EnableWindow((*APP).options, 0);
    theme();
    ShowWindow(h, 5);
    present_window(h);
}
