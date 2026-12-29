/// The entire file row (name and size) uses the same contrasting colors,
/// including selected rows in a disabled list while a transfer is running.
fn torrent_content_colors(dark: bool, selected: bool) -> (u32, u32) {
    if selected {
        (0x00904e12, 0x00ffffff)
    } else if dark {
        (0x00303030, 0x00f0f0f0)
    } else {
        (0x00ffffff, 0x00161616)
    }
}

unsafe fn torrent_content_item_height(h: Hwnd) -> u32 {
    let dc = GetDC(h);
    let old_font = SelectObject(dc, font(h));
    let mut rect = Rect::default();
    DrawTextW(dc, wide("Ag").as_ptr(), -1, &mut rect, 0x400 | 0x20);
    SelectObject(dc, old_font);
    ReleaseDC(h, dc);
    (rect.bottom - rect.top + sc(h, 4)).max(sc(h, 20)) as u32
}

unsafe fn draw_torrent_content_item(h: Hwnd, d: &DrawItem) {
    // The row's vertical position comes from the list box; the horizontal
    // bounds always come from its current client area, not a pre-resize rect.
    let mut client = Rect::default();
    GetClientRect(d.hwnd, &mut client);
    let row_rect = Rect { left: client.left, right: client.right, ..d.rect };
    let (background, foreground) = torrent_content_colors((*APP).dark, d.state & 1 != 0);
    fill(d.dc, row_rect, background);
    if d.item_id == u32::MAX {
        return;
    }

    let Some(job) = (*APP).torrent_focus.and_then(|id| (*APP).torrent_jobs.get(&id)) else { return };
    let Some(row) = job.content_rows.get(d.item_id as usize) else { return };
    let selected = job.draft_files.as_ref().unwrap_or(&job.selected_files);
    let all_default = job.draft_files.is_none() && selected.is_empty();
    let count = if all_default { row.indices.len() } else { row.indices.iter().filter(|i| selected.binary_search(i).is_ok()).count() };
    let marker = if count == 0 { "☐" } else if count == row.indices.len() { "☑" } else { "▣" };
    let arrow = row.folder.as_ref().map(|path| if job.collapsed_folders.contains(path) { "▸" } else { "▾" }).unwrap_or("");
    let width = row_rect.right - row_rect.left;
    let edges = torrent_content_columns(h, width);
    let mut rect = row_rect;
    rect.left += torrent_content_depth_offset(h, row, width);
    rect.right = rect.left + sc(h, 20);
    draw_text(d.dc, h, arrow, rect, foreground, 0x20 | 0x4 | 1);
    rect.left = rect.right;
    rect.right += sc(h, 22);
    draw_text(d.dc, h, marker, rect, foreground, 0x20 | 0x4 | 1);
    let icon_x = rect.right + sc(h, 3);
    let icon_y = row_rect.top + (row_rect.bottom - row_rect.top - sc(h, 15)) / 2;
    let icon_rect = |x1, y1, x2, y2| Rect { left: icon_x + sc(h, x1), top: icon_y + sc(h, y1), right: icon_x + sc(h, x2), bottom: icon_y + sc(h, y2) };
    // Small GDI pictograms use the FlowDM palette and remain visible over selection.
    if row.folder.is_some() {
        fill(d.dc, icon_rect(0, 1, 8, 5), 0x278ac1);
        fill(d.dc, icon_rect(0, 4, 16, 14), 0x278ac1);
        fill(d.dc, icon_rect(1, 5, 15, 13), 0x6bd6ff);
    } else {
        fill(d.dc, icon_rect(2, 0, 14, 15), 0x9d8271);
        fill(d.dc, icon_rect(3, 1, 13, 14), 0xf2f2f2);
        fill(d.dc, icon_rect(9, 1, 13, 5), 0xd2b9a5);
        fill(d.dc, icon_rect(5, 7, 11, 8), 0x9d8271);
        fill(d.dc, icon_rect(5, 10, 11, 11), 0x9d8271);
    }
    let total: u64 = row.indices.iter().map(|&i| job.files[i].length).sum();
    let progress = row.indices.iter().try_fold(0u64, |sum, &i| job.file_progress.get(i).map(|&n| sum.saturating_add(n.min(job.files[i].length))));
    rect.left = icon_x + sc(h, 20);
    rect.right = row_rect.left + edges[1] - sc(h, 4);
    draw_text(d.dc, h, &row.name, rect, foreground, 0x20 | 0x4 | 0x8000);
    let cell = |col: usize| Rect { left: row_rect.left + edges[col] + sc(h, 5), right: row_rect.left + edges[col + 1] - sc(h, 5), ..row_rect };
    draw_text(d.dc, h, &size(total), cell(1), foreground, 0x20 | 0x4 | 2 | 0x8000);
    let bar = Rect { top: row_rect.top + sc(h, 2), bottom: row_rect.bottom - sc(h, 2), ..cell(2) };
    let (track, filled, caption) = if (*APP).dark {
        (0x003b3b3b, 0x00904e12, 0x00ffffff)
    } else { (0x00eeeeee, 0x00fac891, 0x00161616) };
    fill(d.dc, bar, track);
    let percentage = if let Some(bytes) = progress {
        let fraction = if total == 0 { 1.0 } else { bytes as f64 / total as f64 };
        let extent = ((bar.right - bar.left).max(0) as f64 * fraction) as i32;
        if extent > 0 { fill(d.dc, Rect { right: bar.left + extent, ..bar }, filled); }
        format!("{:.2}%", fraction * 100.0)
    } else { "—".into() };
    frame(d.dc, bar, if (*APP).dark { 0x00777777 } else { 0x00999999 });
    draw_text(d.dc, h, &percentage, bar, caption, 0x20 | 0x4 | 1);
    let remaining = progress.map(|bytes| size(total.saturating_sub(bytes))).unwrap_or_else(|| "—".into());
    draw_text(d.dc, h, &remaining, cell(3), foreground, 0x20 | 0x4 | 2 | 0x8000);
    for edge in &edges[1..4] {
        let x = row_rect.left + edge;
        fill(d.dc, Rect { left: x, right: x + 1, ..row_rect }, if (*APP).dark { 0x00505050 } else { 0x00dddddd });
    }
    if d.state & 0x10 != 0 && d.state & 0x200 == 0 {
        frame(d.dc, row_rect, foreground);
    }
}

#[cfg(test)]
mod torrent_content_color_tests {
    use super::*;

    #[test]
    fn all_content_row_states_have_readable_contrast() {
        fn luminance(color: u32) -> f64 {
            let channel = |shift: u32| {
                let s = ((color >> shift) & 0xff) as f64 / 255.0;
                if s <= 0.04045 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * channel(0) + 0.7152 * channel(8) + 0.0722 * channel(16)
        }
        for dark in [false, true] {
            for selected in [false, true] {
                let (background, foreground) = torrent_content_colors(dark, selected);
                let (a, b) = (luminance(background), luminance(foreground));
                assert!((a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5);
            }
        }
    }
}


#[derive(Clone, Debug, PartialEq, Eq)]
struct ContentRow {
    name: String,
    folder: Option<String>,
    depth: usize,
    indices: Vec<usize>,
}

#[derive(Default)]
struct ContentFolder {
    folders: std::collections::BTreeMap<String, ContentFolder>,
    files: Vec<(String, usize)>,
    indices: Vec<usize>,
}

fn content_tree_rows(name: &str, files: &[crate::torrent::FileEntry], collapsed: &std::collections::HashSet<String>) -> Vec<ContentRow> {
    let mut root = ContentFolder::default();
    for (i, file) in files.iter().enumerate() {
        let parts: Vec<_> = file.name.split(['/', '\\']).collect();
        let Some((name, folders)) = parts.split_last() else { continue };
        let mut folder = &mut root;
        for part in folders {
            folder = folder.folders.entry((*part).to_owned()).or_default();
            folder.indices.push(i);
        }
        folder.files.push(((*name).to_owned(), i));
    }
    fn append(folder: &ContentFolder, prefix: &str, depth: usize, collapsed: &std::collections::HashSet<String>, rows: &mut Vec<ContentRow>) {
        for (name, child) in &folder.folders {
            let path = format!("{prefix}/{name}");
            rows.push(ContentRow { name: name.clone(), folder: Some(path.clone()), depth, indices: child.indices.clone() });
            if !collapsed.contains(&path) {
                append(child, &path, depth + 1, collapsed, rows);
            }
        }
        for (name, index) in &folder.files {
            rows.push(ContentRow { name: name.clone(), folder: None, depth, indices: vec![*index] });
        }
    }
    if files.is_empty() { return Vec::new(); }
    let mut rows = vec![ContentRow { name: name.to_owned(), folder: Some(String::new()), depth: 0, indices: (0..files.len()).collect() }];
    if !collapsed.contains("") { append(&root, "", 1, collapsed, &mut rows); }
    rows
}

#[cfg(test)]
#[test]
fn torrent_content_tree_preserves_indices_and_hidden_descendants() {
    use crate::torrent::FileEntry;
    let files = vec![
        FileEntry { name: "root/sub/b.bin".into(), length: 2 },
        FileEntry { name: "root/a.bin".into(), length: 3 },
        FileEntry { name: "other.bin".into(), length: 4 },
    ];
    let mut collapsed = std::collections::HashSet::new();
    let rows = content_tree_rows("Torrent", &files, &collapsed);
    assert_eq!(rows[0].indices, vec![0, 1, 2]);
    assert_eq!(rows[1].indices, vec![0, 1]);
    assert_eq!(rows[2].indices, vec![0]);
    assert_eq!(rows[3].name, "b.bin");
    assert_eq!(rows[4].indices, vec![1]);
    collapsed.insert("/root".into());
    let rows = content_tree_rows("Torrent", &files, &collapsed);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[1].indices, vec![0, 1]);
    assert_eq!(rows[2].indices, vec![2]);
    collapsed.insert(String::new());
    assert_eq!(content_tree_rows("Torrent", &files, &collapsed).len(), 1);
    let flat = content_tree_rows("Sintel", &files[2..], &Default::default());
    assert_eq!(flat[0].name, "Sintel");
    assert_eq!(flat[0].indices, vec![0]);
    assert_eq!(flat[1].depth, 1);
}

fn content_selection(job: &TorrentJob) -> Vec<usize> {
    job.draft_files.clone().unwrap_or_else(|| {
        if job.selected_files.is_empty() { (0..job.files.len()).collect() } else { job.selected_files.clone() }
    })
}

fn torrent_start_selection(job: &TorrentJob, status: Status, waiting: bool) -> Option<Vec<usize>> {
    if job.files.is_empty() || job.pending_start || waiting || !matches!(status, Status::Queued | Status::Paused) {
        return None;
    }
    let selection = content_selection(job);
    (!selection.is_empty() && selection.iter().all(|&index| index < job.files.len())).then_some(selection)
}

#[cfg(test)]
#[test]
fn magnet_paste_and_initial_selection_require_explicit_start() {
    let magnet = "magnet:?xt=urn:btih:0123456789012345678901234567890123456789";
    assert_eq!(pasted_magnet(&format!("  {magnet}\r\n")), Some(magnet));
    assert!(pasted_magnet("magnet:?xt=urn:btih:invalid").is_none());
    assert!(pasted_magnet("https://example.test/file.zip").is_none());
    let mut job = TorrentJob::new(magnet.to_owned(), None, PathBuf::new(), None);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.files = vec![
        crate::torrent::FileEntry { name: "first.bin".into(), length: 100 },
        crate::torrent::FileEntry { name: "second.bin".into(), length: 200 },
    ];
    assert_eq!(torrent_start_selection(&job, Status::Queued, false), Some(vec![0, 1]));
    job.draft_files = Some(vec![1]);
    assert!(!job.can_dispatch(), "draft cannot dispatch through queue or resume");
    assert_eq!(torrent_start_selection(&job, Status::Queued, false), Some(vec![1]));
    assert!(torrent_start_selection(&job, Status::Queued, true).is_none());
    assert!(torrent_start_selection(&job, Status::Running, false).is_none());
    job.draft_files = Some(vec![]);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.draft_files = Some(vec![2]);
    assert!(torrent_start_selection(&job, Status::Queued, false).is_none());
    job.selected_files = vec![1];
    assert!(job.can_dispatch(), "only the committed selection can be dispatched");
    job.pending_start = true;
    assert!(!job.can_dispatch());
}

unsafe extern "system" fn torrent_content_subclass(h: Hwnd, m: u32, w: usize, l: isize, _id: usize, _data: usize) -> isize {
    if m == 0x82 {
        RemoveWindowSubclass(h, Some(torrent_content_subclass), 7);
    }
    if m == 0x0005 { // WM_SIZE
        let result = DefSubclassProc(h, m, w, l);
        InvalidateRect(h, null(), 1);
        return result;
    }
    if m == 0x201 || (m == 0x100 && matches!(w, 0x20 | 0x25 | 0x27)) {
        let row = if m == 0x201 {
            let hit = SendMessageW(h, 0x1a9, 0, l) as u32;
            if hit >> 16 != 0 { return DefSubclassProc(h, m, w, l); }
            (hit & 0xffff) as usize
        } else {
            SendMessageW(h, 0x188, 0, 0) as usize
        };
        if let Some(id) = (*APP).torrent_focus {
            if let Some(job) = (*APP).torrent_jobs.get_mut(&id) {
                if let Some(entry) = job.content_rows.get(row).cloned() {
                    let x = (l as u16 as i16) as i32;
                    let mut client = Rect::default();
                    GetClientRect(h, &mut client);
                    let left = torrent_content_depth_offset(h, &entry, client.right);
                    let expand = if m == 0x201 { x >= left && x < left + sc(h, 20) } else { w == 0x25 || w == 0x27 };
                    let check = if m == 0x201 { x >= left + sc(h, 20) && x < left + sc(h, 42) } else { w == 0x20 };
                    if expand && entry.folder.is_some() {
                        let path = entry.folder.unwrap();
                        if m == 0x201 {
                            if !job.collapsed_folders.remove(&path) { job.collapsed_folders.insert(path); }
                        } else if w == 0x25 {
                            job.collapsed_folders.insert(path);
                        } else {
                            job.collapsed_folders.remove(&path);
                        }
                        SendMessageW(h, 0x186, row, 0);
                        SetFocus(h);
                        job.content_rows.clear();
                        torrent_render_view();
                        return 0;
                    }
                    let editable = !job.pending_start && !(*APP).waiting_for_slot.contains(&id) && torrent_index(id).is_some_and(|i| matches!((&(*APP).downloads)[i].status, Status::Queued | Status::Paused));
                    if check && editable {
                        let mut selected: std::collections::BTreeSet<_> = content_selection(job).into_iter().collect();
                        let all = entry.indices.iter().all(|i| selected.contains(i));
                        for i in entry.indices {
                            if all { selected.remove(&i); } else { selected.insert(i); }
                        }
                        job.draft_files = Some(selected.into_iter().collect());
                        SendMessageW(h, 0x186, row, 0);
                        SetFocus(h);
                        torrent_render_view();
                        return 0;
                    }
                }
            }
        }
    }
    DefSubclassProc(h, m, w, l)
}
