use chrono::{FixedOffset, Local};

use super::range::UsageQueryError;

// Tabela de offsets padrão dos fusos IANA mais comuns para suporte completo sem dependências externas.
const IANA_OFFSETS_MINUTES: &[(&str, i32)] = &[
    ("utc", 0),
    ("etc/utc", 0),
    ("etc/gmt", 0),
    ("gmt", 0),
    ("america/sao_paulo", -180),
    ("america/fortaleza", -180),
    ("america/recife", -180),
    ("america/bahia", -180),
    ("america/belem", -180),
    ("america/maceio", -180),
    ("america/araguaina", -180),
    ("america/santarem", -180),
    ("america/manaus", -240),
    ("america/cuiaba", -240),
    ("america/campo_grande", -240),
    ("america/porto_velho", -240),
    ("america/boa_vista", -240),
    ("america/rio_branco", -300),
    ("america/eirunepe", -300),
    ("america/noronha", -120),
    ("america/argentina/buenos_aires", -180),
    ("america/buenos_aires", -180),
    ("america/montevideo", -180),
    ("america/santiago", -240),
    ("america/asuncion", -240),
    ("america/la_paz", -240),
    ("america/caracas", -240),
    ("america/bogota", -300),
    ("america/lima", -300),
    ("america/guayaquil", -300),
    ("america/panama", -300),
    ("america/mexico_city", -360),
    ("america/new_york", -300),
    ("america/toronto", -300),
    ("america/chicago", -360),
    ("america/denver", -420),
    ("america/phoenix", -420),
    ("america/los_angeles", -480),
    ("america/vancouver", -480),
    ("america/anchorage", -540),
    ("pacific/honolulu", -600),
    ("europe/london", 0),
    ("europe/lisbon", 0),
    ("europe/dublin", 0),
    ("atlantic/reykjavik", 0),
    ("europe/madrid", 60),
    ("europe/paris", 60),
    ("europe/berlin", 60),
    ("europe/rome", 60),
    ("europe/amsterdam", 60),
    ("europe/brussels", 60),
    ("europe/zurich", 60),
    ("europe/vienna", 60),
    ("europe/warsaw", 60),
    ("europe/prague", 60),
    ("europe/stockholm", 60),
    ("europe/oslo", 60),
    ("europe/copenhagen", 60),
    ("europe/athens", 120),
    ("europe/helsinki", 120),
    ("europe/bucharest", 120),
    ("europe/kyiv", 120),
    ("europe/istanbul", 180),
    ("europe/moscow", 180),
    ("africa/casablanca", 60),
    ("africa/lagos", 60),
    ("africa/cairo", 120),
    ("africa/johannesburg", 120),
    ("africa/nairobi", 180),
    ("asia/jerusalem", 120),
    ("asia/riyadh", 180),
    ("asia/dubai", 240),
    ("asia/karachi", 300),
    ("asia/kolkata", 330),
    ("asia/calcutta", 330),
    ("asia/dhaka", 360),
    ("asia/bangkok", 420),
    ("asia/jakarta", 420),
    ("asia/ho_chi_minh", 420),
    ("asia/singapore", 480),
    ("asia/shanghai", 480),
    ("asia/hong_kong", 480),
    ("asia/taipei", 480),
    ("asia/manila", 480),
    ("asia/seoul", 540),
    ("asia/tokyo", 540),
    ("australia/perth", 480),
    ("australia/adelaide", 570),
    ("australia/brisbane", 600),
    ("australia/sydney", 600),
    ("australia/melbourne", 600),
    ("pacific/auckland", 720),
];

pub(super) fn format_offset(offset: FixedOffset) -> String {
    let total_seconds = offset.local_minus_utc();
    let sign = if total_seconds < 0 { '-' } else { '+' };
    let abs_minutes = total_seconds.abs() / 60;
    let hours = abs_minutes / 60;
    let minutes = abs_minutes % 60;
    format!("{sign}{hours:02}:{minutes:02}")
}

fn parse_offset_str(raw: &str) -> Option<FixedOffset> {
    let stripped = raw
        .trim()
        .strip_prefix("UTC")
        .or_else(|| raw.trim().strip_prefix("utc"))
        .or_else(|| raw.trim().strip_prefix("GMT"))
        .or_else(|| raw.trim().strip_prefix("gmt"))
        .unwrap_or(raw.trim())
        .trim();
    if stripped.is_empty() || stripped.eq_ignore_ascii_case("z") {
        return FixedOffset::east_opt(0);
    }
    let (sign, rest) = match stripped.as_bytes().first().copied() {
        Some(b'+') => (1, &stripped[1..]),
        Some(b'-') => (-1, &stripped[1..]),
        _ => return None,
    };
    let (hours, minutes): (i32, i32) = if let Some((h, m)) = rest.split_once(':') {
        (h.parse().ok()?, m.parse().ok()?)
    } else if rest.len() == 4 && rest.chars().all(|c| c.is_ascii_digit()) {
        (rest[..2].parse().ok()?, rest[2..].parse().ok()?)
    } else if (1..=2).contains(&rest.len()) && rest.chars().all(|c| c.is_ascii_digit()) {
        (rest.parse().ok()?, 0)
    } else {
        return None;
    };
    if hours > 14 || minutes >= 60 {
        return None;
    }
    let seconds = sign * (hours * 3600 + minutes * 60);
    FixedOffset::east_opt(seconds)
}

fn parse_etc_gmt(lower: &str) -> Option<FixedOffset> {
    // POSIX Etc/GMT+3 significa UTC-3 (sinal invertido na especificação IANA).
    let rest = lower.strip_prefix("etc/gmt")?;
    if rest.is_empty() {
        return FixedOffset::east_opt(0);
    }
    let (sign, digits) = match rest.as_bytes().first().copied() {
        Some(b'+') => (-1, &rest[1..]),
        Some(b'-') => (1, &rest[1..]),
        _ => return None,
    };
    let hours: i32 = digits.parse().ok()?;
    if hours > 14 {
        return None;
    }
    FixedOffset::east_opt(sign * hours * 3600)
}

pub(super) fn resolve_timezone(timezone: Option<&str>) -> Result<(FixedOffset, String), UsageQueryError> {
    let Some(raw) = timezone.map(str::trim).filter(|s| !s.is_empty()) else {
        let local = *Local::now().offset();
        return Ok((local, format_offset(local)));
    };
    if raw.eq_ignore_ascii_case("local") {
        let local = *Local::now().offset();
        return Ok((local, format_offset(local)));
    }
    let lower = raw.to_ascii_lowercase();
    if let Some((_, minutes)) = IANA_OFFSETS_MINUTES
        .iter()
        .find(|(name, _)| *name == lower)
    {
        let offset = FixedOffset::east_opt(minutes * 60)
            .ok_or_else(|| UsageQueryError::InvalidTimezone(raw.to_string()))?;
        return Ok((offset, raw.to_string()));
    }
    if let Some(offset) = parse_etc_gmt(&lower) {
        return Ok((offset, raw.to_string()));
    }
    if let Some(offset) = parse_offset_str(raw) {
        return Ok((offset, raw.to_string()));
    }
    Err(UsageQueryError::UnknownTimezone(raw.to_string()))
}
