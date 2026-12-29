#[derive(Clone, Copy, Debug)]
pub struct LocalMinute {
    pub stamp: u64,
    pub weekday: u8,
    pub minute: u16,
}
pub fn schedule_due(queue: &Queue, now: LocalMinute) -> (bool, bool) {
    let day = queue.weekdays & (1u8 << now.weekday) != 0;
    // If the queue runs across midnight, the stop belongs to the weekday
    // on which the run started (e.g. Monday 23:00 -> Tuesday 07:30).
    let stop_weekday = if queue.scheduled_start.is_some()
        && queue.scheduled_stop.is_some()
        && queue.scheduled_start > queue.scheduled_stop
    {
        (now.weekday + 6) % 7
    } else {
        now.weekday
    };
    let stop_day = queue.weekdays & (1u8 << stop_weekday) != 0;
    (
        day && queue.scheduled_start == Some(now.minute),
        stop_day && queue.scheduled_stop == Some(now.minute),
    )
}
pub fn format_time(value: Option<u16>) -> String {
    let minute = value.unwrap_or(0);
    format!("{:02}:{:02}", minute / 60, minute % 60)
}
pub fn parse_time(value: &str) -> Option<u16> {
    let (h, m) = value.trim().split_once(':')?;
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let (h, m) = (h.parse::<u16>().ok()?, m.parse::<u16>().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
