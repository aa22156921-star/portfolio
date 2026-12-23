//! 出勤比對：把班表和打卡紀錄對起來，找出遲到、早退、缺卡、不在範圍等異常。

pub mod input;
pub mod time;

use std::collections::HashMap;
use std::fmt;

const HOUR: i64 = 3600;
/// 上班卡最早可以提前多久打。
const EARLY_IN: i64 = 2 * HOUR;
/// 下班卡最晚可以延後多久打。
const LATE_OUT: i64 = 4 * HOUR;

#[derive(Debug, Clone)]
pub struct Site {
    pub lat: f64,
    pub lon: f64,
    pub radius_m: f64,
}

/// 時間一律是「當地時間的秒數」，跨夜班的 `end` 會落在隔天。
#[derive(Debug, Clone)]
pub struct Shift {
    pub employee: String,
    pub site: String,
    pub start: i64,
    pub end: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    In,
    Out,
}

#[derive(Debug, Clone)]
pub struct Punch {
    pub employee: String,
    pub at: i64,
    pub kind: Kind,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Issue {
    Absent,
    MissingIn,
    MissingOut,
    Late { minutes: i64 },
    LeftEarly { minutes: i64 },
    OutOfRange { kind: Kind, meters: i64 },
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Issue::Absent => write!(f, "整班無打卡"),
            Issue::MissingIn => write!(f, "缺上班卡"),
            Issue::MissingOut => write!(f, "缺下班卡"),
            Issue::Late { minutes } => write!(f, "遲到 {minutes} 分"),
            Issue::LeftEarly { minutes } => write!(f, "早退 {minutes} 分"),
            Issue::OutOfRange { kind, meters } => {
                let k = if *kind == Kind::In {
                    "上班"
                } else {
                    "下班"
                };
                write!(f, "{k}卡不在範圍（距案場 {meters} 公尺）")
            }
        }
    }
}

#[derive(Debug)]
pub struct ShiftResult<'a> {
    pub shift: &'a Shift,
    pub issues: Vec<Issue>,
}

#[derive(Debug)]
pub struct Report<'a> {
    pub shifts: Vec<ShiftResult<'a>>,
    /// 對不到任何班表的打卡，通常是漏排班或打錯卡別。
    pub unmatched: Vec<&'a Punch>,
}

/// 兩點間的地表距離（公尺），haversine 公式。
pub fn distance_m(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lon2 - lon1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6_371_000.0 * a.sqrt().min(1.0).asin()
}

/// 每筆打卡只歸給一個班：在允許時段內，且離上班（或下班）時間最近的那個。
/// 這樣日班接夜班時，同一張卡不會被兩個班重複使用。
fn best_shift(punch: &Punch, shifts: &[Shift], candidates: &[usize]) -> Option<usize> {
    candidates
        .iter()
        .copied()
        .filter(|&i| {
            let s = &shifts[i];
            match punch.kind {
                Kind::In => punch.at >= s.start - EARLY_IN && punch.at < s.end,
                Kind::Out => punch.at > s.start && punch.at <= s.end + LATE_OUT,
            }
        })
        .min_by_key(|&i| match punch.kind {
            Kind::In => (punch.at - shifts[i].start).abs(),
            Kind::Out => (punch.at - shifts[i].end).abs(),
        })
}

/// `grace_min`：寬限分鐘數。遲到在寬限內不算異常，超過則從表定時間起算。
/// 班表裡的案場必須都存在於 `sites`，否則回傳錯誤。
pub fn check<'a>(
    sites: &HashMap<String, Site>,
    shifts: &'a [Shift],
    punches: &'a [Punch],
    grace_min: i64,
) -> Result<Report<'a>, String> {
    let mut by_employee: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, s) in shifts.iter().enumerate() {
        by_employee.entry(&s.employee).or_default().push(i);
    }

    let mut assigned: Vec<Vec<&Punch>> = vec![Vec::new(); shifts.len()];
    let mut unmatched = Vec::new();
    for p in punches {
        let candidates = by_employee.get(p.employee.as_str());
        match candidates.and_then(|c| best_shift(p, shifts, c)) {
            Some(i) => assigned[i].push(p),
            None => unmatched.push(p),
        }
    }

    let mut results = Vec::with_capacity(shifts.len());
    for (shift, punches) in shifts.iter().zip(&assigned) {
        let site = sites
            .get(&shift.site)
            .ok_or_else(|| format!("班表中的案場「{}」不在案場清單", shift.site))?;
        results.push(ShiftResult {
            shift,
            issues: issues_for(shift, site, punches, grace_min),
        });
    }
    Ok(Report {
        shifts: results,
        unmatched,
    })
}

fn issues_for(shift: &Shift, site: &Site, punches: &[&Punch], grace_min: i64) -> Vec<Issue> {
    if punches.is_empty() {
        return vec![Issue::Absent];
    }
    let dist = |p: &Punch| distance_m(p.lat, p.lon, site.lat, site.lon);
    let outside = |p: &Punch| dist(p) > site.radius_m;

    // 重複打卡時優先採用範圍內的；上班取最早、下班取最晚。
    let first_in = punches
        .iter()
        .filter(|p| p.kind == Kind::In)
        .min_by_key(|p| (outside(p), p.at));
    let last_out = punches
        .iter()
        .filter(|p| p.kind == Kind::Out)
        .min_by_key(|p| (outside(p), -p.at));

    let mut issues = Vec::new();
    match first_in {
        None => issues.push(Issue::MissingIn),
        Some(p) => {
            let late = p.at - shift.start;
            if late > grace_min * 60 {
                issues.push(Issue::Late {
                    minutes: ceil_minutes(late),
                });
            }
        }
    }
    match last_out {
        None => issues.push(Issue::MissingOut),
        Some(p) if p.at < shift.end => issues.push(Issue::LeftEarly {
            minutes: ceil_minutes(shift.end - p.at),
        }),
        Some(_) => {}
    }
    for p in [first_in, last_out].into_iter().flatten() {
        if outside(p) {
            issues.push(Issue::OutOfRange {
                kind: p.kind,
                meters: dist(p).round() as i64,
            });
        }
    }
    issues
}

fn ceil_minutes(secs: i64) -> i64 {
    (secs + 59) / 60
}
