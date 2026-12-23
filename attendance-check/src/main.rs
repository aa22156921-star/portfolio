use attendance_check::{check, input, time, Kind};
use std::process::ExitCode;

const USAGE: &str = "\
用法：attendance-check <sites.csv> <shifts.csv> <punches.csv> [選項]

選項：
  --grace <分鐘>  遲到寬限（預設 0）
  --all           連正常的班也列出

結束代碼：0 全部正常，1 有異常，2 輸入錯誤";

fn load<T>(path: &str, parse: fn(&str) -> Result<T, String>) -> Result<T, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("{path}：無法讀取（檔案需為 UTF-8）：{e}"))?;
    parse(&text).map_err(|e| format!("{path} {e}"))
}

/// 回傳是否有異常。
fn run() -> Result<bool, String> {
    let (mut files, mut grace, mut all) = (Vec::new(), 0, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(false);
            }
            "--all" => all = true,
            "--grace" => {
                grace = args
                    .next()
                    .and_then(|v| v.parse::<u16>().ok())
                    .ok_or("--grace 需要一個分鐘數")?
            }
            _ if a.starts_with('-') => return Err(format!("不認得的選項 {a}\n\n{USAGE}")),
            _ => files.push(a),
        }
    }
    let [sites, shifts, punches] = &files[..] else {
        return Err(USAGE.into());
    };
    let sites = load(sites, input::sites)?;
    let shifts = load(shifts, input::shifts)?;
    let punches = load(punches, input::punches)?;
    let report = check(&sites, &shifts, &punches, grace.into())?;

    let mut abnormal = 0;
    for r in &report.shifts {
        let ok = r.issues.is_empty();
        abnormal += usize::from(!ok);
        if ok && !all {
            continue;
        }
        let text: Vec<String> = r.issues.iter().map(ToString::to_string).collect();
        println!(
            "{}  {}  {}  {}",
            time::format(r.shift.start),
            r.shift.employee,
            r.shift.site,
            if ok {
                "正常".into()
            } else {
                text.join("、")
            }
        );
    }
    for p in &report.unmatched {
        let kind = if p.kind == Kind::In {
            "上班"
        } else {
            "下班"
        };
        println!("{}  {}  {kind}卡對不到班表", time::format(p.at), p.employee);
    }
    println!(
        "\n共 {} 班，異常 {abnormal} 班，對不到班表的打卡 {} 筆",
        report.shifts.len(),
        report.unmatched.len()
    );
    Ok(abnormal > 0 || !report.unmatched.is_empty())
}

fn main() -> ExitCode {
    match run() {
        Ok(false) => ExitCode::SUCCESS,
        Ok(true) => ExitCode::from(1),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::from(2)
        }
    }
}
