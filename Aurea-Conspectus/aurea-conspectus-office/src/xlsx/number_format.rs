// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use super::date::from_serial;

/// How Excel asks a number to be shown, reduced to what is needed to read it.
/// Scientific, fraction, currency-symbol and conditional formats are shown
/// as plain numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum NumberFormat {
    #[default]
    General,
    Text,
    Number {
        decimals: u8,
        thousands: bool,
    },
    Percent {
        decimals: u8,
    },
    Date,
    Time,
    DateTime,
}

/// The formats Excel defines without a format code.
pub(super) fn builtin(id: u32) -> NumberFormat {
    use NumberFormat::*;
    match id {
        1 => Number {
            decimals: 0,
            thousands: false,
        },
        2 => Number {
            decimals: 2,
            thousands: false,
        },
        3 | 37 | 38 => Number {
            decimals: 0,
            thousands: true,
        },
        4 | 39 | 40 => Number {
            decimals: 2,
            thousands: true,
        },
        9 => Percent { decimals: 0 },
        10 => Percent { decimals: 2 },
        14..=17 | 27..=36 | 50..=58 => Date,
        18..=21 | 45..=47 => Time,
        22 => DateTime,
        49 => Text,
        _ => General,
    }
}

/// Reads a format code such as `#,##0.00`, `0%` or `yyyy-mm-dd`.
pub(super) fn from_code(code: &str) -> NumberFormat {
    let section = first_section(code);
    let lower = section.to_lowercase();
    let trimmed = lower.trim();
    if trimmed.is_empty() || matches!(trimmed, "general" | "standard" | "g/standard") {
        return NumberFormat::General;
    }
    if trimmed.contains('@') {
        return NumberFormat::Text;
    }
    let has_time = trimmed.contains(['h', 's']) || trimmed.contains("am/pm");
    let has_date = trimmed.contains(['y', 'd']) || (trimmed.contains('m') && !has_time);
    match (has_date, has_time) {
        (true, true) => return NumberFormat::DateTime,
        (true, false) => return NumberFormat::Date,
        (false, true) => return NumberFormat::Time,
        _ => {}
    }
    if trimmed.contains('e') && trimmed.contains(['+', '-']) {
        return NumberFormat::General;
    }
    let decimals = decimals_of(trimmed);
    if trimmed.contains('%') {
        return NumberFormat::Percent { decimals };
    }
    if trimmed.contains(['0', '#', '?']) {
        let thousands = [",#", ",0", "#,", "0,"].iter().any(|p| trimmed.contains(p));
        return NumberFormat::Number {
            decimals,
            thousands,
        };
    }
    NumberFormat::General
}

/// The first section of a code, without quoted text, bracketed parts
/// (colours, conditions, locales) or escaped characters.
fn first_section(code: &str) -> String {
    let mut out = String::new();
    let mut chars = code.chars();
    let mut in_quotes = false;
    let mut in_brackets = false;
    while let Some(ch) = chars.next() {
        match ch {
            '"' => in_quotes = !in_quotes,
            _ if in_quotes => {}
            '[' => in_brackets = true,
            ']' => in_brackets = false,
            _ if in_brackets => {}
            '\\' | '_' | '*' => {
                chars.next();
            }
            ';' => break,
            other => out.push(other),
        }
    }
    out
}

fn decimals_of(section: &str) -> u8 {
    let Some((_, after)) = section.split_once('.') else {
        return 0;
    };
    let count = after
        .chars()
        .take_while(|ch| matches!(ch, '0' | '#' | '?'))
        .count();
    count.min(15) as u8
}

pub(super) fn format_number(value: f64, format: NumberFormat, date1904: bool) -> String {
    if !value.is_finite() {
        return general(value);
    }
    match format {
        NumberFormat::General | NumberFormat::Text => general(value),
        NumberFormat::Number {
            decimals,
            thousands,
        } => fixed(value, decimals, thousands).unwrap_or_else(|| general(value)),
        NumberFormat::Percent { decimals } => fixed(value * 100.0, decimals, false)
            .map(|text| text + "%")
            .unwrap_or_else(|| general(value)),
        NumberFormat::Date | NumberFormat::Time | NumberFormat::DateTime => {
            match from_serial(value, date1904) {
                Some(dt) => {
                    let date = format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day);
                    let time = format!("{:02}:{:02}:{:02}", dt.hour, dt.minute, dt.second);
                    match format {
                        NumberFormat::Date => date,
                        NumberFormat::Time => time,
                        _ => format!("{date} {time}"),
                    }
                }
                None => general(value),
            }
        }
    }
}

/// Excel's "General": integers as they are, otherwise up to ten significant
/// digits without trailing zeros, scientific for very large or small values.
pub(super) fn general(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if !value.is_finite() {
        return "#NUM!".into();
    }
    let magnitude = value.abs();
    if !(1e-9..1e11).contains(&magnitude) {
        let text = format!("{value:.5E}");
        let (mantissa, exponent) = text.split_once('E').unwrap_or((&text, "0"));
        let mantissa = trim_zeros(mantissa);
        let exponent: i32 = exponent.parse().unwrap_or(0);
        return format!(
            "{mantissa}E{}{:02}",
            if exponent < 0 { '-' } else { '+' },
            exponent.abs()
        );
    }
    let digits_before = magnitude.log10().floor() as i32 + 1;
    let decimals = (10 - digits_before).clamp(0, 15) as usize;
    trim_zeros(&format!("{value:.decimals$}"))
}

fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// `value` with fixed decimals, rounding halves away from zero as Excel does.
fn fixed(value: f64, decimals: u8, thousands: bool) -> Option<String> {
    let factor = 10f64.powi(i32::from(decimals));
    let scaled = value.abs() * factor;
    if scaled >= 1e30 {
        return None;
    }
    // The nudge makes 2.675 round to 2.68 like Excel, not 2.67.
    let rounded = (scaled + scaled * 1e-15).round() as u128;
    let divisor = 10u128.pow(u32::from(decimals));
    let (whole, fraction) = (rounded / divisor, rounded % divisor);
    let mut whole = whole.to_string();
    if thousands {
        whole = group_thousands(&whole);
    }
    let mut out = String::new();
    if value < 0.0 && rounded != 0 {
        out.push('-');
    }
    out.push_str(&whole);
    if decimals > 0 {
        out.push('.');
        out.push_str(&format!(
            "{fraction:0width$}",
            width = usize::from(decimals)
        ));
    }
    Some(out)
}

fn group_thousands(digits: &str) -> String {
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
