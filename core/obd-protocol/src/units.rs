/// Converts degrees Celsius to Fahrenheit.
pub fn c_to_f(celsius: f64) -> f64 {
    celsius * 9.0 / 5.0 + 32.0
}

/// Converts kilometers per hour to miles per hour.
pub fn kmh_to_mph(kmh: f64) -> f64 {
    kmh * 0.621_371
}

/// Converts kilopascals to pounds per square inch.
pub fn kpa_to_psi(kpa: f64) -> f64 {
    kpa * 0.145_038
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_units_accurately() {
        assert!((c_to_f(100.0) - 212.0).abs() < 1e-6);
        assert!((c_to_f(0.0) - 32.0).abs() < 1e-6);
        assert!((kmh_to_mph(100.0) - 62.1371).abs() < 1e-4);
        assert!((kpa_to_psi(100.0) - 14.5038).abs() < 1e-4);
    }
}
