use crate::Options;
use enterprise_window::FrameStats;
use glam::Vec2;
use serde_json::json;
use std::time::Instant;

/// Measure intervals between completed presentations, excluding a one-second warmup.
#[derive(Default)]
pub struct Benchmark {
    warmup: Option<Instant>,
    start: Option<Instant>,
    last: Option<Instant>,
    intervals: Vec<f64>,
    draws: usize,
    visible: usize,
    cpu_ms: f64,
}

impl Benchmark {
    pub fn sample(
        &mut self,
        options: &Options,
        s: FrameStats,
        backend: &str,
        size: Vec2,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let now = Instant::now();
        if now
            .duration_since(*self.warmup.get_or_insert(now))
            .as_secs_f64()
            < 1.
        {
            return Ok(true);
        }
        let start = *self.start.get_or_insert(now);
        let Some(last) = self.last.replace(now) else {
            return Ok(true);
        };
        self.intervals
            .push(now.duration_since(last).as_secs_f64() * 1000.);
        self.draws += s.draws;
        self.visible += s.visible;
        self.cpu_ms += s.cpu_frame_ms;
        let duration = now.duration_since(start).as_secs_f64();
        if duration < options.duration as f64 {
            return Ok(true);
        }
        self.intervals.sort_unstable_by(f64::total_cmp);
        let n = self.intervals.len() as f64;
        let percentile = |p: f64| self.intervals[(n * p).ceil() as usize - 1];
        let result = json!({
            "engine_version":env!("CARGO_PKG_VERSION"),"backend":backend,"objects":s.total,"seed":options.seed,
            "resolution":[size.x as u32,size.y as u32],"vsync":!options.no_vsync,"duration_seconds":duration,
            "warmup_seconds":1,"frames":n as usize,"average_fps":n/duration,"average_frame_time_ms":duration*1000./n,
            "p95_frame_time_ms":percentile(0.95),"p99_frame_time_ms":percentile(0.99),
            "average_draw_calls":self.draws as f64/n,"average_visible":self.visible as f64/n,
            "average_cpu_frame_ms":self.cpu_ms/n,"cameras":s.cameras,"targets":s.targets,
            "profile":if cfg!(debug_assertions){"debug"}else{"release"}
        });
        let path = options
            .output
            .clone()
            .unwrap_or_else(|| format!("benchmark-{}.json", s.total).into());
        let data = serde_json::to_string_pretty(&result)?;
        std::fs::write(path, &data)?;
        println!("{data}");
        Ok(false)
    }
}
