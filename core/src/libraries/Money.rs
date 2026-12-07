use crate::libraries::{CoreError, Result};

pub struct Money;

impl Money {
    pub fn parse(input: &str) -> Result<i64> {
        let cleaned: String = input
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();
        if cleaned.is_empty() {
            return Ok(0);
        }
        let value: f64 = cleaned.parse().or_else(|_| {
            CoreError::invalid(format!("\"{}\" is not a valid amount.", input.trim()))
        })?;
        if !value.is_finite() || value.abs() > 1e12 {
            return CoreError::invalid("Amount is out of range.");
        }
        Ok((value * 100.0).round() as i64)
    }

    pub fn parse_quantity(input: &str) -> Result<f64> {
        let t = input.trim().replace(',', "");
        if t.is_empty() {
            return CoreError::invalid("Quantity is required.");
        }
        let q: f64 = t.parse().or_else(|_| {
            CoreError::invalid(format!("\"{}\" is not a valid quantity.", input.trim()))
        })?;
        if !q.is_finite() || q <= 0.0 || q > 1e9 {
            return CoreError::invalid("Quantity must be greater than zero.");
        }
        Ok(q)
    }

    pub fn parse_percent(input: &str) -> Result<f64> {
        let t = input.trim().trim_end_matches('%').trim();
        if t.is_empty() {
            return Ok(0.0);
        }
        let p: f64 = t.parse().or_else(|_| {
            CoreError::invalid(format!("\"{}\" is not a valid percentage.", input.trim()))
        })?;
        if !(0.0..=100.0).contains(&p) {
            return CoreError::invalid("Percentage must be between 0 and 100.");
        }
        Ok(p)
    }

    pub fn format_amount(cents: i64) -> String {
        let neg = cents < 0;
        let abs = cents.unsigned_abs();
        let whole = (abs / 100).to_string();
        let mut grouped = String::with_capacity(whole.len() + whole.len() / 3);
        for (i, ch) in whole.chars().enumerate() {
            if i > 0 && (whole.len() - i).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(ch);
        }
        format!("{}{}.{:02}", if neg { "-" } else { "" }, grouped, abs % 100)
    }

    pub fn format(cents: i64, symbol: &str) -> String {
        let amount = Self::format_amount(cents.abs());
        let sign = if cents < 0 { "-" } else { "" };
        if symbol.is_empty() {
            format!("{sign}{amount}")
        } else {
            format!("{sign}{symbol} {amount}")
        }
    }

    pub fn format_quantity(q: f64) -> String {
        let s = format!("{q:.3}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        s.to_string()
    }

    pub fn format_percent(p: f64) -> String {
        Self::format_quantity(p)
    }
}
