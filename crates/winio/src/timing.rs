// SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
// Copyright 2026 FreeFlite (https://github.com/Freeflite/RustPainter)

//! Precise sleeping.
use std::time::{Duration, Instant};

/// Precise sleep: coarse `thread::sleep` for (ms - 2.0), then spin until the deadline.
/// `ms <= 0` returns immediately.
pub fn sleep_ms(ms: f64) {
    if ms.is_nan() || ms <= 0.0 {
        return;
    }
    let deadline = Instant::now() + Duration::from_secs_f64(ms / 1000.0);
    if ms > 2.0 {
        std::thread::sleep(Duration::from_secs_f64((ms - 2.0) / 1000.0));
    }
    while Instant::now() < deadline {
        std::hint::spin_loop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_elapses() {
        crate::init();
        // Every try sleeps at least 5 ms; the best of a few shows it doesn't oversleep, even
        // on a busy machine where one try can be held up.
        let tries: Vec<f64> = (0..5)
            .map(|_| {
                let t = Instant::now();
                sleep_ms(5.0);
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        assert!(tries.iter().all(|&e| e >= 5.0), "{tries:?}");
        let best = tries.iter().cloned().fold(f64::MAX, f64::min);
        assert!(best < 20.0, "{tries:?}");
    }

    #[test]
    fn non_positive_returns() {
        sleep_ms(0.0);
        sleep_ms(-3.0);
    }
}
