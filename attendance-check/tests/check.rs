use attendance_check::{check, distance_m, input, time, Issue, Kind};

const SITES: &str = "site,lat,lon,radius_m\nA,25.0,121.5,100\n";

/// 回傳每一班的異常，以及對不到班表的打卡數。`far` 代表在範圍外打卡。
fn run(shifts: &str, punches: &[(&str, &str, bool)], grace: i64) -> (Vec<Vec<Issue>>, usize) {
    let sites = input::sites(SITES).unwrap();
    let shifts = input::shifts(&format!("employee,site,date,start,end\n{shifts}")).unwrap();
    let mut csv = String::from("employee,time,kind,lat,lon\n");
    for (at, kind, far) in punches {
        let lat = if *far { 25.01 } else { 25.0 };
        csv += &format!("王,{at},{kind},{lat},121.5\n");
    }
    let punches = input::punches(&csv).unwrap();
    let r = check(&sites, &shifts, &punches, grace).unwrap();
    (
        r.shifts.into_iter().map(|s| s.issues).collect(),
        r.unmatched.len(),
    )
}

const DAY: &str = "王,A,2026-12-01,08:00,20:00\n";

#[test]
fn normal_and_absent() {
    let p = [
        ("2026-12-01 08:00", "in", false),
        ("2026-12-01 20:00", "out", false),
    ];
    assert_eq!(run(DAY, &p, 0), (vec![vec![]], 0));
    assert_eq!(run(DAY, &[], 0), (vec![vec![Issue::Absent]], 0));
}

#[test]
fn grace_boundary() {
    let at = |t| [(t, "in", false), ("2026-12-01 20:00", "out", false)];
    assert_eq!(run(DAY, &at("2026-12-01 08:05:00"), 5).0[0], vec![]);
    assert_eq!(
        run(DAY, &at("2026-12-01 08:05:01"), 5).0[0],
        vec![Issue::Late { minutes: 6 }]
    );
}

#[test]
fn overnight_shift_across_year_end() {
    let p = [
        ("2026-12-31 19:58", "in", false),
        ("2027-01-01 07:30", "out", false),
    ];
    let r = run("王,A,2026-12-31,20:00,08:00\n", &p, 0);
    assert_eq!(r, (vec![vec![Issue::LeftEarly { minutes: 30 }]], 0));
}

#[test]
fn back_to_back_shifts_do_not_share_punches() {
    let shifts = "王,A,2026-12-01,08:00,20:00\n王,A,2026-12-01,20:00,08:00\n";
    // 日班忘了打上班卡：夜班的上班卡不能被拿去補日班
    let p = [
        ("2026-12-01 19:55", "in", false),
        ("2026-12-01 20:02", "out", false),
        ("2026-12-02 08:00", "out", false),
    ];
    assert_eq!(
        run(shifts, &p, 0),
        (vec![vec![Issue::MissingIn], vec![]], 0)
    );
}

#[test]
fn in_range_punch_wins_over_earlier_far_one() {
    let out = ("2026-12-01 20:00", "out", false);
    let far = ("2026-12-01 07:50", "in", true);
    let (r, _) = run(DAY, &[far, out], 0);
    assert_eq!(
        r[0],
        vec![Issue::OutOfRange {
            kind: Kind::In,
            meters: 1112
        }]
    );
    let (r, _) = run(DAY, &[far, ("2026-12-01 08:10", "in", false), out], 0);
    assert_eq!(r[0], vec![Issue::Late { minutes: 10 }]);
}

#[test]
fn punch_without_shift_is_reported() {
    assert_eq!(run(DAY, &[("2026-12-05 08:00", "in", false)], 0).1, 1);
}

#[test]
fn unknown_site_is_an_error() {
    let shifts =
        input::shifts("employee,site,date,start,end\n王,B,2026-12-01,08:00,20:00").unwrap();
    assert!(check(&input::sites(SITES).unwrap(), &shifts, &[], 0).is_err());
}

#[test]
fn bad_rows_name_the_line() {
    let e =
        input::shifts("employee,site,date,start,end\n\n王,A,2026-02-30,08:00,20:00").unwrap_err();
    assert!(e.contains("第 3 行"), "{e}");
    assert!(input::sites("site,lat,lon,radius_m\nA,NaN,121.5,100").is_err());
    assert!(input::sites("\u{feff}site,lat,lon,radius_m\r\nA,25,121.5,100\r\n").is_ok());
}

#[test]
fn dates_and_distance() {
    assert_eq!(time::parse_datetime("1970-01-02 00:00:01"), Some(86_401));
    assert_eq!(
        time::parse_date("2028-02-29").map(time::format).unwrap(),
        "2028-02-29 00:00"
    );
    assert_eq!(time::parse_date("2027-02-29"), None);
    // 緯度一度約 111.2 公里
    assert!((distance_m(25.0, 121.5, 26.0, 121.5) - 111_195.0).abs() < 1.0);
}
