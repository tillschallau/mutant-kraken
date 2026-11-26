//! Replacement texts for Kotlin numeric literals, used by `LiteralOffByOneOperator` and
//! `LiteralScaleOperator`.
//!
//! Every function works on the literal's source text and returns valid Kotlin literals of the same
//! kind: an `Int` literal stays within the `Int` range, a `Long` literal keeps its `L` suffix and a
//! floating-point literal keeps its `f`/`F` suffix. Negative results are wrapped in parentheses, so
//! that `x - 1` becomes `x - (-1)` and not the decrement `x --1`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// How `LiteralOffByOneOperator` changes a floating-point literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LiteralOffByOneMode {
    /// Changes the last written digit by one: `27.77` becomes `27.76` and `27.78`.
    #[default]
    LastDigit,
    /// Subtracts and adds one: `27.77` becomes `26.77` and `28.77`.
    Unit,
}

/// The kind of a numeric literal node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumericLiteralKind {
    /// An `integer_literal`, typed `Int` if it fits, otherwise `Long`.
    Integer,
    /// A `long_literal` with the suffix `L`.
    Long,
    /// A `real_literal`, typed `Double`, or `Float` with the suffix `f` or `F`.
    Real,
}

/// Settings of the numeric literal operators, taken from the config file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralMutationSettings {
    /// Percentages p of `LiteralScaleOperator`: every literal is multiplied by (1 - p/100) and by
    /// (1 + p/100).
    pub scale_percents: Vec<u32>,
    /// How `LiteralOffByOneOperator` changes floating-point literals.
    pub off_by_one_mode: LiteralOffByOneMode,
}

impl Default for LiteralMutationSettings {
    fn default() -> Self {
        Self {
            scale_percents: default_scale_percents(),
            off_by_one_mode: LiteralOffByOneMode::default(),
        }
    }
}

/// The default percentages of `LiteralScaleOperator`.
pub fn default_scale_percents() -> Vec<u32> {
    vec![10]
}

static LITERAL_MUTATION_SETTINGS: OnceLock<LiteralMutationSettings> = OnceLock::new();

/// Sets the settings of the numeric literal operators for this process. Only the first call takes
/// effect; it returns the rejected settings on every later call.
pub fn set_literal_mutation_settings(
    settings: LiteralMutationSettings,
) -> std::result::Result<(), LiteralMutationSettings> {
    LITERAL_MUTATION_SETTINGS.set(settings)
}

/// Returns the settings of the numeric literal operators, or the defaults if none were set.
pub fn literal_mutation_settings() -> LiteralMutationSettings {
    LITERAL_MUTATION_SETTINGS.get().cloned().unwrap_or_default()
}

/// Returns the replacement texts of `LiteralOffByOneOperator` for the literal `text`: the value
/// minus one and plus one (in the last written digit for floating-point literals in
/// [`LiteralOffByOneMode::LastDigit`]). Literals that cannot be parsed, such as hexadecimal ones,
/// yield no replacement.
pub fn off_by_one_replacements(
    text: &str,
    kind: NumericLiteralKind,
    mode: LiteralOffByOneMode,
) -> Vec<String> {
    match kind {
        NumericLiteralKind::Integer | NumericLiteralKind::Long => {
            let Some(literal) = IntegerLiteral::parse(text, kind) else {
                return Vec::new();
            };
            let candidates = [literal.value.checked_sub(1), literal.value.checked_add(1)];
            unique(
                candidates
                    .into_iter()
                    .flatten()
                    .filter_map(|value| literal.format(value)),
            )
        }
        NumericLiteralKind::Real => {
            let Some(literal) = RealLiteral::parse(text) else {
                return Vec::new();
            };
            match mode {
                LiteralOffByOneMode::LastDigit => unique(
                    [-1, 1]
                        .into_iter()
                        .filter_map(|delta| literal.with_last_digit_changed(delta)),
                ),
                LiteralOffByOneMode::Unit => unique(
                    [-1.0, 1.0]
                        .into_iter()
                        .filter_map(|delta| literal.format(literal.value + delta)),
                ),
            }
        }
    }
}

/// Returns the replacement texts of `LiteralScaleOperator` for the literal `text`: the value
/// multiplied by (1 - p/100) and by (1 + p/100) for every p in `percents`. An integer result is
/// rounded half away from zero; if rounding gives back the original value, the result is one step
/// below or above it instead. Zero literals, zero percentages and unparsable literals yield no
/// replacement.
pub fn scale_replacements(text: &str, kind: NumericLiteralKind, percents: &[u32]) -> Vec<String> {
    let factors = percents
        .iter()
        .filter(|&&p| p > 0)
        .flat_map(|&p| [1.0 - f64::from(p) / 100.0, 1.0 + f64::from(p) / 100.0]);
    match kind {
        NumericLiteralKind::Integer | NumericLiteralKind::Long => {
            let Some(literal) = IntegerLiteral::parse(text, kind) else {
                return Vec::new();
            };
            if literal.value == 0 {
                return Vec::new();
            }
            unique(factors.filter_map(|factor| {
                let scaled = (literal.value as f64 * factor).round();
                if !scaled.is_finite() || scaled.abs() >= i64::MAX as f64 {
                    return None;
                }
                let mut value = scaled as i64;
                if value == literal.value {
                    value = if factor < 1.0 {
                        literal.value.checked_sub(1)?
                    } else {
                        literal.value.checked_add(1)?
                    };
                }
                literal.format(value)
            }))
        }
        NumericLiteralKind::Real => {
            let Some(literal) = RealLiteral::parse(text) else {
                return Vec::new();
            };
            if literal.value == 0.0 {
                return Vec::new();
            }
            unique(factors.filter_map(|factor| literal.format(literal.value * factor)))
        }
    }
}

/// A decimal integer literal, possibly with the suffix `L`.
struct IntegerLiteral {
    value: i64,
    suffix: &'static str,
    /// Whether a result must stay within the `Int` range so that the literal keeps its type.
    int_typed: bool,
}

impl IntegerLiteral {
    fn parse(text: &str, kind: NumericLiteralKind) -> Option<Self> {
        let (digits, suffix) = match kind {
            NumericLiteralKind::Long => (text.strip_suffix(['L', 'l'])?, "L"),
            _ => (text, ""),
        };
        let digits = digits.replace('_', "");
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let value = digits.parse::<i64>().ok()?;
        Some(Self {
            value,
            suffix,
            int_typed: kind == NumericLiteralKind::Integer && i32::try_from(value).is_ok(),
        })
    }

    fn format(&self, value: i64) -> Option<String> {
        if value == self.value || (self.int_typed && i32::try_from(value).is_err()) {
            return None;
        }
        Some(parenthesize_negative(format!("{}{}", value, self.suffix)))
    }
}

/// A floating-point literal, split into its written parts.
struct RealLiteral<'a> {
    /// Digits before the decimal point, without underscores; may be empty (`.5`).
    integer_digits: String,
    /// Digits after the decimal point, without underscores; empty without a decimal point.
    fraction_digits: String,
    /// The exponent including `e` or `E`, or empty.
    exponent: &'a str,
    /// `f`, `F` or empty.
    suffix: &'a str,
    /// The value of the literal.
    value: f64,
}

impl<'a> RealLiteral<'a> {
    fn parse(text: &'a str) -> Option<Self> {
        let (body, suffix) = match text.strip_suffix(['f', 'F']) {
            Some(body) => (body, &text[body.len()..]),
            None => (text, ""),
        };
        let (mantissa, exponent) = match body.find(['e', 'E']) {
            Some(index) => (&body[..index], &body[index..]),
            None => (body, ""),
        };
        let mantissa = mantissa.replace('_', "");
        let (integer_digits, fraction_digits) = match mantissa.split_once('.') {
            Some((integer, fraction)) => (integer.to_string(), fraction.to_string()),
            None => (mantissa.clone(), String::new()),
        };
        let all_digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
        if integer_digits.len() + fraction_digits.len() == 0
            || !all_digits(&integer_digits)
            || !all_digits(&fraction_digits)
        {
            return None;
        }
        let value = format!("{}{}", mantissa, exponent.replace('_', ""))
            .parse::<f64>()
            .ok()?;
        Some(Self {
            integer_digits,
            fraction_digits,
            exponent,
            suffix,
            value,
        })
    }

    /// Changes the last written digit of the mantissa by `delta`, keeping the number of decimal
    /// places, the exponent and the suffix.
    fn with_last_digit_changed(&self, delta: i128) -> Option<String> {
        let digits = format!("{}{}", self.integer_digits, self.fraction_digits);
        let changed = digits.parse::<i128>().ok()?.checked_add(delta)?;
        let scale = self.fraction_digits.len();
        let mut magnitude = changed.unsigned_abs().to_string();
        if scale > 0 {
            if magnitude.len() <= scale {
                magnitude = format!("{}{}", "0".repeat(scale + 1 - magnitude.len()), magnitude);
            }
            magnitude.insert(magnitude.len() - scale, '.');
        }
        let sign = if changed < 0 { "-" } else { "" };
        Some(parenthesize_negative(format!(
            "{}{}{}{}",
            sign, magnitude, self.exponent, self.suffix
        )))
    }

    /// Formats `value` as a literal of this kind with at most 12 significant digits, or `None` if
    /// it is not finite or equals the literal's value.
    fn format(&self, value: f64) -> Option<String> {
        if !value.is_finite() {
            return None;
        }
        let rounded = format!("{:.11e}", value).parse::<f64>().ok()?;
        if rounded == self.value {
            return None;
        }
        // Debug formatting always writes a decimal point or an exponent, so the text stays a
        // floating-point literal.
        Some(parenthesize_negative(format!(
            "{:?}{}",
            rounded, self.suffix
        )))
    }
}

fn parenthesize_negative(text: String) -> String {
    if text.starts_with('-') {
        format!("({})", text)
    } else {
        text
    }
}

/// Collects `items`, keeping only the first occurrence of each.
fn unique(items: impl Iterator<Item = String>) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    for item in items {
        if !result.contains(&item) {
            result.push(item);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use LiteralOffByOneMode::{LastDigit, Unit};
    use NumericLiteralKind::{Integer, Long, Real};

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn off_by_one_changes_integers_by_one() {
        assert_eq!(
            off_by_one_replacements("5", Integer, LastDigit),
            strings(&["4", "6"])
        );
        assert_eq!(
            off_by_one_replacements("0", Integer, Unit),
            strings(&["(-1)", "1"])
        );
        assert_eq!(
            off_by_one_replacements("1_000", Integer, LastDigit),
            strings(&["999", "1001"])
        );
        assert_eq!(
            off_by_one_replacements("5L", Long, LastDigit),
            strings(&["4L", "6L"])
        );
    }

    #[test]
    fn off_by_one_keeps_int_literals_within_the_int_range() {
        assert_eq!(
            off_by_one_replacements("2147483647", Integer, LastDigit),
            strings(&["2147483646"])
        );
        assert_eq!(
            off_by_one_replacements("2147483647L", Long, LastDigit),
            strings(&["2147483646L", "2147483648L"])
        );
    }

    #[test]
    fn off_by_one_skips_hexadecimal_and_binary_literals() {
        assert!(off_by_one_replacements("0x1F", Integer, LastDigit).is_empty());
        assert!(off_by_one_replacements("0b101L", Long, LastDigit).is_empty());
    }

    #[test]
    fn off_by_one_changes_the_last_written_digit_of_reals() {
        let cases = [
            ("27.77", ["27.76", "27.78"]),
            ("15.0", ["14.9", "15.1"]),
            ("1e-9", ["0e-9", "2e-9"]),
            ("0.0", ["(-0.1)", "0.1"]),
            (".5", ["0.4", "0.6"]),
            ("2.6f", ["2.5f", "2.7f"]),
            ("1.5E10", ["1.4E10", "1.6E10"]),
            ("0.05", ["0.04", "0.06"]),
        ];
        for (text, expected) in cases {
            assert_eq!(
                off_by_one_replacements(text, Real, LastDigit),
                strings(&expected),
                "{text}"
            );
        }
    }

    #[test]
    fn off_by_one_unit_mode_adds_and_subtracts_one_from_reals() {
        assert_eq!(
            off_by_one_replacements("27.77", Real, Unit),
            strings(&["26.77", "28.77"])
        );
        assert_eq!(
            off_by_one_replacements("0.3", Real, Unit),
            strings(&["(-0.7)", "1.3"])
        );
        assert_eq!(
            off_by_one_replacements("5", Integer, Unit),
            strings(&["4", "6"])
        );
    }

    #[test]
    fn scale_multiplies_reals_and_rounds_to_twelve_significant_digits() {
        assert_eq!(
            scale_replacements("27.77", Real, &[10]),
            strings(&["24.993", "30.547"])
        );
        assert_eq!(
            scale_replacements("1e-9", Real, &[10]),
            strings(&["9e-10", "1.1e-9"])
        );
        assert_eq!(
            scale_replacements("2.6f", Real, &[10]),
            strings(&["2.34f", "2.86f"])
        );
        assert_eq!(
            scale_replacements("4.5", Real, &[10, 50]),
            strings(&["4.05", "4.95", "2.25", "6.75"])
        );
    }

    #[test]
    fn scale_rounds_integers_and_steps_when_rounding_gives_the_original() {
        assert_eq!(
            scale_replacements("100", Integer, &[10]),
            strings(&["90", "110"])
        );
        assert_eq!(
            scale_replacements("5", Integer, &[10]),
            strings(&["4", "6"])
        );
        assert_eq!(
            scale_replacements("1", Integer, &[10, 50]),
            strings(&["0", "2"])
        );
        assert_eq!(
            scale_replacements("20L", Long, &[10]),
            strings(&["18L", "22L"])
        );
    }

    #[test]
    fn scale_skips_zero_literals_and_zero_percentages() {
        assert!(scale_replacements("0", Integer, &[10]).is_empty());
        assert!(scale_replacements("0.0", Real, &[10]).is_empty());
        assert!(scale_replacements("5", Integer, &[0]).is_empty());
    }

    #[test]
    fn scale_keeps_int_literals_within_the_int_range() {
        assert_eq!(
            scale_replacements("2000000000", Integer, &[10]),
            strings(&["1800000000"])
        );
    }
}
