use chrono::{DateTime, Datelike, Duration, Local, NaiveDate, NaiveTime, TimeZone};

use super::stream::{LimitName, UsageLimit};

const RESETS_MARK: &str = "resets";
const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];
const MONTH_PREFIX_LEN: usize = 3;
const NOON_HOUR: u32 = 12;
const MAX_HOUR_12: u32 = 12;

// A CLI só diz "resets 3pm" ou "resets Oct 9 at 2pm", no fuso de quem a roda: lê no fuso local.
// Com data é a janela semanal; só com hora, a de 5 h.
pub(super) fn usage_limit_from_message(text: &str, now: DateTime<Local>) -> Option<UsageLimit> {
    let lower = text.to_ascii_lowercase();
    let after = &lower[lower.find(RESETS_MARK)? + RESETS_MARK.len()..];
    let mut date: Option<(u32, u32)> = None;
    let mut time: Option<NaiveTime> = None;
    let mut tokens = after
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '·' | '∙' | '.'))
        .filter(|token| !token.is_empty() && !matches!(*token, "on" | "at"))
        .peekable();
    while let Some(token) = tokens.next() {
        if let Some(month) = month_of(token) {
            let day = tokens.peek().and_then(|next| next.trim_end_matches(['s', 't', 'n', 'd', 'r', 'h']).parse::<u32>().ok())?;
            tokens.next();
            date = Some((month, day));
        } else if let Some(parsed) = parse_time(token) {
            time = Some(parsed);
            break;
        }
    }
    let time = time?;
    let (window, local) = match date {
        Some((month, day)) => (LimitName::SevenDay, resolve_date(now, month, day, time)?),
        None => (LimitName::FiveHour, resolve_time(now, time)?),
    };
    Some(UsageLimit {
        window,
        resets_at: u64::try_from(local.timestamp()).ok()?,
    })
}

fn month_of(token: &str) -> Option<u32> {
    let prefix = token.get(..MONTH_PREFIX_LEN)?;
    let index = MONTHS.iter().position(|month| *month == prefix)?;
    u32::try_from(index + 1).ok()
}

fn parse_time(token: &str) -> Option<NaiveTime> {
    let (digits, meridiem) = match token.strip_suffix("am") {
        Some(rest) => (rest, Some(false)),
        None => match token.strip_suffix("pm") {
            Some(rest) => (rest, Some(true)),
            None => (token, None),
        },
    };
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour.parse::<u32>().ok()?, minute.parse::<u32>().ok()?),
        None if meridiem.is_some() => (digits.parse::<u32>().ok()?, 0),
        None => return None,
    };
    let hour = match meridiem {
        Some(pm) if (1..=MAX_HOUR_12).contains(&hour) => hour % NOON_HOUR + if pm { NOON_HOUR } else { 0 },
        Some(_) => return None,
        None => hour,
    };
    NaiveTime::from_hms_opt(hour, minute, 0)
}

fn resolve_time(now: DateTime<Local>, time: NaiveTime) -> Option<DateTime<Local>> {
    let today = Local.from_local_datetime(&now.date_naive().and_time(time)).earliest()?;
    if today > now {
        return Some(today);
    }
    Local.from_local_datetime(&(now.date_naive() + Duration::days(1)).and_time(time)).earliest()
}

fn resolve_date(now: DateTime<Local>, month: u32, day: u32, time: NaiveTime) -> Option<DateTime<Local>> {
    let this_year = NaiveDate::from_ymd_opt(now.year(), month, day)?;
    let at = |date: NaiveDate| Local.from_local_datetime(&date.and_time(time)).earliest();
    match at(this_year)? {
        found if found > now => Some(found),
        _ => at(NaiveDate::from_ymd_opt(now.year() + 1, month, day)?),
    }
}

#[cfg(test)]
#[path = "../../tests/reset_time_tests.rs"]
mod tests;
