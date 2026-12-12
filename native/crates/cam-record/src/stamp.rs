const MS_PER_SEC: u64 = 1000;
const SECS_PER_DAY: u64 = 86_400;
const MONTH_DAYS: [u64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

const fn leap(year: u64) -> bool {
    year % 4 == 0 && (year % 100 != 0 || year % 400 == 0)
}

fn digits(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

#[must_use]
pub fn parse(stem: &str) -> Option<u64> {
    let (date, time) = stem.split_once('-')?;
    if date.len() != 8 || time.len() != 6 {
        return None;
    }
    let year = digits(date.get(0..4)?)?;
    let month = digits(date.get(4..6)?)?;
    let day = digits(date.get(6..8)?)?;
    let hour = digits(time.get(0..2)?)?;
    let minute = digits(time.get(2..4)?)?;
    let second = digits(time.get(4..6)?)?;
    if !(1970..=2200).contains(&year)
        || !(1..=12).contains(&month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let month_index = usize::try_from(month.saturating_sub(1)).ok()?;
    let mut max_day = *MONTH_DAYS.get(month_index)?;
    if month == 2 && leap(year) {
        max_day = max_day.saturating_add(1);
    }
    if day < 1 || day > max_day {
        return None;
    }
    let mut days: u64 = 0;
    for y in 1970..year {
        days = days.saturating_add(if leap(y) { 366 } else { 365 });
    }
    for (index, length) in MONTH_DAYS.iter().enumerate() {
        if index >= month_index {
            break;
        }
        days = days.saturating_add(*length);
        if index == 1 && leap(year) {
            days = days.saturating_add(1);
        }
    }
    days = days.saturating_add(day.saturating_sub(1));
    let secs = days
        .saturating_mul(SECS_PER_DAY)
        .saturating_add(hour.saturating_mul(3600))
        .saturating_add(minute.saturating_mul(60))
        .saturating_add(second);
    Some(secs.saturating_mul(MS_PER_SEC))
}
