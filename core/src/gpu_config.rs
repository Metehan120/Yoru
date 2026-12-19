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

/// The room images share on the GPU: one square texture of 4 bytes a pixel, made with the first
/// image. A side of 4096 is 64 MiB, and 8192 is 256 MiB. What the GPU allows (often 8192 or 16384)
/// and 256 are the limits of a side.
///
/// ```no_run
/// # use yoru::{App, ImageAtlas, WgpuConfig};
/// // 1024 pixels to start, 8192 at most: an app of icons stays small, a gallery can grow
/// let growing = ImageAtlas::Growing { start: 1024, max: 8192 };
/// let app = App::new().with_wgpu_config(WgpuConfig::default().with_image_atlas(growing));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageAtlas {
    /// This many pixels on a side, for good. An image that does not fit is not loaded, so the
    /// memory is known up front.
    Fixed(u32),
    /// `start` pixels on a side, doubled whenever an image does not fit, up to `max`. The images
    /// are packed again in the bigger texture, so they can move. It does not shrink while images are loaded, only back to `start`
    /// when none are, see `Ui::shrink_memory`.
    Growing { start: u32, max: u32 },
}

impl ImageAtlas {
    /// The smallest side.
    const MIN: u32 = 256;

    /// Starts at 4096 (64 MiB) and grows to 8192 (256 MiB) if the GPU allows.
    pub const DEFAULT: Self = Self::Growing {
        start: 4096,
        max: 8192,
    };

    /// The side to start at and the side to stop at, within what the GPU allows.
    pub(crate) fn resolve(self, limit: u32) -> (u32, u32) {
        let limit = limit.max(Self::MIN);
        match self {
            Self::Fixed(side) => {
                let side = side.clamp(Self::MIN, limit);
                (side, side)
            }
            Self::Growing { start, max } => {
                let max = max.clamp(Self::MIN, limit);
                (start.clamp(Self::MIN, max), max)
            }
        }
    }
}

impl Default for ImageAtlas {
    fn default() -> Self {
        Self::DEFAULT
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
    /// The room for images, see [`ImageAtlas`].
    pub image_atlas: ImageAtlas,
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
        image_atlas: ImageAtlas::DEFAULT,
    };

    /// Vsync with two frames queued: smoother under load, a frame later on screen.
    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
        memory_usage: MemoryHint::Performance,
        image_atlas: ImageAtlas::DEFAULT,
    };

    /// Mailbox: draws without waiting for the display, which shows the newest frame.
    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::Mailbox,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
        image_atlas: ImageAtlas::DEFAULT,
    };

    pub const fn with_memory(mut self, hint: MemoryHint) -> Self {
        self.memory_usage = hint;
        self
    }

    pub const fn with_image_atlas(mut self, atlas: ImageAtlas) -> Self {
        self.image_atlas = atlas;
        self
    }
}
