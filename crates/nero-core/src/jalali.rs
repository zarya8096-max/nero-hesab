use chrono::{Datelike, Local, NaiveDate};
use serde::{Deserialize, Serialize};

const BREAKS: [i32; 20] = [
    -61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324,
    2394, 2456, 3178,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JalaliDate {
    pub year: i32,
    pub month: u32,
    pub day: u32,
}

impl JalaliDate {
    pub fn format_slash(&self) -> String {
        format!("{:04}/{:02}/{:02}", self.year, self.month, self.day)
    }

    pub fn year_month(&self) -> String {
        format!("{:04}/{:02}", self.year, self.month)
    }

    pub fn month_name(&self) -> &'static str {
        jalali_month_name(self.month)
    }
}

pub fn jalali_month_name(month: u32) -> &'static str {
    match month {
        1 => "فروردین",
        2 => "اردیبهشت",
        3 => "خرداد",
        4 => "تیر",
        5 => "مرداد",
        6 => "شهریور",
        7 => "مهر",
        8 => "آبان",
        9 => "آذر",
        10 => "دی",
        11 => "بهمن",
        12 => "اسفند",
        _ => "نامشخص",
    }
}

fn div(a: i32, b: i32) -> i32 {
    a / b
}

fn jal_cal(jy: i32) -> (i32, i32, i32) {
    let gy = jy + 621;
    let mut leap_j = -14;
    let mut jp = BREAKS[0];
    let mut jump = 0;

    for &jm in BREAKS.iter().skip(1) {
        jump = jm - jp;
        if jy < jm {
            break;
        }
        leap_j += div(jump, 33) * 8 + div(jump % 33, 4);
        jp = jm;
    }

    let mut n = jy - jp;
    leap_j += div(n, 33) * 8 + div((n % 33) + 3, 4);
    if (jump % 33) == 4 && (jump - n) == 4 {
        leap_j += 1;
    }

    let leap_g = div(gy, 4) - div((div(gy, 100) + 1) * 3, 4) - 150;
    let march = 20 + leap_j - leap_g;

    if jump - n < 6 {
        n = n - jump + div(jump + 4, 33) * 33;
    }
    let mut leap = (((n + 1) % 33) - 1) % 4;
    if leap == -1 {
        leap = 4;
    }

    (leap, gy, march)
}

pub fn is_jalali_leap_year(jy: i32) -> bool {
    jal_cal(jy).0 == 0
}

pub fn jalali_month_length(jy: i32, jm: u32) -> u32 {
    match jm {
        1..=6 => 31,
        7..=11 => 30,
        12 => {
            if is_jalali_leap_year(jy) {
                30
            } else {
                29
            }
        }
        _ => 30,
    }
}

fn g2d(gy: i32, gm: i32, gd: i32) -> i32 {
    let mut d = div((gy + div(gm - 8, 6) + 100100) * 1461, 4)
        + div(153 * ((gm + 9) % 12) + 2, 5)
        + gd
        - 34840408;
    d = d - div(div(gy + 100100 + div(gm - 8, 6), 100) * 3, 4) + 752;
    d
}

fn d2g(jdn: i32) -> (i32, u32, u32) {
    let mut j = 4 * jdn + 139361631;
    j = j + div(div(4 * jdn + 183187720, 146097) * 3, 4) * 4 - 3908;
    let i = div(j % 1461, 4) * 5 + 308;
    let gd = div(i % 153, 5) + 1;
    let gm = (div(i, 153) % 12) + 1;
    let gy = div(j, 1461) - 100100 + div(8 - gm, 6);
    (gy, gm as u32, gd as u32)
}

pub fn j2d(jy: i32, jm: i32, jd: i32) -> i32 {
    let (_, gy, march) = jal_cal(jy);
    g2d(gy, 3, march) + (jm - 1) * 31 - div(jm, 7) * (jm - 7) + jd - 1
}

pub fn d2j(jdn: i32) -> JalaliDate {
    let (gy, _, _) = d2g(jdn);
    let mut jy = gy - 621;
    let (leap, _, march) = jal_cal(jy);
    let jdn1f = g2d(gy, 3, march);
    let mut k = jdn - jdn1f;

    let (jm, jd) = if k >= 0 {
        if k <= 185 {
            (1 + div(k, 31), (k % 31) + 1)
        } else {
            k -= 186;
            (7 + div(k, 30), (k % 30) + 1)
        }
    } else {
        jy -= 1;
        k += 179;
        if leap == 1 {
            k += 1;
        }
        (7 + div(k, 30), (k % 30) + 1)
    };

    JalaliDate {
        year: jy,
        month: jm as u32,
        day: jd as u32,
    }
}

pub fn gregorian_to_jalali(gy: i32, gm: u32, gd: u32) -> JalaliDate {
    d2j(g2d(gy, gm as i32, gd as i32))
}

pub fn jalali_to_gregorian(jy: i32, jm: u32, jd: u32) -> (i32, u32, u32) {
    d2g(j2d(jy, jm as i32, jd as i32))
}

pub fn iso_to_jalali(iso_date: &str) -> Option<JalaliDate> {
    let date_part = iso_date.get(0..10).unwrap_or(iso_date);
    let d = NaiveDate::parse_from_str(date_part, "%Y-%m-%d").ok()?;
    Some(gregorian_to_jalali(d.year(), d.month(), d.day()))
}

pub fn iso_to_jalali_str(iso_date: &str) -> String {
    iso_to_jalali(iso_date)
        .map(|j| j.format_slash())
        .unwrap_or_else(|| iso_date.to_string())
}

pub fn jalali_str_to_iso(jalali: &str) -> Option<String> {
    let normalized = normalize_digits(jalali).replace('-', "/");
    let parts: Vec<&str> = normalized.trim().split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let jy: i32 = parts[0].parse().ok()?;
    let jm: u32 = parts[1].parse().ok()?;
    let jd: u32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&jm) || jd == 0 || jd > jalali_month_length(jy, jm) {
        return None;
    }
    let (gy, gm, gd) = jalali_to_gregorian(jy, jm, jd);
    Some(format!("{:04}-{:02}-{:02}", gy, gm, gd))
}

pub fn jdn_to_jalali(jdn: i32) -> JalaliDate {
    d2j(jdn)
}

pub fn jdn_to_iso(jdn: i32) -> String {
    let (gy, gm, gd) = d2g(jdn);
    format!("{:04}-{:02}-{:02}", gy, gm, gd)
}

pub fn jalali_str_to_jdn(jalali: &str) -> Option<i32> {
    let normalized = normalize_digits(jalali).replace('-', "/");
    let parts: Vec<&str> = normalized.trim().split('/').collect();
    if parts.len() != 3 {
        return None;
    }
    let jy: i32 = parts[0].parse().ok()?;
    let jm: u32 = parts[1].parse().ok()?;
    let jd: u32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&jm) || jd == 0 || jd > jalali_month_length(jy, jm) {
        return None;
    }
    Some(j2d(jy, jm as i32, jd as i32))
}

pub fn iso_str_to_jdn(iso_date: &str) -> Option<i32> {
    let date_part = iso_date.get(0..10).unwrap_or(iso_date);
    let d = NaiveDate::parse_from_str(date_part, "%Y-%m-%d").ok()?;
    Some(g2d(d.year(), d.month() as i32, d.day() as i32))
}

pub fn parse_any_date_to_jdn(raw: &str) -> Option<i32> {
    let norm = normalize_digits(raw).trim().to_string();
    if let Some(jdn) = iso_str_to_jdn(&norm) {
        return Some(jdn);
    }
    jalali_str_to_jdn(&norm)
}

pub fn today_iso() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn today_jalali() -> JalaliDate {
    let now = Local::now().date_naive();
    gregorian_to_jalali(now.year(), now.month(), now.day())
}

pub fn current_jalali_month() -> String {
    today_jalali().year_month()
}

pub fn jalali_month_bounds(jy: i32, jm: u32) -> (String, String) {
    let (sy, sm, sd) = jalali_to_gregorian(jy, jm, 1);
    let last_day = jalali_month_length(jy, jm);
    let (ey, em, ed) = jalali_to_gregorian(jy, jm, last_day);
    (
        format!("{:04}-{:02}-{:02}", sy, sm, sd),
        format!("{:04}-{:02}-{:02}", ey, em, ed),
    )
}

pub fn parse_jalali_month(ym: &str) -> Option<(i32, u32)> {
    let norm = normalize_digits(ym).replace('-', "/");
    let mut parts = norm.trim().split('/');
    let jy: i32 = parts.next()?.parse().ok()?;
    let jm: u32 = parts.next()?.parse().ok()?;
    if (1..=12).contains(&jm) {
        Some((jy, jm))
    } else {
        None
    }
}

pub fn prev_jalali_months(count: usize) -> Vec<(i32, u32)> {
    let today = today_jalali();
    let mut y = today.year;
    let mut m = today.month;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push((y, m));
        if m == 1 {
            y -= 1;
            m = 12;
        } else {
            m -= 1;
        }
    }
    out.reverse();
    out
}

pub fn normalize_digits(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '۰' | '٠' => '0',
            '۱' | '١' => '1',
            '۲' | '٢' => '2',
            '۳' | '٣' => '3',
            '۴' | '٤' => '4',
            '۵' | '٥' => '5',
            '۶' | '٦' => '6',
            '۷' | '٧' => '7',
            '۸' | '٨' => '8',
            '۹' | '٩' => '9',
            '٬' | '،' => ',',
            _ => c,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_known_jalali_conversions() {
        assert_eq!(
            gregorian_to_jalali(2026, 12, 17),
            JalaliDate {
                year: 1405,
                month: 9,
                day: 26
            }
        );
        assert_eq!(
            gregorian_to_jalali(2026, 3, 21),
            JalaliDate {
                year: 1405,
                month: 1,
                day: 1
            }
        );
        assert_eq!(
            gregorian_to_jalali(2025, 3, 20),
            JalaliDate {
                year: 1403,
                month: 12,
                day: 30
            }
        );
        assert_eq!(jalali_to_gregorian(1405, 9, 26), (2026, 12, 17));
        assert_eq!(jalali_to_gregorian(1403, 12, 30), (2025, 3, 20));
        assert!(is_jalali_leap_year(1403));
        assert!(!is_jalali_leap_year(1404));
        assert_eq!(jalali_str_to_iso("۱۴۰۵/۰۹/۲۶").as_deref(), Some("2026-12-17"));
    }
}
