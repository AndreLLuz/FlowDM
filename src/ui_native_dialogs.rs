#[repr(C)]
#[derive(Clone, Copy)]
struct LogFontW {
    height: i32,
    width: i32,
    escapement: i32,
    orientation: i32,
    weight: i32,
    italic: u8,
    underline: u8,
    strikeout: u8,
    charset: u8,
    out_precision: u8,
    clip_precision: u8,
    quality: u8,
    pitch_and_family: u8,
    face_name: [u16; 32],
}
#[repr(C)]
struct ChooseFontW {
    size: u32,
    owner: Hwnd,
    dc: Handle,
    log_font: *mut LogFontW,
    point_size: i32,
    flags: u32,
    color: u32,
    custom_data: isize,
    hook: Handle,
    template_name: *const u16,
    instance: Handle,
    style: *mut u16,
    font_type: u16,
    alignment: u16,
    size_min: i32,
    size_max: i32,
}
#[repr(C)]
struct OpenFileNameW {
    size: u32,
    owner: Hwnd,
    instance: Handle,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    default_extension: *const u16,
    custom_data: isize,
    hook: Handle,
    template_name: *const u16,
    reserved: *mut c_void,
    reserved_dword: u32,
    flags_ex: u32,
}
#[link(name = "comdlg32")]
extern "system" {
    #[link_name = "ChooseFontW"]
    fn choose_font_dialog_native(data: *mut ChooseFontW) -> i32;
    #[link_name = "GetOpenFileNameW"]
    fn get_open_file_name_native(data: *mut OpenFileNameW) -> i32;
}

#[repr(C)]
struct BrowseInfoW {
    owner: Hwnd,
    root: *mut c_void,
    display_name: *mut u16,
    title: *const u16,
    flags: u32,
    callback: Option<unsafe extern "system" fn(Hwnd, u32, isize, isize) -> i32>,
    param: isize,
    image: i32,
}
#[link(name = "shell32")]
extern "system" {
    fn SHBrowseForFolderW(info: *mut BrowseInfoW) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *mut c_void, path: *mut u16) -> i32;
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
