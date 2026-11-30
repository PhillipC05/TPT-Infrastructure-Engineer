use chrono::{DateTime, NaiveDate, SecondsFormat, Utc};
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::error::{ApiError, ApiResult};

pub fn pagination(skip: Option<i64>, limit: Option<i64>, max: i64) -> (i64, i64) {
    let skip = skip.unwrap_or(0).max(0);
    let limit = limit.unwrap_or(50).clamp(0, max);
    (skip, limit)
}

pub fn round_money(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointNearestEven)
}

pub fn round_to(value: f64, digits: u32) -> f64 {
    let factor = 10f64.powi(digits as i32);
    (value * factor).round() / factor
}

pub fn iso(dt: DateTime<Utc>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Micros, false)
}

pub fn iso_opt(dt: Option<DateTime<Utc>>) -> Option<String> {
    dt.map(iso)
}

pub fn iso_or_now(dt: Option<DateTime<Utc>>) -> String {
    iso(dt.unwrap_or_else(Utc::now))
}

pub fn date_string(date: NaiveDate) -> String {
    date.format("%Y-%m-%d").to_string()
}

pub fn decimal_to_f64(value: Decimal) -> f64 {
    use rust_decimal::prelude::ToPrimitive;
    value.to_f64().unwrap_or(0.0)
}

pub fn decimal_opt(value: Option<Decimal>) -> Option<f64> {
    value.map(decimal_to_f64)
}

/// Python truthiness for decimals: zero is falsy and becomes `None`.
pub fn decimal_truthy(value: Option<Decimal>) -> Option<f64> {
    value.filter(|d| !d.is_zero()).map(decimal_to_f64)
}

pub fn value_to_decimal(value: Option<&Value>) -> Option<Decimal> {
    let value = value?;
    if value.is_null() {
        return None;
    }
    if let Some(s) = value.as_str() {
        return s.trim().parse::<Decimal>().ok();
    }
    if let Some(f) = value.as_f64() {
        return Decimal::from_f64_retain(f);
    }
    if let Some(i) = value.as_i64() {
        return Some(Decimal::from(i));
    }
    if let Some(u) = value.as_u64() {
        return Some(Decimal::from(u));
    }
    None
}

pub fn value_to_f64(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    if let Some(f) = value.as_f64() {
        return Some(f);
    }
    if let Some(s) = value.as_str() {
        return s.trim().parse::<f64>().ok();
    }
    None
}

/// Python `str.title()` approximation.
pub fn title_case(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut boundary = true;
    for ch in value.chars() {
        if ch.is_alphanumeric() {
            if boundary {
                out.extend(ch.to_uppercase());
            } else {
                out.extend(ch.to_lowercase());
            }
            boundary = false;
        } else {
            out.push(ch);
            boundary = true;
        }
    }
    out
}

pub fn de_decimal<'de, D>(deserializer: D) -> Result<Decimal, D::Error>
where
    D: Deserializer<'de>,
{
    use serde::de::Error as _;
    let value = Value::deserialize(deserializer)?;
    value_to_decimal(Some(&value)).ok_or_else(|| D::Error::custom("invalid decimal value"))
}

pub fn de_opt_decimal<'de, D>(deserializer: D) -> Result<Option<Decimal>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(value_to_decimal(value.as_ref()))
}

pub fn de_opt_i64_flex<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: Deserializer<'de>,
{
    let value = Option::<Value>::deserialize(deserializer)?;
    Ok(match value {
        None | Some(Value::Null) => None,
        Some(Value::Number(n)) => n.as_i64(),
        Some(Value::String(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    })
}

pub fn validate_length(field: &str, value: &str, min: usize, max: usize) -> ApiResult<()> {
    let len = value.chars().count();
    if len < min {
        return Err(ApiError::validation(
            field,
            format!("ensure this value has at least {min} characters"),
        ));
    }
    if len > max {
        return Err(ApiError::validation(
            field,
            format!("ensure this value has at most {max} characters"),
        ));
    }
    Ok(())
}
