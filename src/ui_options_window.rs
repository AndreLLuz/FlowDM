unsafe fn open_options() {
    if !(*APP).options.is_null() {
        refresh_startup_checkbox((*APP).options);
        ShowWindow((*APP).options, 5);
        present_window((*APP).options);
        return;
    }
    let h = window(
        ui_text("Configuração do FlowDM"),
        525,
        640,
        (*APP).main,
        false,
    );
    (*APP).options = h;
    (*APP).options_tab = 0;
    // Parent painting must never overwrite the visible child controls.
    let style = GetWindowLongPtrW(h, -16);
    SetWindowLongPtrW(h, -16, style | 0x02000000); // WS_CLIPCHILDREN
    let names = [
        ui_text("Geral"),
        ui_text("Tipos de arquivos"),
        ui_text("Salvar"),
        ui_text("Downloads"),
        ui_text("Conexão"),
        ui_text("Proxy/Socks"),
        ui_text("Sites e Usuários"),
        ui_text("Dial Up / VPN"),
        ui_text("Sons"),
    ];
    // Match the IDM's two-row arrangement: connection tools above,
    // general download settings below.
    let upper_widths = [120, 140, 125, 80];
    let upper_gap = 3;
    let upper_total = upper_widths.iter().sum::<i32>() + upper_gap * 3;
    // Convert the real client width using the same compact scale as the controls.
    let mut client_rect = Rect::default();
    GetClientRect(h, &mut client_rect);
    let available_width =
        ((client_rect.right as i64 * 1000) / i64::from(sc(h, 1000).max(1))) as i32;
    let mut x = (available_width - upper_total).max(0) / 2;
    for i in 0..4 {
        let name = names[i + 5];
        let width = upper_widths[i];
        button(h, name, 590 + i as i32 + 5, [x, 8, width, 24]);
        x += width + upper_gap;
    }
    let lower_widths = [75, 125, 74, 95, 82];
    let lower_gap = 4;
    let lower_total = lower_widths.iter().sum::<i32>() + lower_gap * 4;
    x = (available_width - lower_total).max(0) / 2;
    for i in 0..5 {
        let width = lower_widths[i];
        button(h, names[i], 590 + i as i32, [x, 34, width, 24]);
        x += width + lower_gap;
    }
    label(
        h,
        ui_text("Navegador/Integração com o sistema"),
        5000,
        [92, 72, 340, 24],
    );
    label(
        h,
        "────────────────────────────────────────",
        5001,
        [32, 96, 456, 16],
    );
    label(
        h,
        ui_text("Integração avançada do navegador ativada"),
        5002,
        [54, 122, 282, 22],
    );
    button(h, ui_text("Reiniciar"), 5003, [354, 119, 134, 26]);
    checkbox(
        h,
        ui_text("Iniciar o FlowDM — gerenciador de downloads automaticamente"),
        5004,
        [32, 158, 456, 20],
    );
    refresh_startup_checkbox(h);
    checkbox(
        h,
        ui_text("Iniciar downloads automaticamente de URLs da área de transferência"),
        5005,
        [32, 181, 456, 20],
    );
    set_check(h, 5005, (*APP).clipboard_auto_capture);
    checkbox(h, ui_text("update_check_startup"), 5027, [32, 199, 470, 20]);
    set_check(h, 5027, update_preference(&(*APP).persistence_dir));
    label(
        h,
        ui_text("Capturar downloads nos seguintes navegadores:"),
        5006,
        [32, 224, 456, 20],
    );
    for (index, name) in [
        "Brave Browser",
        "Google Chrome",
        "Microsoft Edge",
        "Mozilla Firefox",
        "Opera",
    ]
    .iter()
    .enumerate()
    {
        let id = 5020 + index as i32;
        checkbox(h, name, id, [44, 250 + index as i32 * 23, 420, 20]);
        enable(h, id, false);
    }
    label(h, "", 5026, [44, 373, 420, 40]);
    button(h, ui_text("Adic. navegador..."), 5008, [348, 436, 140, 27]);
    label(
        h,
        ui_text("Usar teclas para impedir/forçar os downloads com o FlowDM"),
        5012,
        [32, 475, 362, 22],
    );
    button(h, ui_text("Teclas..."), 5009, [402, 472, 86, 26]);
    label(
        h,
        ui_text("Personalizar o menu de contexto do FlowDM no navegador"),
        5013,
        [32, 513, 362, 22],
    );
    button(h, ui_text("Editar..."), 5010, [402, 510, 86, 26]);
    label(
        h,
        ui_text("Personalizar painéis de Download do FlowDM nos navegadores"),
        5014,
        [32, 551, 362, 22],
    );
    for id in [5012, 5013, 5014] {
        set_small_control_font(h, id, 10);
    }
    button(h, ui_text("Editar..."), 5011, [402, 548, 86, 26]);
    for id in 5003..=5011 {
        enable(h, id, matches!(id, 5004 | 5005 | 5008 | 5009 | 5010 | 5011));
    }
    checkbox(h, ui_text("Usar tema escuro"), 533, [0, 0, 1, 1]);
    set_check(h, 533, (*APP).dark);

    label(
        h,
        ui_text("Tipos de arquivos baixados"),
        5100,
        [28, 74, 460, 28],
    );
    set_control_font_weight(h, 5100, 12, 700);
    label(
        h,
        ui_text("Iniciar download com os seguintes tipos de arquivos:"),
        5101,
        [28, 112, 460, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5102,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0004 | 0x0040,
        [28, 138, 460, 78],
    );
    button(h, ui_text("Padrão"), 5103, [398, 223, 90, 26]);
    label(
        h,
        ui_text("Não iniciar automaticamente o download dos seguintes sites:"),
        5104,
        [28, 267, 460, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5105,
        TABSTOP | 0x00800000 | 0x00200000 | 0x0004 | 0x0040,
        [28, 293, 460, 65],
    );
    label(
        h,
        ui_text("(separar nomes com espaços)"),
        5108,
        [28, 365, 350, 22],
    );
    button(h, ui_text("Padrão"), 5106, [398, 365, 90, 26]);
    label(
        h,
        ui_text("Não iniciar o download automaticamente dos seguintes endereços:"),
        5109,
        [28, 405, 460, 22],
    );
    button(h, ui_text("Editar lista..."), 5107, [28, 431, 166, 27]);
    for id in [5101, 5102, 5103, 5104, 5105, 5106, 5107, 5108, 5109] {
        set_small_control_font(h, id, 10);
    }

    label(
        h,
        ui_text("Categorias, tipos de arquivos, pastas"),
        5200,
        [300, 78, 200, 26],
    );
    label(h, ui_text("Salvar como..."), 5201, [28, 140, 460, 25]);
    label(h, ui_text("Categoria"), 5202, [42, 185, 140, 25]);
    let save_category = ctrl(
        h,
        "COMBOBOX",
        "",
        5203,
        TABSTOP | 0x200003,
        [195, 180, 195, 30],
    );
    for category in CATS {
        SendMessageW(save_category, 0x143, 0, wide(category).as_ptr() as isize);
    }
    for category in load_custom_save_categories() {
        SendMessageW(
            save_category,
            0x143,
            0,
            wide(&category.name).as_ptr() as isize,
        );
    }
    SendMessageW(save_category, 0x14e, 0, 0);
    button(h, ui_text("Novo"), 5212, [405, 135, 88, 34]);
    button(h, ui_text("Editar"), 5204, [405, 180, 88, 34]);
    enable(h, 5204, false);
    label(
        h,
        ui_text("Colocar na categoria \"Geral\" os seguintes tipos de arquivos:"),
        5213,
        [42, 222, 450, 25],
    );
    ctrl(
        h,
        "EDIT",
        "Tipos de arquivos que não estão listados em qualquer outra categoria",
        5214,
        TABSTOP | 0x00800000 | 0x0004 | 0x0080 | 0x0800,
        [42, 249, 450, 27],
    );
    label(
        h,
        ui_text("Pasta de download padrão para categoria \"Geral\""),
        5205,
        [42, 286, 450, 25],
    );
    edit(h, "Downloads\\", 5206, [42, 315, 345, 32]);
    SendMessageW(item(h, 5206), 0x00cf, 1, 0); // EM_SETREADONLY
    button(h, ui_text("Procurar"), 5207, [395, 315, 98, 32]);
    checkbox(
        h,
        ui_text("Lembrar a última pasta usada para a categoria \"Geral\""),
        534,
        [42, 358, 450, 27],
    );
    set_check(h, 534, (*APP).remember_path);
    checkbox(
        h,
        ui_text("Definir data de criação do arquivo, assim como fornecido pelo servidor"),
        5208,
        [42, 400, 450, 27],
    );
    set_check(h, 5208, (*APP).use_server_creation_date);
    enable(h, 5208, true);
    label(h, ui_text("Pasta temporária"), 5209, [28, 440, 460, 25]);
    let temp_folder = temporary_folder_path(&(*APP).persistence_dir);
    let temp_display = format!("{}\\", temp_folder.to_string_lossy());
    edit(h, &temp_display, 5210, [42, 467, 345, 32]);
    SendMessageW(item(h, 5210), 0x00cf, 1, 0); // EM_SETREADONLY
    button(h, ui_text("Procurar"), 5211, [395, 467, 98, 32]);
    label(
        h,
        ui_text(
            "A pasta temporária é necessária para salvar as partes do arquivo durante o download.",
        ),
        5215,
        [42, 506, 450, 44],
    );
    enable(h, 5211, true);
    for id in [5203, 5206, 5207, 5210, 5212] {
        enable(h, id, true);
    }
    set_small_control_font(h, 5203, 10);
    set_small_control_font(h, 5204, 10);
    set_small_control_font(h, 5205, 10);
    set_small_control_font(h, 5206, 10);
    set_small_control_font(h, 5207, 10);
    set_small_control_font(h, 5208, 10);
    set_small_control_font(h, 5210, 10);
    set_small_control_font(h, 5211, 10);
    set_small_control_font(h, 5212, 10);
    set_small_control_font(h, 5213, 10);
    set_small_control_font(h, 5214, 9);
    set_small_control_font(h, 5215, 9);
    set_small_control_font(h, 5216, 9);
    refresh_save_category_view(h);

    ctrl(
        h,
        "STATIC",
        ui_text("Configuração padrão para downloads"),
        5300,
        1,
        [25, 78, 475, 26],
    );
    let download_preferences =
        read_download_preferences(&(*APP).persistence_dir).unwrap_or_default();
    label(
        h,
        ui_text("Personalizar diálogo de progresso de download"),
        5301,
        [28, 121, 358, 24],
    );
    button(h, ui_text("Editar..."), 5302, [395, 116, 99, 28]);
    label(
        h,
        ui_text("Personalizar diálogo Iniciar download"),
        5303,
        [28, 160, 358, 24],
    );
    button(h, ui_text("Editar..."), 5304, [395, 155, 99, 28]);
    checkbox(
        h,
        ui_text("Ver mensagem de download completo"),
        532,
        [28, 198, 466, 26],
    );
    set_check(h, 532, (*APP).show_complete);
    label(
        h,
        ui_text("Nota: esta configuração não está relacionada ao processo de filas"),
        5313,
        [28, 235, 466, 36],
    );
    checkbox(
        h,
        ui_text("Mostrar painel final ao adicionar um grupo de downloads"),
        5305,
        [28, 285, 466, 26],
    );
    set_check(h, 5305, false);
    checkbox_multiline(
        h,
        ui_text("Ignorar mudanças de horário do arquivo ao continuar download"),
        5306,
        [28, 317, 466, 32],
    );
    set_check(h, 5306, download_preferences.ignore_partial_mtime);
    label(
        h,
        "Painel por grupo indisponível: inclusão em lote ainda não implementada.",
        5314,
        [28, 350, 466, 23],
    );
    label(
        h,
        ui_text("Se um link duplicado for adicionado:"),
        5307,
        [28, 367, 466, 24],
    );
    let duplicate_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        541,
        TABSTOP | 0x200003,
        [28, 395, 466, 28],
    );
    for text in [
        "Mostrar uma caixa de diálogo e perguntar o que fazer",
        "Adicionar o arquivo duplicado e numerá-lo. Ex. arquivo_2.xxx",
        "Adicionar o arquivo duplicado e sobrepor o arquivo existente",
        "Mostrar mensagem de download completo, ou então reiniciá-lo",
    ] {
        SendMessageW(duplicate_combo, 0x143, 0, wide(text).as_ptr() as isize);
    }
    SendMessageW(duplicate_combo, 0x14e, read_duplicate_policy() as usize, 0);
    label(
        h,
        ui_text("User-Agent para downloads adicionados manualmente:"),
        5316,
        [28, 447, 466, 24],
    );
    let user_agent_path = (*APP)
        .persistence_dir
        .join("manual-download-user-agent.txt");
    let user_agent = std::fs::read_to_string(&user_agent_path)
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| {
            "Mozilla/5.0 (Windows NT 6.1; Trident/7.0; rv:11.0) like Gecko".to_owned()
        });
    edit(h, &user_agent, 5317, [28, 475, 466, 28]);
    label(
        h,
        ui_text("Configurar verificação contra vírus"),
        5319,
        [28, 532, 358, 24],
    );
    button(h, ui_text("Editar..."), 5320, [395, 527, 99, 28]);
    label(
        h,
        "Ignorar data ainda valida o conteúdo por fingerprint; alterações nos bytes são recusadas.",
        5318,
        [28, 565, 466, 30],
    );
    enable(h, 5302, true);
    enable(h, 5304, true);
    enable(h, 5305, false);
    enable(h, 5306, true);
    enable(h, 5320, true);

    label(h, ui_text("Tipo de conexão"), 5400, [300, 76, 195, 28]);
    set_control_font_weight(h, 5400, 12, 700);
    label(
        h,
        ui_text("Número máximo de conexões"),
        5401,
        [28, 124, 260, 25],
    );
    label(h, ui_text("Padrão"), 5402, [312, 124, 55, 25]);
    let connection_combo = ctrl(
        h,
        "COMBOBOX",
        "",
        531,
        TABSTOP | 0x200003,
        [370, 119, 125, 28],
    );
    let connection_choices = crate::transport::HTTP_CONNECTION_CHOICES;
    for count in connection_choices {
        let text = if count == 1 {
            ui_text("1 conexão").to_string()
        } else {
            ui_format("{count} conexões", &[format!("{}", count)])
        };
        SendMessageW(connection_combo, 0x143, 0, wide(&text).as_ptr() as isize);
    }
    SendMessageW(
        connection_combo,
        0x14e,
        connection_choices
            .iter()
            .position(|&value| value == (*APP).default_connections)
            .unwrap_or(3),
        0,
    );
    label(h, ui_text("Exceções:"), 5403, [28, 171, 450, 24]);
    list_create(
        h,
        5404,
        [28, 198, 350, 172],
        &["Servidor", "Número"],
        &[250, 96],
    );
    (*APP).server_exceptions =
        crate::server_connections::load(&(*APP).persistence_dir).unwrap_or_default();
    refresh_server_exceptions(h);
    button(h, ui_text("Novo"), 5405, [395, 205, 100, 30]);
    button(h, ui_text("Apagar"), 5406, [395, 245, 100, 30]);
    button(h, ui_text("Editar"), 5407, [395, 285, 100, 30]);
    checkbox(h, ui_text("Limites de download"), 5408, [28, 405, 465, 27]);
    label(h, ui_text("Tamanho máximo"), 5409, [88, 441, 115, 25]);
    edit(h, "200", 5410, [207, 436, 58, 28]);
    label(h, "MB", 5411, [273, 441, 34, 25]);
    label(h, "a cada", 5413, [312, 441, 48, 25]);
    edit(h, "5", 5416, [364, 436, 48, 28]);
    label(h, "horas", 5417, [418, 441, 50, 25]);
    checkbox(
        h,
        ui_text("Avisar antes de parar os downloads"),
        5412,
        [48, 478, 420, 25],
    );
    load_download_limits(h);
    enable(h, 5404, true);
    enable(h, 5405, true);
    enable(h, 5406, false);
    enable(h, 5407, false);
    update_download_limit_controls(h);

    label(
        h,
        ui_text("Configuração proxy / socks"),
        5500,
        [155, 94, 205, 28],
    );
    set_control_font_weight(h, 5500, 12, 700);
    button(h, ui_text("Obter do sistema"), 5501, [365, 94, 110, 26]);
    checkbox_multiline(
        h,
        ui_text("Usar proxy/socks da solicitação de um navegador se houver erros para os downloads interceptados no navegador"),
        5502,
        [28, 130, 450, 38],
    );
    set_check(h, 5502, true);
    radio(h, "Sem proxy/socks", 5510, [28, 177, 450, 25], true);
    radio(
        h,
        "Usar configurações do sistema",
        5511,
        [28, 210, 450, 25],
        false,
    );
    radio(
        h,
        "Usar script de configuração automática",
        5512,
        [28, 243, 450, 25],
        false,
    );
    label(h, ui_text("URL"), 5520, [38, 274, 60, 23]);
    edit(h, "", 5521, [100, 270, 375, 27]);
    radio(
        h,
        "Configuração manual de proxy/socks",
        5513,
        [28, 307, 450, 25],
        false,
    );
    label(h, ui_text("Proxy"), 5522, [38, 337, 95, 22]);
    label(h, ui_text("Porta"), 5525, [140, 337, 48, 22]);
    label(h, ui_text("Usuário"), 5526, [195, 337, 83, 22]);
    label(h, ui_text("Senha"), 5527, [286, 337, 85, 22]);
    edit(h, "", 5523, [38, 359, 96, 27]);
    edit(h, "", 5528, [140, 359, 49, 27]);
    edit(h, "", 5529, [195, 359, 83, 27]);
    ctrl(
        h,
        "EDIT",
        "",
        5530,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [286, 359, 85, 27],
    );
    label(
        h,
        ui_text("Usar este proxy para os seguintes protocolos:"),
        5531,
        [38, 391, 350, 22],
    );
    checkbox(h, "http", 5532, [38, 416, 72, 24]);
    checkbox(h, "https", 5533, [118, 416, 78, 24]);
    checkbox(h, "ftp", 5534, [204, 416, 72, 24]);
    button(
        h,
        ui_text("Avançado... / Socks..."),
        5535,
        [280, 416, 195, 28],
    );
    label(
        h,
        ui_text("Não usar servidor proxy para os endereços que começam com:"),
        5536,
        [38, 448, 437, 22],
    );
    ctrl(
        h,
        "EDIT",
        "",
        5540,
        TABSTOP | 0x4 | 0x40 | 0x00200000 | 0x80,
        [38, 470, 437, 32],
    );
    label(
        h,
        ui_text("Separar nome por espaços"),
        5537,
        [42, 503, 420, 20],
    );
    checkbox(
        h,
        ui_text("Usar FTP em modo PASV"),
        5524,
        [28, 532, 300, 25],
    );
    set_check(h, 5510, true);
    for id in [5532, 5533, 5534] {
        set_check(h, id, true);
    }
    for id in [5521, 5523, 5528, 5529, 5530, 5532, 5533, 5534, 5535, 5540] {
        enable(h, id, false);
    }
    label(h, "HTTP/HTTPS: proxy manual ou do Windows. PAC próprio, SOCKS, FTP e proxy do navegador indisponíveis.", 5538, [28, 565, 466, 46]);
    for id in [5502, 5512, 5521, 5524, 5534, 5535] {
        enable(h, id, false);
    }
    set_check(h, 5502, false);
    set_check(h, 5534, false);
    load_proxy_controls(h);

    label(
        h,
        ui_text("Usuários e senhas para sites"),
        5600,
        [240, 79, 260, 28],
    );
    set_control_font_weight(h, 5600, 12, 700);
    list_create(
        h,
        5604,
        [28, 118, 466, 330],
        &["Site/Caminho", "Usuário", "Senha"],
        &[280, 96, 84],
    );
    button(h, ui_text("Novo"), 5605, [40, 460, 95, 28]);
    button(h, ui_text("Editar"), 5606, [155, 460, 95, 28]);
    button(h, ui_text("Apagar"), 5607, [270, 460, 95, 28]);
    let loaded = read_site_credentials(&(*APP).persistence_dir);
    if let Ok(values) = &loaded {
        (*APP).site_users = values.clone();
    }
    refresh_site_users(h);
    label(
        h,
        if loaded.is_ok() {
            "Credenciais protegidas pelo Windows. HTTPS ou HTTP local (IP de loopback)."
        } else {
            "Não foi possível ler o cadastro protegido. Arquivo preservado."
        },
        5608,
        [28, 500, 466, 34],
    );
    if loaded.is_err() {
        enable(h, 5604, false);
        enable(h, 5605, false);
    }

    label(
        h,
        ui_text("Configuração de acesso à internet / VPN"),
        5700,
        [130, 78, 364, 28],
    );
    set_control_font_weight(h, 5700, 12, 700);
    checkbox(
        h,
        ui_text("Usar conexão discada do Windows / VPN"),
        5701,
        [28, 123, 466, 27],
    );
    label(h, ui_text("Opções de conexão:"), 5702, [36, 153, 200, 24]);
    label(h, ui_text("Conexão:"), 5703, [100, 187, 66, 24]);
    ctrl(
        h,
        "COMBOBOX",
        "",
        5704,
        TABSTOP | 0x200003,
        [172, 182, 298, 28],
    );
    label(h, ui_text("Usuário"), 5705, [108, 229, 58, 24]);
    edit(h, "", 5706, [172, 224, 232, 28]);
    label(h, ui_text("Senha"), 5707, [108, 270, 58, 24]);
    ctrl(
        h,
        "EDIT",
        "",
        5708,
        TABSTOP | 0x00800000 | 0x80 | 0x20,
        [172, 265, 232, 28],
    );
    checkbox(h, ui_text("Salvar senha"), 5709, [172, 304, 200, 25]);
    button(h, ui_text("Aplicar"), 5712, [371, 337, 98, 28]);
    label(h, ui_text("Opções de tentativa:"), 5710, [36, 393, 210, 24]);
    label(
        h,
        "Tentativas (use \"0\" para infinitas):",
        5711,
        [56, 429, 242, 24],
    );
    edit(h, "0", 5713, [306, 423, 56, 28]);
    label(h, "vezes", 5714, [372, 429, 70, 24]);
    label(h, "Tempo entre novas tentativas:", 5715, [56, 469, 242, 24]);
    edit(h, "30", 5716, [306, 463, 56, 28]);
    label(h, "segundos", 5717, [372, 469, 92, 24]);
    update_dialup_controls(h);
    label(h, "Discagem Dial Up é legada e não está integrada. O FlowDM não inicia nem gerencia VPN do Windows. Esta aba permanece desativada.", 5718, [28, 520, 466, 48]);
    for id in 5701..=5717 {
        enable(h, id, false);
    }

    label(
        h,
        ui_text("Configuração dos sons"),
        5800,
        [275, 78, 220, 28],
    );
    set_control_font_weight(h, 5800, 12, 700);
    label(
        h,
        ui_text("Selecionar sons para eventos do FlowDM — gerenciador de downloads"),
        5801,
        [28, 122, 466, 25],
    );
    let sounds = list_create(
        h,
        5804,
        [28, 151, 466, 302],
        &["Evento", "Arquivo de som"],
        &[235, 224],
    );
    (*APP).sound_programmatic_update = true;
    SendMessageW(sounds, 0x1036, 4, 4);
    let saved = std::fs::read((*APP).persistence_dir.join("sound-events.json")).ok();
    for (row, event) in SOUND_EVENTS.iter().enumerate() {
        cell(sounds, row, 0, event, true);
        if let Some((checked, path)) = saved
            .as_deref()
            .and_then(|data| decoded_sound_event(data, row))
        {
            cell(sounds, row, 1, &path, false);
            let mut state: LvItem = zeroed();
            state.state = if checked && !path.is_empty() {
                0x2000
            } else {
                0x1000
            };
            state.state_mask = 0xf000;
            SendMessageW(sounds, 0x102b, row, &state as *const _ as isize);
        }
    }
    (*APP).sound_programmatic_update = false;
    button(h, ui_text("Procurar..."), 5820, [124, 467, 110, 28]);
    button(h, ui_text("Iniciar"), 5821, [290, 467, 110, 28]);
    let mut selected: LvItem = zeroed();
    selected.state = 2;
    selected.state_mask = 2;
    SendMessageW(sounds, 0x102b, 0, &selected as *const _ as isize);
    update_sound_buttons(h);

    button(h, ui_text("OK"), 535, [374, 600, 65, 26]);
    button(h, ui_text("Ajuda"), 536, [444, 600, 65, 26]);
    enable(h, 536, false);
    options_tab_visibility(h);
    refresh_browser_registration_status(h);
    theme();
    ShowWindow(h, 5);
    repaint_options(h);
    present_window(h);
}
unsafe fn open_scheduler() {
    open_queue_scheduler();
}
