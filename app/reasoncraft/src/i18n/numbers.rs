//! Digit grouping per UI language: `1,234.5` in English, `1.234,5` in Dutch.
//! Fluent writes plain digits; the bundles route numbers through
//! [`grouped_en`] and [`grouped_nl`] (plural rules keep the raw number).

use fluent_bundle::FluentValue;

/// The `(group, decimal)` separators of `lang`, English when unknown.
fn separators(lang: &str) -> (char, char) {
    match super::language_of(lang) {
        "nl" => ('.', ','),
        _ => (',', '.'),
    }
}

/// `plain` (an optional `-`, digits, an optional `.` and fraction digits)
/// with `lang`'s group and decimal separators; the integer part is grouped
/// by three.
pub fn group_digits(plain: &str, lang: &str) -> String {
    let (group, decimal) = separators(lang);
    let (sign, rest) = match plain.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", plain),
    };
    let (int, frac) = match rest.split_once('.') {
        Some((int, frac)) => (int, Some(frac)),
        None => (rest, None),
    };
    let mut out = String::from(sign);
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(group);
        }
        out.push(c);
    }
    if let Some(frac) = frac {
        out.push(decimal);
        out.push_str(frac);
    }
    out
}

/// `n` with `lang`'s digit grouping.
pub fn format_count(n: u64, lang: &str) -> String {
    group_digits(&n.to_string(), lang)
}

/// A Fluent number in `lang`'s grouping; `None` (Fluent's own formatting)
/// for other values and for `NUMBER($x, useGrouping: "false")`.
fn grouped(value: &FluentValue, lang: &str) -> Option<String> {
    match value {
        FluentValue::Number(n) if n.options.use_grouping => {
            Some(group_digits(&n.as_string(), lang))
        }
        _ => None,
    }
}

pub(super) fn grouped_en<M>(value: &FluentValue, _: &M) -> Option<String> {
    grouped(value, "en")
}

pub(super) fn grouped_nl<M>(value: &FluentValue, _: &M) -> Option<String> {
    grouped(value, "nl")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_are_grouped_by_three_with_the_languages_separators() {
        assert_eq!(group_digits("-1234567", "en"), "-1,234,567");
        assert_eq!(group_digits("1234.5", "nl"), "1.234,5");
        assert_eq!(group_digits("0", "en"), "0");
        assert_eq!(group_digits("999", "nl"), "999");
        assert_eq!(group_digits("1000", "en"), "1,000");
        assert_eq!(format_count(12_000, "nl"), "12.000");
    }
}
