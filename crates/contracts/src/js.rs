//! The ECMAScript string and number semantics Effect's schemas are written in.

/// `String.prototype.trim`'s set: WhiteSpace plus LineTerminator. It differs from Rust's
/// `char::is_whitespace`, which includes U+0085 and excludes U+FEFF.
pub fn is_whitespace(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'
            | '\u{000A}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

pub fn trim(value: &str) -> &str {
    value.trim_matches(is_whitespace)
}

/// `String.prototype.length`: UTF-16 code units, so an astral character counts twice.
pub fn length(value: &str) -> usize {
    value.encode_utf16().count()
}

/// `Number.MAX_SAFE_INTEGER`.
pub const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// `Number.isSafeInteger`, which is what `Schema.isInt` checks.
pub fn safe_integer(value: f64) -> Option<i64> {
    let integral = value.is_finite() && value.trunc() == value && value.abs() <= MAX_SAFE_INTEGER;
    integral.then_some(value as i64)
}

/// `Number(string)`: the StringToNumber grammar, which `Schema.NumberFromString` decodes with.
pub fn number_from_string(input: &str) -> f64 {
    let trimmed = trim(input);
    if trimmed.is_empty() {
        return 0.0;
    }
    if let Some(value) = non_decimal_integer(trimmed) {
        return value;
    }
    let unsigned = trimmed.strip_prefix(['+', '-']).unwrap_or(trimmed);
    let negative = trimmed.starts_with('-');
    if unsigned == "Infinity" {
        return if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    if !is_unsigned_decimal_literal(unsigned) {
        return f64::NAN;
    }
    trimmed.parse::<f64>().unwrap_or(f64::NAN)
}

fn non_decimal_integer(literal: &str) -> Option<f64> {
    let (prefix, digits) = literal.split_at_checked(2)?;
    let radix = match prefix {
        "0x" | "0X" => 16,
        "0o" | "0O" => 8,
        "0b" | "0B" => 2,
        _ => return None,
    };
    if digits.is_empty() {
        return Some(f64::NAN);
    }
    let mut value = 0.0_f64;
    for digit in digits.chars() {
        let Some(digit) = digit.to_digit(radix) else {
            return Some(f64::NAN);
        };
        value = value * f64::from(radix) + f64::from(digit);
    }
    Some(value)
}

fn is_unsigned_decimal_literal(literal: &str) -> bool {
    let (mantissa, exponent) = match literal.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, Some(exponent)),
        None => (literal, None),
    };
    let (integer, fraction) = match mantissa.split_once('.') {
        Some((integer, fraction)) => (integer, fraction),
        None => (mantissa, ""),
    };
    let all_digits = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
    let mantissa_ok =
        all_digits(integer) && all_digits(fraction) && !(integer.is_empty() && fraction.is_empty());
    let exponent_ok = exponent.is_none_or(|exponent| {
        let digits = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        !digits.is_empty() && all_digits(digits)
    });
    mantissa_ok && exponent_ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_from_string_follows_string_to_number() {
        let cases: [(&str, f64); 14] = [
            ("", 0.0),
            ("  12 ", 12.0),
            ("0x1F", 31.0),
            ("0b101", 5.0),
            ("0o17", 15.0),
            ("+3", 3.0),
            ("-2.5e1", -25.0),
            (".5", 0.5),
            ("5.", 5.0),
            ("-Infinity", f64::NEG_INFINITY),
            ("\u{FEFF}7\u{3000}", 7.0),
            ("1e400", f64::INFINITY),
            ("0x", f64::NAN),
            ("-0x10", f64::NAN),
        ];
        for (input, expected) in cases {
            let actual = number_from_string(input);
            assert!(
                actual == expected || (actual.is_nan() && expected.is_nan()),
                "{input:?} → {actual}, expected {expected}"
            );
        }
        for input in [
            "inf", "NaN", "infinity", "1_0", ".", "e5", "1e", "0x1g", "--1", "1 2",
        ] {
            assert!(
                number_from_string(input).is_nan(),
                "{input:?} should be NaN"
            );
        }
    }

    #[test]
    fn safe_integer_matches_number_is_safe_integer() {
        assert_eq!(safe_integer(30.0), Some(30));
        assert_eq!(safe_integer(-0.0), Some(0));
        assert_eq!(safe_integer(1.5), None);
        assert_eq!(safe_integer(MAX_SAFE_INTEGER + 1.0), None);
        assert_eq!(safe_integer(f64::INFINITY), None);
    }

    #[test]
    fn trim_and_length_follow_ecmascript() {
        assert_eq!(trim("\u{FEFF}\u{2028} a \u{3000}"), "a");
        assert_eq!(trim("\u{0085}"), "\u{0085}");
        assert_eq!(length("😀a"), 3);
    }
}
