pub use wgpu::PresentMode;

pub struct WgpuConfig {
    pub preffered_preset_mode: PresentMode,
    pub desired_maximum_lattency: Option<u32>,
}

impl Default for WgpuConfig {
    fn default() -> Self {
        Self {
            preffered_preset_mode: PresentMode::Mailbox,
            desired_maximum_lattency: Some(1),
        }
    }
}

impl WgpuConfig {
    pub const LOW_LATENCY: WgpuConfig = WgpuConfig {
        preffered_preset_mode: PresentMode::AutoVsync,
        desired_maximum_lattency: Some(1),
    };

    pub const HIGH_THROUGHPUT: WgpuConfig = WgpuConfig {
        preffered_preset_mode: PresentMode::AutoVsync,
        desired_maximum_lattency: Some(2),
    };

    pub const NO_BLOCKING: WgpuConfig = WgpuConfig {
        preffered_preset_mode: PresentMode::Mailbox,
        desired_maximum_lattency: Some(1),
    };
}
