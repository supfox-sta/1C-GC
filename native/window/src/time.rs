//! Clock and frame statistics independent of the window and GPU.
use std::time::{Duration, Instant};

const MAX_DELTA: Duration = Duration::from_millis(100);
const SAMPLE_PERIOD: Duration = Duration::from_millis(250);

/// Frame clock driven by monotonic timestamps supplied by the caller.
#[derive(Default)]
pub struct Time {
    previous: Option<Instant>,
    delta: Duration,
    elapsed: Duration,
    frames: u64,
    sample: Duration,
    intervals: u64,
    average_seconds: f64,
}

impl Time {
    /// Begin one update. Measure actual intervals before clamping the simulation step.
    pub fn tick(&mut self, now: Instant) {
        self.frames += 1;
        let Some(last) = self.previous.replace(now) else {
            return;
        };
        let interval = now.saturating_duration_since(last);
        self.delta = interval.min(MAX_DELTA);
        self.elapsed += interval;
        self.sample += interval;
        self.intervals += 1;
        if self.sample >= SAMPLE_PERIOD {
            self.average_seconds = self.sample.as_secs_f64() / self.intervals as f64;
            self.sample = Duration::ZERO;
            self.intervals = 0;
        }
    }

    /// Exclude a pause from the next update, retaining elapsed time and frame count.
    pub fn reset_clock(&mut self) {
        *self = Self {
            elapsed: self.elapsed,
            frames: self.frames,
            ..Self::default()
        };
    }

    /// Simulation step in seconds, zero on startup and capped at 100 ms.
    pub fn delta(&self) -> f32 {
        self.delta.as_secs_f32()
    }

    /// Real active time between ticks, excluding pauses marked by [Self::reset_clock].
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Total number of updates, including the first one.
    pub fn frame_count(&self) -> u64 {
        self.frames
    }

    /// Average update rate of the last completed sample, zero before the first sample.
    pub fn fps(&self) -> f32 {
        if self.average_seconds > 0. {
            self.average_seconds.recip() as f32
        } else {
            0.
        }
    }

    /// Average milliseconds between updates, independent of the simulation cap.
    pub fn frame_ms(&self) -> f32 {
        (self.average_seconds * 1000.) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_frame_and_steady_rate() {
        let mut time = Time::default();
        let now = Instant::now();
        time.tick(now);
        assert_eq!(time.delta(), 0.);
        assert_eq!(time.fps(), 0.);
        for i in 1..=25 {
            time.tick(now + Duration::from_millis(10 * i));
        }
        assert_eq!(time.frame_count(), 26);
        assert_eq!(time.delta(), 0.01);
        assert_eq!(time.frame_ms(), 10.);
        assert_eq!(time.fps(), 100.);
    }

    #[test]
    fn slow_frame_limits_movement_but_not_statistics() {
        let mut time = Time::default();
        let now = Instant::now();
        time.tick(now);
        time.tick(now + Duration::from_secs(2));
        assert_eq!(time.delta(), 0.1);
        assert_eq!(time.elapsed(), Duration::from_secs(2));
        assert_eq!(time.fps(), 0.5);
        assert_eq!(time.frame_ms(), 2000.);
    }

    #[test]
    fn resume_excludes_suspended_interval() {
        let mut time = Time::default();
        let now = Instant::now();
        time.tick(now);
        time.tick(now + Duration::from_secs(1));
        time.reset_clock();
        time.tick(now + Duration::from_secs(120));
        assert_eq!(time.elapsed(), Duration::from_secs(1));
        assert_eq!(time.frame_count(), 3);
        assert_eq!(time.delta(), 0.);
        assert_eq!(time.fps(), 0.);
    }
}
