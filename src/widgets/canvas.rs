use crate::{
    FrameHandle, Ui,
    raw_elements::{
        NodeId,
        frame::{CanvasTarget, Frame, Texture},
    },
    utils::{Color, Size},
};

/// A box the app draws into with wgpu.
///
/// `draw` is given a texture the size of the box in physical pixels, and records its commands on the
/// encoder it holds. They run before the window is drawn, and the result is shown in the box. It is
/// called every time the box is drawn, which is every frame the window draws because something
/// changed. To draw again with nothing else changing, call `Canvas::redraw`, or `ui.animate` for
/// motion.
///
/// ```
/// # use yoru::{widgets::Canvas, utils::Size, wgpu};
/// # fn demo(ui: &mut yoru::Ui) {
/// let canvas = Canvas::new(Size::Px(320.0), Size::Px(200.0), |target| {
///     let mut pass = target.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
///         color_attachments: &[Some(wgpu::RenderPassColorAttachment {
///             view: target.view,
///             depth_slice: None,
///             resolve_target: None,
///             ops: wgpu::Operations {
///                 load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.1, g: 0.0, b: 0.3, a: 1.0 }),
///                 store: wgpu::StoreOp::Store,
///             },
///         })],
///         ..Default::default()
///     });
///     // set a pipeline of the target's device and draw here
///     drop(pass);
/// })
/// .radius(12)
/// .build(ui);
/// Canvas::redraw(ui, canvas);
/// # }
/// ```
pub struct Canvas {
    frame: Frame,
}

impl Canvas {
    pub fn new(width: Size, height: Size, draw: impl FnMut(&mut CanvasTarget) + 'static) -> Self {
        let mut frame = Frame::new(width, height, Color::TRANSPARENT);
        frame.texture = Some(Box::new(Texture::drawn(draw)));
        Self { frame }
    }

    frame_methods!();
    rounded_methods!();

    /// Draws a built canvas again on the next frame.
    pub fn redraw(ui: &mut Ui, id: impl Into<NodeId>) {
        let id = id.into();
        ui.repaint(id);
    }

    pub fn build(self, ui: &mut Ui) -> FrameHandle {
        ui.frame(self.frame)
    }
}
