/// 0 at the ends, 1 at the midpoint.
pub fn flash_envelope(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (std::f32::consts::PI * t).sin()
}

/// 1 at the ends, 1.08 at the midpoint.
pub fn dot_pulse(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 + 0.08 * (std::f32::consts::PI * t).sin()
}

/// 1 at the ends, 1.015 at the midpoint.
pub fn breath(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 + 0.015 * (std::f32::consts::PI * t).sin()
}

/// Fraction of a countdown that remains, clamped to 0..1.
pub fn armed_fraction(remaining_secs: f32, total_secs: f32) -> f32 {
    if total_secs <= 0.0 {
        return 0.0;
    }
    (remaining_secs / total_secs).clamp(0.0, 1.0)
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

    #[test]
    fn dot_pulse_peaks_at_midpoint() {
        close(dot_pulse(0.0), 1.0);
        close(dot_pulse(0.5), 1.08);
        close(dot_pulse(1.0), 1.0);
    }

    #[test]
    fn breath_peaks_at_midpoint() {
        close(breath(0.0), 1.0);
        close(breath(0.5), 1.015);
        close(breath(1.0), 1.0);
    }

    #[test]
    fn armed_fraction_covers_full_countdown() {
        close(armed_fraction(10.0, 10.0), 1.0);
        close(armed_fraction(5.0, 10.0), 0.5);
        close(armed_fraction(0.0, 10.0), 0.0);
    }

    #[test]
    fn armed_fraction_never_negative() {
        close(armed_fraction(-1.0, 10.0), 0.0);
        close(armed_fraction(0.0, 10.0), 0.0);
    }

    #[test]
    fn armed_fraction_zero_total_is_zero() {
        close(armed_fraction(5.0, 0.0), 0.0);
        close(armed_fraction(5.0, -10.0), 0.0);
    }

    #[test]
    fn armed_fraction_clamps_above_one() {
        close(armed_fraction(20.0, 10.0), 1.0);
    }
}
