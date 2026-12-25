use super::{E, Result};

pub(super) fn scale_decimal(mantissa: u64, scale: i32) -> Result<f64> {
    format!("{mantissa}e{scale}").parse().map_err(|_| E::Value)
}
