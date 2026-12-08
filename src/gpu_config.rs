use wgpu::MemoryHints;
pub use wgpu::PresentMode;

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

pub struct WgpuConfig {
    pub present_mode: PresentMode,
    pub max_frame_latency: Option<u32>,
    pub memory_usage: MemoryHint,
}

impl Default for WgpuConfig {
    fn default() -> Self {
        Self::LOW_LATENCY
    }
}

impl WgpuConfig {
    pub const LOW_LATENCY: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(1),
        memory_usage: MemoryHint::Performance,
    };

    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
        memory_usage: MemoryHint::Performance,
    };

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
