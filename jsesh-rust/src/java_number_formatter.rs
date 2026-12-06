//! Rust port of JHotDraw's `JavaNumberFormatter`.
//!
//! The formatter keeps the Java primitive number type because parsing,
//! multiplication, range comparison, and integer casts depend on that type.

use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberKind {
    Byte,
    Short,
    Integer,
    Long,
    Float,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NumberValue {
    Byte(i8),
    Short(i16),
    Integer(i32),
    Long(i64),
    Float(f32),
    Double(f64),
}

impl NumberValue {
    pub fn kind(self) -> NumberKind {
        match self {
            Self::Byte(_) => NumberKind::Byte,
            Self::Short(_) => NumberKind::Short,
            Self::Integer(_) => NumberKind::Integer,
            Self::Long(_) => NumberKind::Long,
            Self::Float(_) => NumberKind::Float,
            Self::Double(_) => NumberKind::Double,
        }
    }

    fn compare(self, other: Self) -> Result<Ordering, NumberFormatterError> {
        if self.kind() != other.kind() {
            return Err(NumberFormatterError::IncomparableValueTypes);
        }
        Ok(match (self, other) {
            (Self::Byte(left), Self::Byte(right)) => left.cmp(&right),
            (Self::Short(left), Self::Short(right)) => left.cmp(&right),
            (Self::Integer(left), Self::Integer(right)) => left.cmp(&right),
            (Self::Long(left), Self::Long(right)) => left.cmp(&right),
            (Self::Float(left), Self::Float(right)) => compare_float(left as f64, right as f64),
            (Self::Double(left), Self::Double(right)) => compare_float(left, right),
            _ => unreachable!("number kinds were checked"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumberFormatterError {
    UnsupportedValue,
    UnsupportedValueType,
    InvalidNumber(String),
    ValueOutOfRange,
    IncomparableValueTypes,
}

impl std::fmt::Display for NumberFormatterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnsupportedValue => write!(f, "Value is not a supported number"),
            Self::UnsupportedValueType => write!(f, "No supported numeric value type is set"),
            Self::InvalidNumber(text) => write!(f, "Invalid number: {text}"),
            Self::ValueOutOfRange => write!(f, "Value not within min/max range"),
            Self::IncomparableValueTypes => {
                write!(f, "Minimum or maximum has a different numeric type")
            }
        }
    }
}

impl std::error::Error for NumberFormatterError {}

/// Number formatter compatible with `org.jhotdraw_7_6.text.JavaNumberFormatter`.
#[derive(Debug, Clone)]
pub struct JavaNumberFormatter {
    allows_null_value: bool,
    minimum: Option<NumberValue>,
    maximum: Option<NumberValue>,
    value_kind: Option<NumberKind>,
    unit: Option<String>,
    multiplier: f64,
    minimum_integer_digits: usize,
    maximum_integer_digits: usize,
    minimum_fraction_digits: usize,
    maximum_fraction_digits: usize,
    decimal_min_integer_digits: usize,
    decimal_max_integer_digits: usize,
    decimal_min_fraction_digits: usize,
    decimal_max_fraction_digits: usize,
    scientific_min_integer_digits: usize,
    scientific_max_integer_digits: usize,
    scientific_min_fraction_digits: usize,
    scientific_max_fraction_digits: usize,
    minimum_negative_exponent: i32,
    minimum_positive_exponent: i32,
    uses_scientific_notation: bool,
}

impl Default for JavaNumberFormatter {
    fn default() -> Self {
        Self::new()
    }
}

impl JavaNumberFormatter {
    pub fn new() -> Self {
        Self {
            allows_null_value: false,
            minimum: None,
            maximum: None,
            value_kind: None,
            unit: None,
            multiplier: 1.0,
            minimum_integer_digits: 0,
            maximum_integer_digits: 0,
            minimum_fraction_digits: 0,
            maximum_fraction_digits: 0,
            decimal_min_integer_digits: 1,
            decimal_max_integer_digits: 18,
            decimal_min_fraction_digits: 0,
            decimal_max_fraction_digits: 17,
            scientific_min_integer_digits: 1,
            scientific_max_integer_digits: 1,
            scientific_min_fraction_digits: 1,
            scientific_max_fraction_digits: 17,
            minimum_negative_exponent: -3,
            minimum_positive_exponent: 8,
            uses_scientific_notation: true,
        }
    }

    pub fn with_range(minimum: f64, maximum: f64, multiplier: f64) -> Self {
        Self::with_options(minimum, maximum, multiplier, false, None)
    }

    pub fn with_options(
        minimum: f64,
        maximum: f64,
        multiplier: f64,
        allows_null_value: bool,
        unit: Option<String>,
    ) -> Self {
        let mut formatter = Self::new();
        formatter.set_minimum(Some(NumberValue::Double(minimum)));
        formatter.set_maximum(Some(NumberValue::Double(maximum)));
        formatter.set_multiplier(multiplier);
        formatter.set_allows_null_value(allows_null_value);
        formatter.set_unit(unit);
        formatter
    }

    pub fn set_minimum(&mut self, minimum: Option<NumberValue>) {
        if self.value_kind.is_none() {
            self.value_kind = minimum.map(NumberValue::kind);
        }
        self.minimum = minimum;
    }

    pub fn set_value_kind(&mut self, value_kind: Option<NumberKind>) {
        self.value_kind = value_kind;
    }

    pub fn value_kind(&self) -> Option<NumberKind> {
        self.value_kind
    }

    pub fn minimum(&self) -> Option<NumberValue> {
        self.minimum
    }

    pub fn set_maximum(&mut self, maximum: Option<NumberValue>) {
        if self.value_kind.is_none() {
            self.value_kind = maximum.map(NumberValue::kind);
        }
        self.maximum = maximum;
    }

    pub fn maximum(&self) -> Option<NumberValue> {
        self.maximum
    }

    pub fn set_multiplier(&mut self, multiplier: f64) {
        self.multiplier = multiplier;
    }

    pub fn multiplier(&self) -> f64 {
        self.multiplier
    }

    pub fn set_allows_null_value(&mut self, allows_null_value: bool) {
        self.allows_null_value = allows_null_value;
    }

    pub fn allows_null_value(&self) -> bool {
        self.allows_null_value
    }

    pub fn set_unit(&mut self, unit: Option<String>) {
        self.unit = unit;
    }

    pub fn unit(&self) -> Option<&str> {
        self.unit.as_deref()
    }

    pub fn set_minimum_fraction_digits(&mut self, digits: i32) {
        self.minimum_fraction_digits = digits.max(0) as usize;
        self.decimal_min_fraction_digits = self.minimum_fraction_digits;
        self.decimal_max_fraction_digits = self
            .decimal_max_fraction_digits
            .max(self.decimal_min_fraction_digits);
    }

    pub fn minimum_fraction_digits(&self) -> usize {
        self.minimum_fraction_digits
    }

    pub fn set_maximum_fraction_digits(&mut self, digits: i32) {
        self.maximum_fraction_digits = digits.max(0) as usize;
        let maximum = self.maximum_fraction_digits;
        self.decimal_max_fraction_digits = maximum;
        self.decimal_min_fraction_digits = self.decimal_min_fraction_digits.min(maximum);
        self.scientific_max_fraction_digits = maximum;
        self.scientific_min_fraction_digits = self.scientific_min_fraction_digits.min(maximum);
    }

    pub fn maximum_fraction_digits(&self) -> usize {
        self.maximum_fraction_digits
    }

    pub fn set_minimum_integer_digits(&mut self, digits: i32) {
        self.minimum_integer_digits = digits.max(0) as usize;
        let minimum = self.minimum_integer_digits;
        self.decimal_min_integer_digits = minimum;
        self.decimal_max_integer_digits = self.decimal_max_integer_digits.max(minimum);
        self.scientific_min_integer_digits = minimum;
        self.scientific_max_integer_digits = self.scientific_max_integer_digits.max(minimum);
    }

    pub fn minimum_integer_digits(&self) -> usize {
        self.minimum_integer_digits
    }

    pub fn set_maximum_integer_digits(&mut self, digits: i32) {
        self.maximum_integer_digits = digits.max(0) as usize;
        let maximum = self.maximum_integer_digits;
        self.decimal_max_integer_digits = maximum;
        self.decimal_min_integer_digits = self.decimal_min_integer_digits.min(maximum);
        self.scientific_max_integer_digits = maximum;
        self.scientific_min_integer_digits = self.scientific_min_integer_digits.min(maximum);
    }

    pub fn maximum_integer_digits(&self) -> usize {
        self.maximum_integer_digits
    }

    pub fn set_minimum_negative_exponent(&mut self, exponent: i32) {
        self.minimum_negative_exponent = exponent;
    }

    pub fn minimum_negative_exponent(&self) -> i32 {
        self.minimum_negative_exponent
    }

    pub fn set_minimum_positive_exponent(&mut self, exponent: i32) {
        self.minimum_positive_exponent = exponent;
    }

    pub fn minimum_positive_exponent(&self) -> i32 {
        self.minimum_positive_exponent
    }

    pub fn set_uses_scientific_notation(&mut self, uses_scientific_notation: bool) {
        self.uses_scientific_notation = uses_scientific_notation;
    }

    pub fn uses_scientific_notation(&self) -> bool {
        self.uses_scientific_notation
    }

    pub fn value_to_string(
        &self,
        value: Option<NumberValue>,
    ) -> Result<String, NumberFormatterError> {
        let Some(value) = value else {
            return if self.allows_null_value {
                Ok(String::new())
            } else {
                Err(NumberFormatterError::UnsupportedValue)
            };
        };

        let mut result = match value {
            NumberValue::Double(value) => self.format_floating(value * self.multiplier)?,
            NumberValue::Float(value) => {
                self.format_floating((value as f64 * self.multiplier) as f32 as f64)?
            }
            NumberValue::Long(value) => ((value as f64 * self.multiplier) as i64).to_string(),
            NumberValue::Integer(value) => ((value as f64 * self.multiplier) as i32).to_string(),
            NumberValue::Byte(value) => ((value as f64 * self.multiplier) as i32 as i8).to_string(),
            NumberValue::Short(value) => {
                ((value as f64 * self.multiplier) as i32 as i16).to_string()
            }
        };
        if let Some(unit) = &self.unit {
            result.push_str(unit);
        }
        Ok(result)
    }

    pub fn string_to_value(
        &self,
        text: Option<&str>,
    ) -> Result<Option<NumberValue>, NumberFormatterError> {
        if text.is_none_or(|text| text.is_empty()) && self.allows_null_value {
            return Ok(None);
        }

        let mut text = text.ok_or_else(|| NumberFormatterError::InvalidNumber(String::new()))?;
        if let Some(unit) = &self.unit {
            if let Some(position) = text.rfind(unit) {
                text = &text[..position];
            }
        }

        let kind = self
            .value_kind
            .ok_or(NumberFormatterError::UnsupportedValueType)?;
        let value = match kind {
            NumberKind::Integer => {
                let parsed = parse_integer::<i32>(text)?;
                NumberValue::Integer((parsed as f64 / self.multiplier) as i32)
            }
            NumberKind::Long => {
                let parsed = parse_integer::<i64>(text)?;
                NumberValue::Long((parsed as f64 / self.multiplier) as i64)
            }
            NumberKind::Byte => {
                let parsed = parse_integer::<i8>(text)?;
                NumberValue::Byte((parsed as f64 / self.multiplier) as i32 as i8)
            }
            NumberKind::Short => {
                let parsed = parse_integer::<i16>(text)?;
                NumberValue::Short((parsed as f64 / self.multiplier) as i32 as i16)
            }
            NumberKind::Float => {
                let parsed = parse_java_float(text)? as f32;
                NumberValue::Float((parsed as f64 / self.multiplier) as f32)
            }
            NumberKind::Double => NumberValue::Double(parse_java_float(text)? / self.multiplier),
        };
        self.validate_value(value)?;
        Ok(Some(value))
    }

    pub fn is_valid_value(&self, value: NumberValue) -> Result<bool, NumberFormatterError> {
        if let Some(minimum) = self.minimum {
            if minimum.compare(value)? == Ordering::Greater {
                return Ok(false);
            }
        }
        if let Some(maximum) = self.maximum {
            if maximum.compare(value)? == Ordering::Less {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn validate_value(&self, value: NumberValue) -> Result<(), NumberFormatterError> {
        if self.is_valid_value(value)? {
            Ok(())
        } else {
            Err(NumberFormatterError::ValueOutOfRange)
        }
    }

    fn format_floating(&self, value: f64) -> Result<String, NumberFormatterError> {
        if !value.is_finite() {
            return Err(NumberFormatterError::InvalidNumber(value.to_string()));
        }

        let (negative, digits, exponent) = decimal_parts(value);
        let decimal_exponent = exponent + 1;
        let use_scientific = self.uses_scientific_notation
            && (decimal_exponent <= self.minimum_negative_exponent
                || decimal_exponent >= self.minimum_positive_exponent);
        let mut formatted = if use_scientific {
            let integer_digits = self
                .scientific_max_integer_digits
                .max(self.scientific_min_integer_digits)
                .max(1);
            let fraction_digits = digits.len().saturating_sub(integer_digits);
            if fraction_digits > self.scientific_max_fraction_digits {
                format_scientific_value(
                    value,
                    exponent,
                    integer_digits,
                    self.scientific_min_integer_digits,
                    self.scientific_min_fraction_digits,
                    self.scientific_max_fraction_digits,
                )
                .unwrap_or_else(|| {
                    format_scientific(
                        &digits,
                        exponent,
                        self.scientific_min_integer_digits,
                        self.scientific_max_integer_digits,
                        self.scientific_min_fraction_digits,
                        self.scientific_max_fraction_digits,
                    )
                })
            } else {
                format_scientific(
                    &digits,
                    exponent,
                    self.scientific_min_integer_digits,
                    self.scientific_max_integer_digits,
                    self.scientific_min_fraction_digits,
                    self.scientific_max_fraction_digits,
                )
            }
        } else {
            let fraction_digits = if exponent < 0 {
                (-exponent - 1) as usize + digits.len()
            } else {
                digits.len().saturating_sub(exponent as usize + 1)
            };
            if fraction_digits > self.decimal_max_fraction_digits {
                format_fixed_value(
                    value,
                    self.decimal_min_integer_digits,
                    self.decimal_max_integer_digits,
                    self.decimal_min_fraction_digits,
                    self.decimal_max_fraction_digits,
                )
            } else {
                format_fixed(
                    &digits,
                    exponent,
                    self.decimal_min_integer_digits,
                    self.decimal_max_integer_digits,
                    self.decimal_min_fraction_digits,
                    self.decimal_max_fraction_digits,
                )
            }
        };
        if negative {
            formatted.insert(0, '-');
        }
        Ok(formatted)
    }
}

fn compare_float(left: f64, right: f64) -> Ordering {
    match (left.is_nan(), right.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => match left.partial_cmp(&right).unwrap_or(Ordering::Equal) {
            Ordering::Equal if left == 0.0 && right == 0.0 => {
                right.is_sign_negative().cmp(&left.is_sign_negative())
            }
            ordering => ordering,
        },
    }
}

fn parse_integer<T>(text: &str) -> Result<T, NumberFormatterError>
where
    T: std::str::FromStr,
{
    text.parse()
        .map_err(|_| NumberFormatterError::InvalidNumber(text.to_string()))
}

fn parse_java_float(text: &str) -> Result<f64, NumberFormatterError> {
    let text = text.trim_matches(|character: char| character <= '\u{20}');
    let text = text.strip_suffix(['f', 'F', 'd', 'D']).unwrap_or(text);
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    if unsigned == "Infinity" {
        return Ok(if negative {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        });
    }
    if unsigned == "NaN" {
        return Ok(f64::NAN);
    }
    if unsigned.starts_with("0x") || unsigned.starts_with("0X") {
        return parse_hex_float(unsigned, negative)
            .ok_or_else(|| NumberFormatterError::InvalidNumber(text.to_string()));
    }
    if !text.chars().all(|character| {
        character.is_ascii_digit() || matches!(character, '+' | '-' | '.' | 'e' | 'E')
    }) {
        return Err(NumberFormatterError::InvalidNumber(text.to_string()));
    }
    text.parse::<f64>()
        .map_err(|_| NumberFormatterError::InvalidNumber(text.to_string()))
}

fn parse_hex_float(text: &str, negative: bool) -> Option<f64> {
    let text = text.get(2..)?;
    let exponent_position = text.find(['p', 'P'])?;
    let (significand, exponent) = text.split_at(exponent_position);
    let binary_exponent = exponent.get(1..)?.parse::<i32>().ok()?;
    let mut value = 0.0;
    let mut fractional = false;
    let mut bit_position = 0_i32;
    let mut saw_digit = false;
    for character in significand.chars() {
        if character == '.' && !fractional {
            fractional = true;
            continue;
        }
        let digit = character.to_digit(16)?;
        saw_digit = true;
        value = value * 16.0 + f64::from(digit);
        if fractional {
            bit_position -= 4;
        }
    }
    if !saw_digit {
        return None;
    }
    let value = value * 2.0_f64.powi(binary_exponent.saturating_add(bit_position));
    Some(if negative { -value } else { value })
}

fn decimal_parts(value: f64) -> (bool, String, i32) {
    if value == 0.0 {
        return (value.is_sign_negative(), "0".to_string(), 0);
    }
    let representation = value.abs().to_string();
    let (mantissa, explicit_exponent) = match representation.find(['e', 'E']) {
        Some(position) => (
            &representation[..position],
            representation[position + 1..].parse::<i32>().unwrap_or(0),
        ),
        None => (representation.as_str(), 0),
    };
    let decimal_position = mantissa.find('.').unwrap_or(mantissa.len()) as i32;
    let mut digits: String = mantissa
        .chars()
        .filter(|character| *character != '.')
        .collect();
    let leading_zeroes = digits.bytes().take_while(|digit| *digit == b'0').count();
    digits.drain(..leading_zeroes);
    let exponent = decimal_position - leading_zeroes as i32 - 1 + explicit_exponent;
    (value.is_sign_negative(), digits, exponent)
}

fn format_fixed(
    digits: &str,
    exponent: i32,
    minimum_integer_digits: usize,
    maximum_integer_digits: usize,
    minimum_fraction_digits: usize,
    maximum_fraction_digits: usize,
) -> String {
    let (mut integer, mut fraction) = if exponent < 0 {
        (
            "0".to_string(),
            format!("{}{}", "0".repeat((-exponent - 1) as usize), digits),
        )
    } else {
        let whole_digits = exponent as usize + 1;
        if digits.len() < whole_digits {
            (
                format!("{}{}", digits, "0".repeat(whole_digits - digits.len())),
                String::new(),
            )
        } else {
            (
                digits[..whole_digits].to_string(),
                digits[whole_digits..].to_string(),
            )
        }
    };
    round_fraction(&mut integer, &mut fraction, maximum_fraction_digits);
    fit_integer_digits(&mut integer, minimum_integer_digits, maximum_integer_digits);
    trim_or_pad_fraction(
        &mut fraction,
        minimum_fraction_digits,
        maximum_fraction_digits,
    );
    if fraction.is_empty() {
        integer
    } else {
        format!("{integer}.{fraction}")
    }
}

fn format_fixed_value(
    value: f64,
    minimum_integer_digits: usize,
    maximum_integer_digits: usize,
    minimum_fraction_digits: usize,
    maximum_fraction_digits: usize,
) -> String {
    let rendered = format!("{:.*}", maximum_fraction_digits, value.abs());
    let (mut integer, mut fraction) = match rendered.split_once('.') {
        Some((integer, fraction)) => (integer.to_string(), fraction.to_string()),
        None => (rendered, String::new()),
    };
    fit_integer_digits(&mut integer, minimum_integer_digits, maximum_integer_digits);
    trim_or_pad_fraction(
        &mut fraction,
        minimum_fraction_digits,
        maximum_fraction_digits,
    );
    if fraction.is_empty() {
        integer
    } else {
        format!("{integer}.{fraction}")
    }
}

fn format_scientific(
    digits: &str,
    exponent: i32,
    minimum_integer_digits: usize,
    maximum_integer_digits: usize,
    minimum_fraction_digits: usize,
    maximum_fraction_digits: usize,
) -> String {
    let integer_digits = minimum_integer_digits
        .max(1)
        .min(maximum_integer_digits.max(1));
    let mut integer = digits.chars().take(integer_digits).collect::<String>();
    if integer.len() < integer_digits {
        integer.push_str(&"0".repeat(integer_digits - integer.len()));
    }
    let mut fraction = digits.chars().skip(integer_digits).collect::<String>();
    round_fraction(&mut integer, &mut fraction, maximum_fraction_digits);
    let mut adjusted_exponent = exponent - (integer_digits as i32 - 1);
    if integer.len() > integer_digits {
        adjusted_exponent += integer.len() as i32 - integer_digits as i32;
        integer.truncate(integer_digits);
        fraction = "0".repeat(fraction.len());
    }
    fit_integer_digits(&mut integer, minimum_integer_digits, maximum_integer_digits);
    trim_or_pad_fraction(
        &mut fraction,
        minimum_fraction_digits,
        maximum_fraction_digits,
    );
    if fraction.is_empty() {
        format!("{integer}E{adjusted_exponent}")
    } else {
        format!("{integer}.{fraction}E{adjusted_exponent}")
    }
}

fn format_scientific_value(
    value: f64,
    exponent: i32,
    integer_digits: usize,
    minimum_integer_digits: usize,
    minimum_fraction_digits: usize,
    maximum_fraction_digits: usize,
) -> Option<String> {
    let displayed_exponent = exponent - (integer_digits as i32 - 1);
    let scale = 10.0_f64.powi(displayed_exponent);
    if !scale.is_finite() || scale == 0.0 {
        return None;
    }
    let rendered = format!("{:.*}", maximum_fraction_digits, value.abs() / scale);
    let (mut integer, mut fraction) = match rendered.split_once('.') {
        Some((integer, fraction)) => (integer.to_string(), fraction.to_string()),
        None => (rendered, String::new()),
    };
    let mut displayed_exponent = displayed_exponent;
    if integer.len() > integer_digits {
        displayed_exponent += (integer.len() - integer_digits) as i32;
        integer.truncate(integer_digits);
        fraction = "0".repeat(fraction.len());
    }
    fit_integer_digits(
        &mut integer,
        minimum_integer_digits,
        integer_digits.max(minimum_integer_digits),
    );
    trim_or_pad_fraction(
        &mut fraction,
        minimum_fraction_digits,
        maximum_fraction_digits,
    );
    let mantissa = if fraction.is_empty() {
        integer
    } else {
        format!("{integer}.{fraction}")
    };
    Some(format!("{mantissa}E{displayed_exponent}"))
}

fn round_fraction(integer: &mut String, fraction: &mut String, maximum_fraction_digits: usize) {
    if fraction.len() <= maximum_fraction_digits {
        return;
    }
    let discarded = &fraction.as_bytes()[maximum_fraction_digits..];
    let first_discarded = discarded[0];
    let later_nonzero = discarded[1..].iter().any(|digit| *digit != b'0');
    let last_retained = if maximum_fraction_digits == 0 {
        integer.as_bytes().last().copied().unwrap_or(b'0')
    } else {
        fraction.as_bytes()[maximum_fraction_digits - 1]
    };
    let round_up = first_discarded > b'5'
        || (first_discarded == b'5' && (later_nonzero || (last_retained - b'0') % 2 == 1));
    fraction.truncate(maximum_fraction_digits);
    if !round_up {
        return;
    }
    let mut fractional_digits = fraction.bytes().collect::<Vec<_>>();
    if increment_digits(&mut fractional_digits) {
        let mut integer_digits = integer.bytes().collect::<Vec<_>>();
        if increment_digits(&mut integer_digits) {
            integer_digits.insert(0, b'1');
        }
        *integer = String::from_utf8(integer_digits).expect("decimal digits are ASCII");
    }
    *fraction = String::from_utf8(fractional_digits).expect("decimal digits are ASCII");
}

fn increment_digits(digits: &mut Vec<u8>) -> bool {
    for digit in digits.iter_mut().rev() {
        if *digit < b'9' {
            *digit += 1;
            return false;
        }
        *digit = b'0';
    }
    true
}

fn fit_integer_digits(integer: &mut String, minimum: usize, maximum: usize) {
    if integer.len() > maximum {
        *integer = integer[integer.len() - maximum..].to_string();
    }
    if integer.len() < minimum {
        *integer = format!("{}{}", "0".repeat(minimum - integer.len()), integer);
    }
}

fn trim_or_pad_fraction(fraction: &mut String, minimum: usize, maximum: usize) {
    fraction.truncate(maximum);
    while fraction.len() > minimum && fraction.ends_with('0') {
        fraction.pop();
    }
    if fraction.len() < minimum {
        fraction.push_str(&"0".repeat(minimum - fraction.len()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_scaled_decimal_and_scientific_values_with_java_thresholds() {
        let formatter =
            JavaNumberFormatter::with_options(0.0, 1.0, 100.0, false, Some("%".to_string()));
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(0.125))),
            Ok("12.5%".to_string())
        );
        let formatter = JavaNumberFormatter::new();
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(1e7))),
            Ok("1.0E7".to_string())
        );
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(0.001))),
            Ok("0.001".to_string())
        );
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(0.0001))),
            Ok("1.0E-4".to_string())
        );
    }

    #[test]
    fn parses_each_numeric_kind_and_applies_multiplier_and_unit() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum(Some(NumberValue::Integer(-100)));
        formatter.set_maximum(Some(NumberValue::Integer(100)));
        formatter.set_multiplier(2.0);
        formatter.set_unit(Some("px".to_string()));
        assert_eq!(
            formatter.string_to_value(Some("8px")),
            Ok(Some(NumberValue::Integer(4)))
        );
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Integer(4))),
            Ok("8px".to_string())
        );

        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum(Some(NumberValue::Float(-1.0)));
        formatter.set_multiplier(2.0);
        assert_eq!(
            formatter.string_to_value(Some("0.5")),
            Ok(Some(NumberValue::Float(0.25)))
        );

        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum(Some(NumberValue::Byte(i8::MIN)));
        formatter.set_multiplier(2.0);
        assert_eq!(
            formatter.string_to_value(Some("127")),
            Ok(Some(NumberValue::Byte(63)))
        );
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Byte(127))),
            Ok("-2".to_string())
        );

        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum(Some(NumberValue::Short(i16::MIN)));
        formatter.set_multiplier(2.0);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Short(12))),
            Ok("24".to_string())
        );

        let mut formatter = JavaNumberFormatter::new();
        formatter.set_value_kind(Some(NumberKind::Long));
        assert_eq!(
            formatter.string_to_value(Some("9007199254740993")),
            Ok(Some(NumberValue::Long(9_007_199_254_740_992)))
        );
    }

    #[test]
    fn enforces_null_policy_ranges_and_numeric_type_compatibility() {
        let mut formatter = JavaNumberFormatter::with_options(0.0, 10.0, 1.0, true, None);
        assert_eq!(formatter.string_to_value(Some("")), Ok(None));
        assert_eq!(formatter.value_to_string(None), Ok(String::new()));
        assert_eq!(
            formatter.string_to_value(Some("11")),
            Err(NumberFormatterError::ValueOutOfRange)
        );

        formatter.set_minimum(Some(NumberValue::Integer(0)));
        assert_eq!(
            formatter.string_to_value(Some("5")),
            Err(NumberFormatterError::IncomparableValueTypes)
        );
    }

    #[test]
    fn honors_fraction_digit_limits_and_disables_scientific_notation() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum_fraction_digits(2);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(1.5))),
            Ok("1.50".to_string())
        );
        formatter.set_maximum_fraction_digits(1);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(1.56))),
            Ok("1.6".to_string())
        );
        formatter.set_maximum_fraction_digits(2);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(2.675))),
            Ok("2.67".to_string())
        );
        formatter.set_uses_scientific_notation(false);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(1e7))),
            Ok("10000000.0".to_string())
        );
    }

    #[test]
    fn rounds_fraction_digits_half_even_and_carries_into_the_integer() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_maximum_fraction_digits(1);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(1.99))),
            Ok("2".to_string())
        );
        formatter.set_maximum_fraction_digits(0);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(2.5))),
            Ok("2".to_string())
        );
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(2.6))),
            Ok("3".to_string())
        );
    }

    #[test]
    fn parses_java_hexadecimal_floating_point_values() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_minimum(Some(NumberValue::Double(-10.0)));
        formatter.set_maximum(Some(NumberValue::Double(10.0)));
        assert_eq!(
            formatter.string_to_value(Some("0x1.8p1")),
            Ok(Some(NumberValue::Double(3.0)))
        );
        assert!(formatter.string_to_value(Some("inf")).is_err());
    }

    #[test]
    fn supports_parsing_without_range_bounds_when_the_type_is_set_explicitly() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_value_kind(Some(NumberKind::Double));
        assert_eq!(
            formatter.string_to_value(Some("1.25")),
            Ok(Some(NumberValue::Double(1.25)))
        );
    }

    #[test]
    fn uses_exact_rounding_for_scientific_notation_when_fraction_digits_are_limited() {
        let mut formatter = JavaNumberFormatter::new();
        formatter.set_maximum_fraction_digits(2);
        assert_eq!(
            formatter.value_to_string(Some(NumberValue::Double(2.675e-4))),
            Ok("2.67E-4".to_string())
        );
    }
}
