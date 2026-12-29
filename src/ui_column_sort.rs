const MAIN_FOOTER_HEIGHT: i32 = 24;
fn headings() -> &'static [&'static str; 12] {
    static HEADINGS: std::sync::OnceLock<Vec<[&'static str; 12]>> = std::sync::OnceLock::new();
    let all = HEADINGS.get_or_init(|| {
        (0..LANGUAGES.len())
            .map(|i| {
                [
                    tr(i as u8, "filename"),
                    tr(i as u8, "queue"),
                    tr(i as u8, "size"),
                    tr(i as u8, "progress"),
                    tr(i as u8, "remaining"),
                    tr(i as u8, "transfer_rate"),
                    tr(i as u8, "last_attempt"),
                    tr(i as u8, "description"),
                    tr(i as u8, "start_date"),
                    tr(i as u8, "path"),
                    tr(i as u8, "reference"),
                    tr(i as u8, "web_page"),
                ]
            })
            .collect()
    });
    &all[active_language() as usize]
}
const DEFAULT_COLUMN_WIDTHS: [i32; 12] =
    [240, 120, 95, 105, 110, 145, 155, 230, 135, 320, 220, 260];
const DEFAULT_COLUMN_VISIBILITY: [bool; 12] = [
    true, true, true, true, true, true, true, true, false, false, false, false,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MainHeaderSort {
    Name,
    Size,
    Progress,
    Remaining,
    TransferRate,
    LastAttempt,
}

fn main_header_sort_for_column(column: i32) -> Option<MainHeaderSort> {
    match column {
        0 => Some(MainHeaderSort::Name),
        2 => Some(MainHeaderSort::Size),
        3 => Some(MainHeaderSort::Progress),
        4 => Some(MainHeaderSort::Remaining),
        5 => Some(MainHeaderSort::TransferRate),
        6 => Some(MainHeaderSort::LastAttempt),
        _ => None,
    }
}

fn next_header_sort_state(
    current: Option<MainHeaderSort>,
    descending: bool,
    requested: MainHeaderSort,
) -> (MainHeaderSort, bool) {
    if current == Some(requested) {
        (requested, !descending)
    } else {
        (requested, false)
    }
}

fn main_header_sort_glyph(
    column: i32,
    current: Option<MainHeaderSort>,
    descending: bool,
) -> Option<&'static str> {
    (main_header_sort_for_column(column) == current && current.is_some()).then_some(if descending {
        "▼"
    } else {
        "▲"
    })
}

fn columns_visible_first(order: &[usize], visible: &[bool; 12]) -> Vec<usize> {
    order
        .iter()
        .copied()
        .filter(|id| visible.get(*id).copied().unwrap_or(false))
        .chain(
            order
                .iter()
                .copied()
                .filter(|id| !visible.get(*id).copied().unwrap_or(false)),
        )
        .collect()
}

#[repr(C)]
struct HeaderItemW {
    mask: u32,
    width: i32,
    text: *mut u16,
    bitmap: Handle,
    text_max: i32,
    format: i32,
    lparam: isize,
    image: i32,
    order: i32,
    item_type: u32,
    filter: *mut c_void,
    state: u32,
}

fn local_timestamp_key(value: &str) -> Option<(u32, u32, u32, u32, u32, u32)> {
    let (date, time) = value.split_once(' ')?;
    let mut date = date.split('/');
    let day = date.next()?.parse().ok()?;
    let month = date.next()?.parse().ok()?;
    let year = date.next()?.parse().ok()?;
    if date.next().is_some() {
        return None;
    }
    let mut time = time.split(':');
    let hour = time.next()?.parse().ok()?;
    let minute = time.next()?.parse().ok()?;
    let second = time.next()?.parse().ok()?;
    if time.next().is_some() {
        return None;
    }
    Some((year, month, day, hour, minute, second))
}

fn compare_header_downloads(
    a: &Download,
    b: &Download,
    sort: MainHeaderSort,
    descending: bool,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ordering = match sort {
        MainHeaderSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        MainHeaderSort::Size => a.total.cmp(&b.total),
        MainHeaderSort::Progress => a
            .list_fraction()
            .partial_cmp(&b.list_fraction())
            .unwrap_or(Ordering::Equal),
        MainHeaderSort::Remaining => match (a.list_remaining(), b.list_remaining()) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) if descending => b.cmp(&a),
            (Some(a), Some(b)) => a.cmp(&b),
        },
        MainHeaderSort::TransferRate => a.list_rate().cmp(&b.list_rate()),
        MainHeaderSort::LastAttempt => match (
            local_timestamp_key(&a.last_attempt_at),
            local_timestamp_key(&b.last_attempt_at),
        ) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Greater,
            (Some(_), None) => Ordering::Less,
            (Some(a), Some(b)) => {
                let order = a.cmp(&b);
                if descending {
                    order.reverse()
                } else {
                    order
                }
            }
        },
    };
    if matches!(
        sort,
        MainHeaderSort::LastAttempt | MainHeaderSort::Remaining
    ) {
        ordering
    } else if descending {
        ordering.reverse()
    } else {
        ordering
    }
}
