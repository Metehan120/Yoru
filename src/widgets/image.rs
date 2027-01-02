use std::sync::Arc;

use crate::{
    FrameHandle, Ui,
    raw_elements::{
        NodeId,
        frame::{Frame, Pixels, Texture},
    },
    utils::{Color, Fit, Size, Vec2},
};

/// RGBA pixels in a box.
///
/// ```
/// # use yoru::{widgets::Image, utils::{Fit, Size}};
/// # fn demo(ui: &mut yoru::Ui) {
/// # let pixels = std::sync::Arc::new(vec![0; 640 * 360 * 4]);
/// Image::new(pixels, 640, 360)
///     .size(Size::Px(96.0), Size::Px(96.0))
///     .fit(Fit::Cover)
///     .corners(16, 16, 0, 0)
///     .build(ui);
/// # }
/// ```
pub struct Image {
    frame: Frame,
}

impl Image {
    /// `rgba` holds four bytes per pixel, row by row. If the length does not match, nothing is shown.
    pub fn new(rgba: Arc<Vec<u8>>, width: u32, height: u32) -> Self {
        let (w, h) = (width as f32, height as f32);
        Self {
            frame: Frame::new(Size::Px(w), Size::Px(h), Color::TRANSPARENT)
                .texture(rgba, Vec2::new(w, h)),
        }
    }

    /// The size of the box, which is the image's own unless set.
    pub fn size(mut self, width: Size, height: Size) -> Self {
        self.frame.geometry.width = width;
        self.frame.geometry.height = height;
        self
    }

    /// How the image goes into a box with another shape.
    pub fn fit(self, fit: Fit) -> Self {
        self.texture(|t| t.fit = fit)
    }

    /// Shows only this part of the image, in image pixels.
    pub fn source(self, x: f32, y: f32, width: f32, height: f32) -> Self {
        self.texture(|t| t.source = Some([x, y, width, height]))
    }

    /// Multiplied with the image, so its alpha is the opacity.
    pub fn tint(self, tint: Color) -> Self {
        self.texture(|t| t.tint = tint)
    }

    /// Keeps hard pixel edges instead of smoothing when scaled.
    pub fn pixelated(self, pixelated: bool) -> Self {
        self.texture(|t| t.pixelated = pixelated)
    }

    fn texture(mut self, change: impl FnOnce(&mut Texture)) -> Self {
        if let Some(texture) = &mut self.frame.texture {
            change(texture);
        }
        self
    }

    frame_methods!();
    rounded_methods!();

    /// Replaces a built image with a texture on the GPU, which is copied without the CPU seeing the
    /// pixels. The texture comes from the device of `Ui::gpu`, is `Rgba8Unorm` or `Rgba8UnormSrgb`
    /// with `COPY_SRC`, and at least `width` by `height`. Nothing changes if it does not fit.
    ///
    /// What the texture holds when the image is next drawn is shown. To show later changes, call
    /// this again.
    ///
    /// ```
    /// # use yoru::{widgets::Image, wgpu};
    /// # fn demo(ui: &mut yoru::Ui, image: yoru::NodeId) {
    /// let Some((device, _)) = ui.gpu() else { return };
    /// let texture = device.create_texture(&yoru::wgpu::TextureDescriptor {
    ///     label: None,
    ///     size: yoru::wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
    ///     mip_level_count: 1,
    ///     sample_count: 1,
    ///     dimension: yoru::wgpu::TextureDimension::D2,
    ///     format: yoru::wgpu::TextureFormat::Rgba8UnormSrgb,
    ///     usage: yoru::wgpu::TextureUsages::RENDER_ATTACHMENT | yoru::wgpu::TextureUsages::COPY_SRC,
    ///     view_formats: &[],
    /// });
    /// Image::set_gpu_texture(ui, image, texture, 256, 256);
    /// # }
    /// ```
    pub fn set_gpu_texture(
        ui: &mut Ui,
        id: impl Into<NodeId>,
        texture: crate::wgpu::Texture,
        width: u32,
        height: u32,
    ) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            let mut next = Texture::from_gpu(texture, width, height).map(Box::new);
            if let (Some(next), Some(old)) = (&mut next, &f.texture) {
                next.fit = old.fit;
                next.source = old.source;
                next.tint = old.tint;
                next.pixelated = old.pixelated;
            }
            f.texture = next;
        }
    }

    /// `set_gpu_texture` without the copy into the atlas: the image is drawn from `texture`
    /// itself, so it may be larger than the atlas and what the texture holds when the frame is
    /// drawn is what is shown. Calling it again with the same texture only draws again, which is
    /// how to show a texture that is written to every frame, like video.
    ///
    /// The texture needs `TEXTURE_BINDING` and the format `Rgba8UnormSrgb` or `Rgba8Unorm`, which
    /// holds sRGB values. Nothing is shown otherwise. Of the images in a layer, the ones drawn in
    /// place come last.
    ///
    /// ```no_run
    /// # use yoru::{Ui, widgets::Image, NodeId};
    /// # fn demo(ui: &mut Ui, image: NodeId) {
    /// let (device, _) = ui.gpu().unwrap();
    /// let texture = device.create_texture(&yoru::wgpu::TextureDescriptor {
    ///     label: None,
    ///     size: yoru::wgpu::Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
    ///     mip_level_count: 1,
    ///     sample_count: 1,
    ///     dimension: yoru::wgpu::TextureDimension::D2,
    ///     format: yoru::wgpu::TextureFormat::Rgba8UnormSrgb,
    ///     usage: yoru::wgpu::TextureUsages::RENDER_ATTACHMENT
    ///         | yoru::wgpu::TextureUsages::TEXTURE_BINDING,
    ///     view_formats: &[],
    /// });
    /// Image::set_gpu_texture_in_place(ui, image, texture, 256, 256);
    /// # }
    /// ```
    pub fn set_gpu_texture_in_place(
        ui: &mut Ui,
        id: impl Into<NodeId>,
        texture: crate::wgpu::Texture,
        width: u32,
        height: u32,
    ) {
        let id = id.into();
        let Some(mut f) = ui.frame_mut(id) else {
            return;
        };
        if let Some(old) = &f.texture
            && let Pixels::InPlace(held) = &old.pixels
            && *held == texture
            && old.size == Vec2::new(width as f32, height as f32)
        {
            drop(f);
            ui.repaint(id);
            return;
        }
        let mut next = Texture::in_place(texture, width, height).map(Box::new);
        if let (Some(next), Some(old)) = (&mut next, &f.texture) {
            next.fit = old.fit;
            next.source = old.source;
            next.tint = old.tint;
            next.pixelated = old.pixelated;
        }
        f.texture = next;
    }

    /// Replaces the pixels of a built image, keeping how it is shown.
    pub fn set_pixels(
        ui: &mut Ui,
        id: impl Into<NodeId>,
        rgba: Arc<Vec<u8>>,
        width: u32,
        height: u32,
    ) {
        let id = id.into();
        if let Some(mut f) = ui.frame_mut(id) {
            let mut next = Texture::new(rgba, width, height).map(Box::new);
            if let (Some(next), Some(old)) = (&mut next, &f.texture) {
                next.fit = old.fit;
                next.source = old.source;
                next.tint = old.tint;
                next.pixelated = old.pixelated;
            }
            f.texture = next;
        }
    }

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}
