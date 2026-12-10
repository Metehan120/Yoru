//! What both apps share: the data, the scripted work and the measuring.

use std::time::{Duration, Instant};

const WARMUP: Duration = Duration::from_secs(3);
const MEASURE: Duration = Duration::from_secs(10);
/// `/proc` counts CPU time in these.
const TICKS_PER_SECOND: f64 = 100.0;
const SCROLL_SPEED: f32 = 900.0;
const SCROLL_SPAN: f32 = 20_000.0;

pub struct Todo {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    /// The list scrolls up and down.
    Scroll,
    /// One todo near the top is ticked or unticked every frame.
    Toggle,
}

pub struct Options {
    pub count: usize,
    pub work: Work,
    pub plain: bool,
}

pub fn options() -> Options {
    let args: Vec<String> = std::env::args().skip(1).collect();
    Options {
        count: args.first().and_then(|a| a.parse().ok()).unwrap_or(4),
        work: match args.get(1).map(String::as_str) {
            Some("scroll") => Work::Scroll,
            _ => Work::Toggle,
        },
        plain: args.get(2).is_some_and(|a| a == "plain"),
    }
}

pub fn seed(count: usize) -> Vec<Todo> {
    (0..count)
        .map(|i| Todo {
            text: format!("Task number {i}: do the thing"),
            done: i % 3 == 0,
        })
        .collect()
}

fn cpu_seconds() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    let ticks: u64 = stat
        .rsplit(')')
        .next()
        .unwrap_or("")
        .split_whitespace()
        .skip(11)
        .take(2)
        .filter_map(|n| n.parse::<u64>().ok())
        .sum();
    ticks as f64 / TICKS_PER_SECOND
}

fn memory_mib() -> f64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|l| l.split_whitespace().next()?.parse::<f64>().ok())
        .map_or(0.0, |kib| kib / 1024.0)
}

pub struct Meter {
    name: String,
    start: Instant,
    first: Option<Duration>,
    frames: u64,
    since: Option<(Instant, f64)>,
    last: Instant,
    gaps: Vec<f32>,
    done: bool,
}

impl Meter {
    pub fn new(name: String) -> Self {
        let start = Instant::now();
        Self {
            name,
            start,
            first: None,
            frames: 0,
            since: None,
            last: start,
            gaps: Vec::with_capacity(8192),
            done: false,
        }
    }

    /// How far the list should be scrolled now.
    pub fn scroll(&self) -> f32 {
        let along = self.start.elapsed().as_secs_f32() * SCROLL_SPEED % (SCROLL_SPAN * 2.0);
        SCROLL_SPAN - (along - SCROLL_SPAN).abs()
    }

    /// Call once per frame. Returns true when done, after printing the results.
    pub fn frame(&mut self) -> bool {
        // a toolkit may draw once more after being asked to close
        if self.done {
            return true;
        }
        let now = Instant::now();
        let gap = (now - self.last).as_secs_f32() * 1000.0;
        self.last = now;
        self.frames += 1;
        // the second call is the first with a frame behind it
        if self.frames == 2 {
            self.first = Some(now - self.start);
        }

        let Some((since, cpu)) = self.since else {
            if now - self.start >= WARMUP {
                self.since = Some((now, cpu_seconds()));
                self.frames = 2;
            }
            return false;
        };
        self.gaps.push(gap);
        let wall = now - since;
        if wall < MEASURE {
            return false;
        }

        let cpu = cpu_seconds() - cpu;
        let frames = self.gaps.len() as f64;
        self.gaps.sort_by(f32::total_cmp);
        println!(
            "{:<28} {:>6.1} fps  {:>7.3} cpu ms/frame  {:>5.1}% core  p99 gap {:>7.2} ms  {:>6.1} MiB  first frame {:>6.0} ms",
            self.name,
            frames / wall.as_secs_f64(),
            cpu * 1000.0 / frames,
            cpu / wall.as_secs_f64() * 100.0,
            self.gaps[self.gaps.len() * 99 / 100],
            memory_mib(),
            self.first.map_or(0.0, |d| d.as_secs_f64() * 1000.0),
        );
        self.done = true;
        true
    }
}
