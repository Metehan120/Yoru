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
/// // two image pages (128 MiB) are taken at launch and kept
/// let config = WgpuConfig::NO_BLOCKING
///     .with_memory(MemoryHint::Efficiency)
///     .with_image_pages(2);
/// let app = App::new().with_wgpu_config(config);
/// ```
pub struct WgpuConfig {
    /// How a finished frame reaches the screen.
    pub present_mode: PresentMode,
    /// How many frames can be queued ahead, `None` for the default of wgpu.
    pub max_frame_latency: Option<u32>,
    pub memory_usage: MemoryHint,
    /// Image pages (4096 × 4096, 64 MiB each) made at launch and kept for good, `0` for none.
    /// More are made and freed as images need them, so this is only for apps that want the
    /// memory taken up front, to load without a stall and to know what they use.
    pub image_pages: u32,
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
        image_pages: 0,
    };

    /// Vsync with two frames queued: smoother under load, a frame later on screen.
    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
        memory_usage: MemoryHint::Performance,
        image_pages: 0,
    };

    /// Mailbox: draws without waiting for the display, which shows the newest frame.
    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::Mailbox,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
        image_pages: 0,
    };

    pub const fn with_image_pages(mut self, pages: u32) -> Self {
        self.image_pages = pages;
        self
    }

    pub const fn with_memory(mut self, hint: MemoryHint) -> Self {
        self.memory_usage = hint;
        self
    }
}
