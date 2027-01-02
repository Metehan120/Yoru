//! CPU times of each part of a frame, and the GPU's for all of it, printed when the app exits. Only built with the `profile` feature.

use std::{
    cell::RefCell,
    fmt::Write,
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub enum Stage {
    Frame,
    Hooks,
    Animations,
    Updates,
    Layout,
    PaintFrames,
    PaintTexts,
    LayoutHooks,
    Acquire,
    Upload,
    UploadRects,
    UploadImages,
    UploadTexts,
    Encode,
    Submit,
    Finish,
    Present,
    GpuFrame,
    GpuBackdrops,
}

/// In the order of `Stage`, indented under what they are a part of.
const NAMES: [&str; 19] = [
    "frame",
    "  draw hooks",
    "  animations",
    "  updates",
    "  layout",
    "    paint frames",
    "    paint texts",
    "  layout hooks",
    "  acquire",
    "  upload",
    "    upload rects",
    "    upload images",
    "    upload texts",
    "  encode",
    "  submit",
    "    finish",
    "  present",
    "gpu frame",
    "  gpu backdrops",
];

/// The time of one part of a frame, over every frame that reached it. It is the CPU's, except for
/// those named `gpu ..`.
#[derive(Debug, Clone, Copy)]
pub struct Recording {
    pub name: &'static str,
    pub average: Duration,
    /// The average of the slowest 1%.
    pub low: Duration,
    pub max: Duration,
    pub frames: usize,
}

#[derive(Default)]
pub struct Stats {
    current: [Option<Duration>; NAMES.len()],
    /// In nanoseconds, of every frame that reached the stage.
    times: [Vec<u32>; NAMES.len()],
    frames: u32,
}

impl Stats {
    pub fn add(&mut self, stage: Stage, time: Duration) {
        *self.current[stage as usize].get_or_insert_default() += time;
    }

    /// A time that does not belong to the frame being recorded, as the GPU's come back later.
    pub fn record(&mut self, stage: Stage, time: Duration) {
        let time = time.as_nanos().try_into().unwrap_or(u32::MAX);
        self.times[stage as usize].push(time);
    }

    pub fn end_frame(&mut self) {
        for (times, current) in self.times.iter_mut().zip(&mut self.current) {
            if let Some(time) = current.take() {
                times.push(time.as_nanos().try_into().unwrap_or(u32::MAX));
            }
        }
        self.frames += 1;
    }

    pub fn recordings(&self) -> Vec<Recording> {
        let average = |times: &[u32]| {
            let sum: u64 = times.iter().map(|&time| u64::from(time)).sum();
            Duration::from_nanos(sum / times.len() as u64)
        };
        let reached = NAMES.iter().zip(&self.times).filter(|(_, t)| !t.is_empty());
        reached
            .map(|(name, times)| {
                // the slowest 1% moved to the front, in no order
                let mut slowest = times.clone();
                let count = slowest.len().div_ceil(100);
                slowest.select_nth_unstable_by(count - 1, |a, b| b.cmp(a));
                let slowest = &slowest[..count];
                Recording {
                    name: name.trim_start(),
                    average: average(times),
                    low: average(slowest),
                    max: Duration::from_nanos(slowest.iter().copied().max().unwrap_or(0).into()),
                    frames: times.len(),
                }
            })
            .collect()
    }

    pub fn report(&self, over: Duration) -> String {
        let ms = |time: Duration| time.as_secs_f64() * 1e3;
        let mut out = format!(
            "{} frames in {:.1} s\n{:18}{:>10}{:>10}{:>10}{:>8}\n",
            self.frames,
            over.as_secs_f64(),
            "ms",
            "avg",
            "1% low",
            "max",
            "frames",
        );

        for recording in self.recordings() {
            // indented as in `NAMES`
            let name = NAMES.iter().find(|n| n.trim_start() == recording.name);
            let _ = writeln!(
                out,
                "{:18}{:>10.3}{:>10.3}{:>10.3}{:>8}",
                name.unwrap_or(&recording.name),
                ms(recording.average),
                ms(recording.low),
                ms(recording.max),
                recording.frames,
            );
        }
        out
    }
}

thread_local! {
    /// And when the first frame started.
    static STATS: RefCell<(Stats, Option<Instant>)> = RefCell::default();
}

/// Times from its creation until it is dropped.
pub struct Scope {
    stage: Stage,
    start: Instant,
}

pub fn scope(stage: Stage) -> Scope {
    let start = Instant::now();
    STATS.with_borrow_mut(|(_, first)| {
        first.get_or_insert(start);
    });
    Scope { stage, start }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let time = self.start.elapsed();
        STATS.with_borrow_mut(|(stats, _)| {
            stats.add(self.stage, time);
            if matches!(self.stage, Stage::Frame) {
                stats.end_frame();
            }
        });
    }
}

/// See `Stats::record`.
pub fn add(stage: Stage, time: Duration) {
    STATS.with_borrow_mut(|(stats, _)| stats.record(stage, time));
}

/// Of every finished frame since the app started, in all windows.
pub fn recordings() -> Vec<Recording> {
    STATS.with_borrow(|(stats, _)| stats.recordings())
}

/// Of every frame since the app started.
pub fn print() {
    STATS.with_borrow(|(stats, first)| {
        if let Some(first) = first {
            eprintln!("{}", stats.report(first.elapsed()));
        }
    });
}
