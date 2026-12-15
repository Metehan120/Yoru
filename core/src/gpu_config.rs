use wgpu::MemoryHints;
pub use wgpu::PresentMode;

/// What the GPU allocator favors.
pub enum MemoryHint {
    Performance,
    Efficiency,
}

impl MemoryHint {
    pub(crate) const fn get(&self) -> MemoryHints {
        match self {
            Self::Performance => MemoryHints::Performance,
            Self::Efficiency => MemoryHints::MemoryUsage,
        }
    }
}

/// How frames are presented.
///
/// ```no_run
/// # use yoru::{App, MemoryHint, WgpuConfig};
/// let config = WgpuConfig::NO_BLOCKING.with_memory(MemoryHint::Efficiency);
/// let app = App::new().with_wgpu_config(config);
/// ```
pub struct WgpuConfig {
    /// How a finished frame reaches the screen.
    pub present_mode: PresentMode,
    /// How many frames can be queued ahead, `None` for the default of wgpu.
    pub max_frame_latency: Option<u32>,
    pub memory_usage: MemoryHint,
}

impl Default for WgpuConfig {
    fn default() -> Self {
        Self::LOW_LATENCY
    }
}

impl WgpuConfig {
    /// Vsync with one frame queued. The default.
    pub const LOW_LATENCY: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
    };

    /// Vsync with two frames queued: smoother under load, a frame later on screen.
    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
        memory_usage: MemoryHint::Performance,
    };

    /// Mailbox: draws without waiting for the display, which shows the newest frame.
    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::Mailbox,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
    };

    pub const fn with_memory(mut self, hint: MemoryHint) -> Self {
        self.memory_usage = hint;
        self
    }
}
