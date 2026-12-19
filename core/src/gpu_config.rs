use std::time::Duration;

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

/// How the memory of images on the GPU is managed. Images are packed into square textures called
/// pages. A page is made when no page has room for an image, and freed once it has been empty for
/// `keep`. An image too big for a page gets a page of its own size.
///
/// Sides are limited by what the GPU allows, and a page takes `side × side × 4` bytes (4096 is
/// 64 MiB).
///
/// ```no_run
/// # use std::time::Duration;
/// # use yoru::{App, ImageMemory, WgpuConfig};
/// let memory = ImageMemory::DEFAULT
///     .with_pages(2) // 128 MiB taken at launch and never freed
///     .with_keep(Duration::from_secs(30)) // other pages go 30 seconds after they empty
///     .with_limit(1 << 30); // 1 GiB of images at most
/// let app = App::new().with_wgpu_config(WgpuConfig::default().with_image_memory(memory));
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ImageMemory {
    /// The side of a page. 4096 by default.
    pub page: u32,
    /// The longest side of an image with its border, and of a page of its own. 8192 by default.
    pub largest: u32,
    /// How long a page stays once its last image is gone. 5 seconds by default.
    pub keep: Duration,
    /// Pages made at launch and kept for good, even when empty. 0 by default.
    pub pages: u32,
    /// The most bytes all pages can take together, `None` for as much as the GPU gives. An image
    /// that would need a page past it is not loaded. Reserved pages are not held back by it.
    pub limit: Option<u64>,
}

impl ImageMemory {
    pub const DEFAULT: Self = Self {
        page: 4096,
        largest: 8192,
        keep: Duration::from_secs(5),
        pages: 0,
        limit: None,
    };

    pub const fn with_page(mut self, side: u32) -> Self {
        self.page = side;
        self
    }

    pub const fn with_largest(mut self, side: u32) -> Self {
        self.largest = side;
        self
    }

    pub const fn with_keep(mut self, keep: Duration) -> Self {
        self.keep = keep;
        self
    }

    pub const fn with_pages(mut self, pages: u32) -> Self {
        self.pages = pages;
        self
    }

    pub const fn with_limit(mut self, bytes: u64) -> Self {
        self.limit = Some(bytes);
        self
    }
}

impl Default for ImageMemory {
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
    /// How image memory is managed, see [`ImageMemory`].
    pub image_memory: ImageMemory,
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
        image_memory: ImageMemory::DEFAULT,
    };

    /// Vsync with two frames queued: smoother under load, a frame later on screen.
    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
        memory_usage: MemoryHint::Performance,
        image_memory: ImageMemory::DEFAULT,
    };

    /// Mailbox: draws without waiting for the display, which shows the newest frame.
    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::Mailbox,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
        image_memory: ImageMemory::DEFAULT,
    };

    pub const fn with_image_memory(mut self, memory: ImageMemory) -> Self {
        self.image_memory = memory;
        self
    }

    pub const fn with_memory(mut self, hint: MemoryHint) -> Self {
        self.memory_usage = hint;
        self
    }
}
