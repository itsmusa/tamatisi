/// 0 at the ends, 1 at the midpoint.
pub fn flash_envelope(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (std::f32::consts::PI * t).sin()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn flash_envelope_hits_expected_points() {
        close(flash_envelope(0.0), 0.0);
        close(flash_envelope(0.5), 1.0);
        close(flash_envelope(1.0), 0.0);
    }

    #[test]
    fn flash_envelope_clamps_outside_unit_range() {
        close(flash_envelope(-0.5), 0.0);
        close(flash_envelope(1.5), 0.0);
        close(flash_envelope(-100.0), 0.0);
        close(flash_envelope(100.0), 0.0);
    }
}
