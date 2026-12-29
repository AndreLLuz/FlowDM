unsafe fn list_create(h: Hwnd, id: i32, r: [i32; 4], heads: &[&str], widths: &[i32]) -> Hwnd {
    let l = ctrl(
        h,
        "SysListView32",
        "",
        id,
        0x00800000 | TABSTOP | 1 | 8 | if id == 12 { 0 } else { 4 },
        r,
    );
    SendMessageW(l, 0x1036, 0, 0x10020);
    SetWindowSubclass(l, Some(list_subclass), 1, 0);
    let header = SendMessageW(l, 0x101f, 0, 0) as Hwnd;
    if !header.is_null() {
        SetWindowSubclass(header, Some(header_subclass), 3, 0);
    }
    for (i, title) in heads.iter().enumerate() {
        let mut t = wide(title);
        let mut col: LvColumn = zeroed();
        col.mask = 6;
        col.width = sc(h, widths[i]);
        col.text = t.as_mut_ptr();
        SendMessageW(l, 0x1061, i, &col as *const _ as isize);
    }
    l
}
fn columns_list_column(order: &[usize], row: i32) -> Option<usize> {
    usize::try_from(row)
        .ok()
        .and_then(|row| order.get(row).copied())
}

fn columns_list_visibility(old_state: u32, new_state: u32, changed: u32) -> Option<bool> {
    const LVIF_STATE: u32 = 0x0008;
    const LVIS_STATEIMAGEMASK: u32 = 0xf000;
    if changed & LVIF_STATE == 0
        || old_state & LVIS_STATEIMAGEMASK == new_state & LVIS_STATEIMAGEMASK
    {
        return None;
    }
    Some(new_state & LVIS_STATEIMAGEMASK == 0x2000)
}

fn columns_show_last(order: &mut Vec<usize>, visible: &mut [bool; 12], column: usize) -> bool {
    if column >= visible.len() || visible[column] || !order.contains(&column) {
        return false;
    }
    order.retain(|id| *id != column);
    let insert_at = order
        .iter()
        .rposition(|id| visible[*id])
        .map_or(0, |position| position + 1);
    order.insert(insert_at, column);
    visible[column] = true;
    true
}

fn columns_hide(visible: &mut [bool; 12], column: usize) -> bool {
    if column >= visible.len()
        || !visible[column]
        || visible.iter().filter(|shown| **shown).count() <= 1
    {
        return false;
    }
    visible[column] = false;
    true
}

#[cfg(test)]
mod columns_dialog_tests {
    use super::*;

    #[test]
    fn list_rows_follow_saved_order_and_reject_invalid_indices() {
        let order = [3, 8, 1];
        assert_eq!(columns_list_column(&order, 0), Some(3));
        assert_eq!(columns_list_column(&order, 2), Some(1));
        assert_eq!(columns_list_column(&order, -1), None);
        assert_eq!(columns_list_column(&order, 3), None);
    }

    #[test]
    fn checkbox_state_changes_are_separate_from_row_selection() {
        assert_eq!(columns_list_visibility(0x1000, 0x2000, 0x0008), Some(true));
        assert_eq!(columns_list_visibility(0x2000, 0x1000, 0x0008), Some(false));
        assert_eq!(columns_list_visibility(0x1000, 0x1002, 0x0008), None);
        assert_eq!(columns_list_visibility(0x1000, 0x2000, 0x0002), None);
    }

    #[test]
    fn showing_a_hidden_column_appends_it_after_the_visible_columns() {
        let mut order = vec![0, 1, 2, 3, 4];
        let mut visible = [false; 12];
        visible[0] = true;
        visible[2] = true;
        visible[4] = true;

        assert!(columns_show_last(&mut order, &mut visible, 1));
        assert_eq!(order, vec![0, 2, 3, 4, 1]);
        assert_eq!(&visible[..5], &[true, true, true, false, true]);
        assert!(!columns_show_last(&mut order, &mut visible, 1));
        assert!(!columns_show_last(&mut order, &mut visible, 12));
    }

    #[test]
    fn hiding_keeps_one_column_and_allows_the_name_column_to_be_hidden() {
        let mut visible = [true; 12];
        assert!(columns_hide(&mut visible, 0));
        assert!(!visible[0]);
        for (index, shown) in visible.iter_mut().enumerate().skip(1) {
            *shown = index == 1;
        }
        assert!(!columns_hide(&mut visible, 1));
        assert!(!columns_hide(&mut visible, 12));
    }

    #[test]
    fn opening_columns_groups_visible_first_without_reordering_visible_columns() {
        let order = [4, 0, 5, 2, 3, 1];
        let mut visible = [false; 12];
        for id in [4, 2, 1] {
            visible[id] = true;
        }
        assert_eq!(
            columns_visible_first(&order, &visible),
            vec![4, 2, 1, 0, 5, 3]
        );
        assert_eq!(order, [4, 0, 5, 2, 3, 1]);
    }

    #[test]
    fn header_sort_supports_only_the_requested_fields_and_toggles_direction() {
        assert_eq!(main_header_sort_for_column(0), Some(MainHeaderSort::Name));
        assert_eq!(main_header_sort_for_column(1), None);
        assert_eq!(main_header_sort_for_column(7), None);
        assert_eq!(
            next_header_sort_state(None, false, MainHeaderSort::Name),
            (MainHeaderSort::Name, false)
        );
        assert_eq!(
            next_header_sort_state(Some(MainHeaderSort::Name), false, MainHeaderSort::Name),
            (MainHeaderSort::Name, true)
        );
        assert_eq!(
            next_header_sort_state(Some(MainHeaderSort::Name), true, MainHeaderSort::Size),
            (MainHeaderSort::Size, false)
        );
        assert_eq!(
            main_header_sort_glyph(0, Some(MainHeaderSort::Name), false),
            Some("▲")
        );
        assert_eq!(
            main_header_sort_glyph(0, Some(MainHeaderSort::Name), true),
            Some("▼")
        );
        assert_eq!(
            main_header_sort_glyph(2, Some(MainHeaderSort::Name), false),
            None
        );
        assert_eq!(
            main_header_sort_glyph(1, Some(MainHeaderSort::Name), false),
            None
        );
        assert_eq!(
            main_header_sort_glyph(7, Some(MainHeaderSort::Name), false),
            None
        );
    }

    #[test]
    fn last_attempt_sort_uses_chronological_local_timestamp_order() {
        assert!(
            local_timestamp_key("02/01/2026 00:01:00") > local_timestamp_key("31/12/2025 23:59:59")
        );
        assert_eq!(local_timestamp_key("not a date"), None);
    }

    #[test]
    fn header_sort_compares_values_and_reverses_each_supported_field() {
        let mut smaller = Download::demo();
        smaller.name = "alpha.zip".into();
        smaller.total = 100;
        smaller.parts = [0; 32];
        smaller.parts[0] = 10;
        smaller.status = Status::Running;
        smaller.real = true;
        smaller.total_known = true;
        smaller.actual_rate = 10;
        smaller.last_attempt_at = "31/12/2025 23:59:59".into();

        let mut larger = smaller.clone();
        larger.name = "Beta.zip".into();
        larger.total = 200;
        larger.parts[0] = 60;
        larger.actual_rate = 20;
        larger.last_attempt_at = "02/01/2026 00:01:00".into();

        for sort in [
            MainHeaderSort::Name,
            MainHeaderSort::Size,
            MainHeaderSort::Progress,
            MainHeaderSort::TransferRate,
            MainHeaderSort::LastAttempt,
        ] {
            assert_eq!(
                compare_header_downloads(&smaller, &larger, sort, false),
                std::cmp::Ordering::Less,
                "{sort:?} ascending"
            );
            assert_eq!(
                compare_header_downloads(&smaller, &larger, sort, true),
                std::cmp::Ordering::Greater,
                "{sort:?} descending"
            );
        }
        assert_eq!(
            compare_header_downloads(&smaller, &larger, MainHeaderSort::Remaining, false),
            std::cmp::Ordering::Greater
        );
        assert_eq!(
            compare_header_downloads(&smaller, &larger, MainHeaderSort::Remaining, true),
            std::cmp::Ordering::Less
        );
    }
}

fn columns_path(dir: &std::path::Path) -> PathBuf {
    dir.join("columns-v1.dat")
}
fn read_columns(dir: &std::path::Path) -> (Vec<usize>, [bool; 12], [i32; 12]) {
    let mut order = (0..12).collect::<Vec<_>>();
    let mut visible = DEFAULT_COLUMN_VISIBILITY;
    let mut widths = DEFAULT_COLUMN_WIDTHS;
    let Ok(raw) = std::fs::read_to_string(columns_path(dir)) else {
        return (order, visible, widths);
    };
    let mut seen = [false; 12];
    let mut loaded = Vec::new();
    for line in raw.lines().take(12) {
        let fields = line.split(',').collect::<Vec<_>>();
        if fields.len() != 3 {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        }
        let (Ok(id), Ok(show), Ok(width)) = (
            fields[0].parse::<usize>(),
            fields[1].parse::<u8>(),
            fields[2].parse::<i32>(),
        ) else {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        };
        if id >= 12 || seen[id] || show > 1 || !(24..=1200).contains(&width) {
            return (
                (0..12).collect(),
                DEFAULT_COLUMN_VISIBILITY,
                DEFAULT_COLUMN_WIDTHS,
            );
        }
        seen[id] = true;
        loaded.push(id);
        visible[id] = show == 1;
        widths[id] = width;
    }
    if loaded.len() != 12 {
        return (
            (0..12).collect(),
            DEFAULT_COLUMN_VISIBILITY,
            DEFAULT_COLUMN_WIDTHS,
        );
    }
    order = loaded;
    (order, visible, widths)
}
fn write_columns(
    dir: &std::path::Path,
    order: &[usize],
    visible: &[bool; 12],
    widths: &[i32; 12],
) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut raw = String::new();
    for id in order {
        raw.push_str(&format!("{},{},{}\n", id, visible[*id] as u8, widths[*id]));
    }
    std::fs::write(columns_path(dir), raw)
}
unsafe fn apply_columns() {
    if (*APP).list.is_null() {
        return;
    }
    for id in 0..12 {
        let mut col: LvColumn = zeroed();
        col.mask = 2; // LVCF_WIDTH; without this the list view ignores width changes.
        col.width = if (*APP).columns_visible[id] {
            sc((*APP).main, (*APP).columns_widths[id])
        } else {
            0
        };
        SendMessageW((*APP).list, 0x1060, id, &col as *const _ as isize);
    }
    let order = (*APP)
        .columns_order
        .iter()
        .map(|v| *v as i32)
        .collect::<Vec<_>>();
    let mut order = order;
    order.push(12);
    SendMessageW((*APP).list, 0x103a, order.len(), order.as_ptr() as isize);
    InvalidateRect((*APP).list, null(), 1);
}
unsafe fn columns_commit_width(h: Hwnd) {
    if h.is_null() {
        return;
    }
    let value = get_text(item(h, 917)).trim().parse::<i32>();
    if let Ok(width) = value {
        if (24..=1200).contains(&width) {
            (*APP).columns_widths[(*APP).columns_selected] = width;
        }
    }
}
unsafe fn columns_list_rebuild() {
    let list = (*APP).columns_list;
    if list.is_null() {
        return;
    }
    (*APP).columns_refreshing = true;
    SendMessageW(list, 0x1009, 0, 0); // LVM_DELETEALLITEMS
    for (row, id) in (*APP).columns_order.iter().copied().enumerate() {
        let mut text = wide(headings()[id]);
        let mut entry: LvItem = zeroed();
        entry.mask = 1 | 8; // LVIF_TEXT | LVIF_STATE
        entry.item = row as i32;
        entry.state = (if (*APP).columns_visible[id] {
            0x2000
        } else {
            0x1000
        }) | if id == (*APP).columns_selected {
            0x0002
        } else {
            0
        };
        entry.state_mask = 0xf000 | 0x0002;
        entry.text = text.as_mut_ptr();
        entry.text_max = text.len() as i32;
        SendMessageW(list, 0x104d, 0, &entry as *const _ as isize); // LVM_INSERTITEMW
    }
    (*APP).columns_refreshing = false;
    if let Some(row) = (*APP)
        .columns_order
        .iter()
        .position(|id| *id == (*APP).columns_selected)
    {
        SendMessageW(list, 0x1013, row, 0); // LVM_ENSUREVISIBLE
    }
    InvalidateRect(list, null(), 1);
}
unsafe fn columns_dialog_refresh(h: Hwnd) {
    if !(*APP).columns_list.is_null() {
        (*APP).columns_refreshing = true;
        for (row, id) in (*APP).columns_order.iter().copied().enumerate() {
            let mut text = wide(headings()[id]);
            let mut entry: LvItem = zeroed();
            entry.mask = 1 | 8; // LVIF_TEXT | LVIF_STATE
            entry.item = row as i32;
            entry.state = (if (*APP).columns_visible[id] {
                0x2000
            } else {
                0x1000
            }) | if id == (*APP).columns_selected {
                0x0002
            } else {
                0
            };
            entry.state_mask = 0xf000 | 0x0002;
            entry.text = text.as_mut_ptr();
            entry.text_max = text.len() as i32;
            SendMessageW((*APP).columns_list, 0x104c, 0, &entry as *const _ as isize);
            // LVM_SETITEMW
        }
        (*APP).columns_refreshing = false;
    }
    set_text(
        item(h, 917),
        &(*APP).columns_widths[(*APP).columns_selected].to_string(),
    );
    set_text(
        item(h, 920),
        &ui_format(
            "Coluna selecionada: {}",
            &[format!("{}", headings()[(*APP).columns_selected])],
        ),
    );
    enable(
        h,
        912,
        (*APP).columns_order.first() != Some(&(*APP).columns_selected),
    );
    enable(
        h,
        913,
        (*APP).columns_order.last() != Some(&(*APP).columns_selected),
    );
    enable(h, 914, !(*APP).columns_visible[(*APP).columns_selected]);
    enable(h, 915, (*APP).columns_visible[(*APP).columns_selected]);
}
unsafe fn open_columns_dialog() {
    // Pick up manual header drags: read current widths back before showing.
    if !(*APP).list.is_null() {
        for id in 0..12 {
            if (*APP).columns_visible[id] {
                let w = SendMessageW((*APP).list, 0x101d, id, 0) as i32;
                if w > 0 {
                    let unit = sc((*APP).main, 100).max(1);
                    (*APP).columns_widths[id] = (w * 100 / unit).clamp(24, 1200);
                }
            }
        }
    }
    if !(*APP).columns_window.is_null() {
        ShowWindow((*APP).columns_window, 5);
        SetForegroundWindow((*APP).columns_window);
        return;
    }
    (*APP).columns_order = columns_visible_first(&(*APP).columns_order, &(*APP).columns_visible);
    let h = window(ui_text("Colunas"), 740, 590, (*APP).main, false);
    (*APP).columns_window = h;
    (*APP).columns_selected = 0;
    label(h, ui_text("Selecione as colunas que você gostaria de deixar visíveis. Utilize os botões mover para cima e mover para baixo para organizar as colunas."), 921, [22, 18, 690, 92]);
    let list = ctrl(
        h,
        "SysListView32",
        "",
        942,
        0x00800000 | TABSTOP | 1 | 4 | 8 | 0x4000,
        [24, 132, 450, 210],
    );
    (*APP).columns_list = list;
    SendMessageW(list, 0x1036, 0, 0x10024); // Double buffer, checkboxes and full-row selection.
    let mut title = wide(ui_text("filename"));
    let mut column: LvColumn = zeroed();
    column.mask = 6;
    column.width = sc(h, 420);
    column.text = title.as_mut_ptr();
    SendMessageW(list, 0x1061, 0, &column as *const _ as isize);
    button(h, ui_text("Mover para cima"), 912, [500, 135, 205, 42]);
    button(h, ui_text("Mover para baixo"), 913, [500, 187, 205, 42]);
    button(h, ui_text("Mostrar"), 914, [500, 239, 205, 42]);
    button(h, ui_text("Ocultar"), 915, [500, 291, 205, 42]);
    button(h, ui_text("Restaurar"), 916, [500, 355, 205, 42]);
    label(
        h,
        ui_text("A coluna selecionada deve ter"),
        922,
        [24, 390, 250, 28],
    );
    edit(
        h,
        &(*APP).columns_widths[0].to_string(),
        917,
        [282, 386, 76, 32],
    );
    label(h, ui_text("pixels de largura"), 923, [366, 390, 150, 28]);
    label(h, "", 920, [24, 360, 460, 24]);
    button(h, "OK", 918, [390, 535, 145, 36]);
    button(h, ui_text("Cancelar"), 919, [555, 535, 145, 36]);
    columns_list_rebuild();
    columns_dialog_refresh(h);
    EnableWindow((*APP).main, 0);
    theme();
    ShowWindow(h, 5);
    SetForegroundWindow(h);
}
unsafe fn columns_dialog_command(h: Hwnd, id: i32) -> bool {
    if h != (*APP).columns_window {
        return false;
    }
    match id {
        912 | 913 => {
            columns_commit_width(h);
            let pos = (*APP)
                .columns_order
                .iter()
                .position(|v| *v == (*APP).columns_selected)
                .unwrap_or(0);
            if id == 912 && pos > 0 {
                (*APP).columns_order.swap(pos, pos - 1);
            }
            if id == 913 && pos + 1 < 12 {
                (*APP).columns_order.swap(pos, pos + 1);
            }
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        914 | 915 => {
            if id == 914 {
                columns_show_last(
                    &mut (*APP).columns_order,
                    &mut (*APP).columns_visible,
                    (*APP).columns_selected,
                );
            } else if !columns_hide(&mut (*APP).columns_visible, (*APP).columns_selected) {
                MessageBoxW(
                    h,
                    wide(ui_text("Mantenha pelo menos uma coluna visível.")).as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        916 => {
            columns_commit_width(h);
            (*APP).columns_order = (0..12).collect();
            (*APP).columns_visible = DEFAULT_COLUMN_VISIBILITY;
            (*APP).columns_widths = DEFAULT_COLUMN_WIDTHS;
            (*APP).columns_selected = 0;
            columns_list_rebuild();
            columns_dialog_refresh(h);
            apply_columns();
        }
        918 => {
            columns_commit_width(h);
            apply_columns();
            if let Err(e) = write_columns(
                &(*APP).persistence_dir,
                &(*APP).columns_order,
                &(*APP).columns_visible,
                &(*APP).columns_widths,
            ) {
                MessageBoxW(
                    h,
                    wide(&ui_format(
                        "Não foi possível salvar a personalização das colunas: {e}",
                        &[format!("{}", e)],
                    ))
                    .as_ptr(),
                    wide("FlowDM").as_ptr(),
                    0x30,
                );
            }
            close_window(h);
        }
        919 => close_window(h),
        _ => return false,
    }
    true
}
