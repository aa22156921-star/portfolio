//! 最小的日期處理。只需要當地時間的加減，不需要時區，所以不引入外部套件。

const DAY: i64 = 86_400;

/// 西元日期 → 自 1970-01-01 起的天數（Howard Hinnant 的 days_from_civil）。
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, doy - (153 * mp + 2) / 5 + 1)
}

fn numbers(s: &str, sep: char) -> Option<Vec<i64>> {
    s.split(sep)
        .map(|p| p.parse::<u16>().ok().map(i64::from))
        .collect()
}

/// `2026-12-01` → 當天 00:00 的秒數。不存在的日期（如 2 月 30 日）回傳 None。
pub fn parse_date(s: &str) -> Option<i64> {
    let [y, m, d] = numbers(s, '-')?[..] else {
        return None;
    };
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let days = days_from_civil(y, m, d);
    (civil_from_days(days) == (y, m, d)).then_some(days * DAY)
}

/// `HH:MM` 或 `HH:MM:SS` → 當天的秒數。
pub fn parse_clock(s: &str) -> Option<i64> {
    let (h, m, sec) = match numbers(s, ':')?[..] {
        [h, m] => (h, m, 0),
        [h, m, sec] => (h, m, sec),
        _ => return None,
    };
    (h < 24 && m < 60 && sec < 60).then_some(h * 3600 + m * 60 + sec)
}

pub fn parse_datetime(s: &str) -> Option<i64> {
    let (d, t) = s.split_once(' ')?;
    Some(parse_date(d)? + parse_clock(t.trim())?)
}

/// 秒數 → `2026-12-01 08:00`
pub fn format(t: i64) -> String {
    let (y, m, d) = civil_from_days(t.div_euclid(DAY));
    let s = t.rem_euclid(DAY);
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", s / 3600, s % 3600 / 60)
}
