//! 讀取三份 CSV。任何一列有問題都直接報錯並指出行號，不默默略過。

use crate::{time, Kind, Punch, Shift, Site};
use std::collections::HashMap;

type Row<'a> = (usize, Vec<&'a str>);

fn rows<'a>(text: &'a str, header: &str) -> Result<Vec<Row<'a>>, String> {
    // Excel 存的 UTF-8 CSV 開頭會有 BOM
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().enumerate().map(|(i, l)| (i + 1, l.trim()));
    let first = lines.next().map_or("", |(_, l)| l);
    if first != header {
        return Err(format!("第 1 行：標題應為「{header}」，實際為「{first}」"));
    }
    let columns = header.split(',').count();
    lines
        .filter(|(_, l)| !l.is_empty())
        .map(|(n, l)| {
            if l.contains('"') {
                return Err(format!("第 {n} 行：不支援含引號的欄位"));
            }
            let f: Vec<&str> = l.split(',').map(str::trim).collect();
            if f.len() != columns {
                return Err(format!("第 {n} 行：應有 {columns} 欄，實際 {} 欄", f.len()));
            }
            Ok((n, f))
        })
        .collect()
}

fn bad(n: usize, what: &str, value: &str) -> String {
    format!("第 {n} 行：{what}「{value}」格式錯誤")
}

fn number(n: usize, what: &str, s: &str, min: f64, max: f64) -> Result<f64, String> {
    s.parse()
        .ok()
        .filter(|v| (min..=max).contains(v))
        .ok_or_else(|| bad(n, what, s))
}

pub fn sites(text: &str) -> Result<HashMap<String, Site>, String> {
    let mut out = HashMap::new();
    for (n, f) in rows(text, "site,lat,lon,radius_m")? {
        let site = Site {
            lat: number(n, "緯度", f[1], -90.0, 90.0)?,
            lon: number(n, "經度", f[2], -180.0, 180.0)?,
            radius_m: number(n, "半徑", f[3], 0.0, 1e6)?,
        };
        if out.insert(f[0].to_string(), site).is_some() {
            return Err(format!("第 {n} 行：案場「{}」重複", f[0]));
        }
    }
    Ok(out)
}

pub fn shifts(text: &str) -> Result<Vec<Shift>, String> {
    rows(text, "employee,site,date,start,end")?
        .into_iter()
        .map(|(n, f)| {
            let date = time::parse_date(f[2]).ok_or_else(|| bad(n, "日期", f[2]))?;
            let start = time::parse_clock(f[3]).ok_or_else(|| bad(n, "上班時間", f[3]))?;
            let mut end = time::parse_clock(f[4]).ok_or_else(|| bad(n, "下班時間", f[4]))?;
            if end <= start {
                end += 86_400; // 跨夜班
            }
            Ok(Shift {
                employee: f[0].to_string(),
                site: f[1].to_string(),
                start: date + start,
                end: date + end,
            })
        })
        .collect()
}

pub fn punches(text: &str) -> Result<Vec<Punch>, String> {
    rows(text, "employee,time,kind,lat,lon")?
        .into_iter()
        .map(|(n, f)| {
            Ok(Punch {
                employee: f[0].to_string(),
                at: time::parse_datetime(f[1]).ok_or_else(|| bad(n, "時間", f[1]))?,
                kind: match f[2] {
                    "in" => Kind::In,
                    "out" => Kind::Out,
                    other => return Err(bad(n, "卡別", other)),
                },
                lat: number(n, "緯度", f[3], -90.0, 90.0)?,
                lon: number(n, "經度", f[4], -180.0, 180.0)?,
            })
        })
        .collect()
}
