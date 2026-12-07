pub use wgpu::PresentMode;

pub struct WgpuConfig {
    pub present_mode: PresentMode,
    pub max_frame_latency: Option<u32>,
}

impl Default for WgpuConfig {
    fn default() -> Self {
        Self {
            present_mode: PresentMode::Mailbox,
            max_frame_latency: Some(1),
        }
    }
}

impl WgpuConfig {
    pub const LOW_LATENCY: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(1),
    };

    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::AutoVsync,
        max_frame_latency: Some(2),
    };

    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        present_mode: PresentMode::Mailbox,
        max_frame_latency: Some(1),
    };
}
