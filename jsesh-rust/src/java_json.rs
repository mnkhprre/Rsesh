//! Minimal JSON writer matching `jseshJsExport`'s `Json`.
//!
//! Java writes fixture JSON itself instead of pulling in a serializer. This
//! port keeps the details that affect generated output:
//!
//! - `null`, booleans, strings, arrays and objects;
//! - strings escape `"`, `\`, newline, carriage return, tab and other control
//!   characters `< 0x20`; non-ASCII text is left as is;
//! - `NaN` and infinities are written as `null`;
//! - integral `f64` values whose absolute value is `< 1e15` are printed
//!   without a fractional part;
//! - other `f64` values are printed like Java `Double.toString`, including
//!   scientific notation when appropriate.

/// Writes `value` as compact JSON, in the object order supplied.
pub fn to_json(value: &JavaJson) -> String {
    let mut out = String::new();
    write_json(value, &mut out);
    out
}

/// Writes `value` as compact JSON, reading object order from `value`.
pub fn serde_to_json(value: &serde_json::Value) -> String {
    let converted = JavaJson::from_serde(value);
    to_json(&converted)
}

/// A JSON value. Objects keep insertion order, as Java `LinkedHashMap` does.
#[derive(Debug, Clone, PartialEq)]
pub enum JavaJson {
    Null,
    Boolean(bool),
    /// Non-double number (`Integer`, `Long`, ... in Java).
    Integer(i64),
    /// Non-negative integer which doesn't fit `i64`.
    Unsigned(u64),
    /// `Double` in Java.
    Double(f64),
    String(String),
    Array(Vec<JavaJson>),
    Object(Vec<(String, JavaJson)>),
}

impl JavaJson {
    pub fn from_serde(value: &serde_json::Value) -> Self {
        match value {
            serde_json::Value::Null => Self::Null,
            serde_json::Value::Bool(value) => Self::Boolean(*value),
            serde_json::Value::Number(number) => {
                if let Some(value) = number.as_i64() {
                    Self::Integer(value)
                } else if let Some(value) = number.as_u64() {
                    Self::Unsigned(value)
                } else if let Some(value) = number.as_f64() {
                    Self::Double(value)
                } else {
                    Self::Null
                }
            }
            serde_json::Value::String(value) => Self::String(value.clone()),
            serde_json::Value::Array(values) => {
                Self::Array(values.iter().map(Self::from_serde).collect())
            }
            serde_json::Value::Object(values) => Self::Object(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), Self::from_serde(value)))
                    .collect(),
            ),
        }
    }
}

fn write_json(value: &JavaJson, out: &mut String) {
    match value {
        JavaJson::Null => out.push_str("null"),
        JavaJson::Boolean(value) => out.push_str(if *value { "true" } else { "false" }),
        JavaJson::Integer(value) => out.push_str(&value.to_string()),
        JavaJson::Unsigned(value) => out.push_str(&value.to_string()),
        JavaJson::Double(value) => write_double(*value, out),
        JavaJson::String(value) => write_string(value, out),
        JavaJson::Array(values) => {
            out.push('[');
            let mut first = true;
            for value in values {
                if !first {
                    out.push(',');
                }
                first = false;
                write_json(value, out);
            }
            out.push(']');
        }
        JavaJson::Object(entries) => {
            out.push('{');
            let mut first = true;
            for (key, value) in entries {
                if !first {
                    out.push(',');
                }
                first = false;
                write_string(key, out);
                out.push(':');
                write_json(value, out);
            }
            out.push('}');
        }
    }
}

fn write_double(value: f64, out: &mut String) {
    if !value.is_finite() {
        out.push_str("null");
    } else if value == value.trunc() && value.abs() < 1e15 {
        // Java `(long) d`, which here can't overflow: `abs(d) < 1e15`.
        out.push_str(&(value.trunc() as i64).to_string());
    } else {
        out.push_str(&java_double_to_string(value));
    }
}

fn write_string(value: &str, out: &mut String) {
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", ch as u32));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

fn java_double_to_string(value: f64) -> String {
    if value == 0.0 {
        return if value.is_sign_negative() { "-0.0" } else { "0.0" }.to_string();
    }

    let scientific = format!("{value:e}");
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("Rust scientific format contains an exponent");
    let exponent: i32 = exponent.parse().expect("integer exponent");

    // Java `Double.toString` uses decimal notation for `1e-3 <= abs(d) < 1e7`.
    // Integral values inside `1e15` were already printed by `writeDouble`, so
    // this branch only needs to choose notation.
    if (-3..7).contains(&exponent) {
        let decimal = format!("{value}");
        if decimal.contains('.') {
            return decimal;
        }
        return format!("{decimal}.0");
    }

    let mut mantissa = mantissa.to_string();
    if !mantissa.contains('.') {
        mantissa.push_str(".0");
    }
    format!("{mantissa}E{exponent}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(entries: Vec<(&str, JavaJson)>) -> JavaJson {
        JavaJson::Object(
            entries
                .into_iter()
                .map(|(key, value)| (key.to_string(), value))
                .collect(),
        )
    }

    #[test]
    fn writes_ordered_compact_json() {
        let value = object(vec![
            ("mdc", JavaJson::String("A1-G17".to_string())),
            ("picture", JavaJson::String("cases/0.png".to_string())),
            ("n", JavaJson::Integer(3)),
            ("ok", JavaJson::Boolean(true)),
            ("none", JavaJson::Null),
        ]);
        assert_eq!(
            to_json(&value),
            r#"{"mdc":"A1-G17","picture":"cases/0.png","n":3,"ok":true,"none":null}"#
        );
    }

    #[test]
    fn escapes_strings_like_java() {
        let value = JavaJson::String("hello\nworld\r\t\"\\\u{1}é".to_string());
        assert_eq!(
            to_json(&value),
            "\"hello\\nworld\\r\\t\\\"\\\\\\u0001é\""
        );
    }

    #[test]
    fn writes_doubles_like_java_json() {
        let cases = [
            (1.0, "1"),
            (1.5, "1.5"),
            (1e15, "1.0E15"),
            (1e16, "1.0E16"),
            (1e-3, "0.001"),
            (1e-4, "1.0E-4"),
            (1e20, "1.0E20"),
            (1e100, "1.0E100"),
            (123456789012345.0, "123456789012345"),
            (1234567890123456.0, "1.234567890123456E15"),
            (0.0001, "1.0E-4"),
            (0.00001, "1.0E-5"),
            (f64::NAN, "null"),
            (f64::INFINITY, "null"),
            (-0.0, "0"),
        ];
        for (input, expected) in cases {
            assert_eq!(to_json(&JavaJson::Double(input)), expected, "{input}");
        }
    }

    #[test]
    fn reads_serde_json_and_preserves_arrays() {
        let value = serde_json::json!({
            "a": [1, 1.5, true, null],
            "s": "x"
        });
        // serde_json object keys are sorted in its default map; order inside
        // arrays is always preserved.
        assert_eq!(
            serde_to_json(&value),
            r#"{"a":[1,1.5,true,null],"s":"x"}"#
        );
    }
}
