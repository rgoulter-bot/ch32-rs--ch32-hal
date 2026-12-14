//! Debounce one key. The first different sample starts the count at zero.
pub(crate) fn sample(stable: bool, previous: bool, raw: bool, count: u8) -> (u8, bool) {
    if raw == stable || raw != previous {
        return (0, false);
    }
    let count = count + 1;
    (count, count >= 5)
}

#[cfg(test)]
mod tests {
    use super::sample;

    #[test]
    fn press_and_release_require_six_consecutive_samples() {
        for raw in [true, false] {
            let stable = !raw;
            let mut result = sample(stable, stable, raw, 0);
            assert_eq!(result, (0, false));
            for expected in 1..5 {
                result = sample(stable, raw, raw, result.0);
                assert_eq!(result, (expected, false));
            }
            assert_eq!(sample(stable, raw, raw, result.0), (5, true));
            assert_eq!(sample(raw, raw, raw, 5), (0, false));
        }
    }

    #[test]
    fn bounce_before_the_threshold_restarts_the_count() {
        assert_eq!(sample(false, true, false, 4), (0, false));
        assert_eq!(sample(false, false, true, 0), (0, false));
    }
}
