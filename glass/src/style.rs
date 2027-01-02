use crate::{GlobalGlassTheme, colors};
use yoru::widgets::Widget;
use yoru_core::FrameHandle;
use yoru_core::{
    Ui,
    raw_elements::frame::{Frame, Shadow},
    utils::{Backdrop, Color, Corners, Size, Vec2},
};

/// What a piece of glass looks like.
#[derive(Clone, Copy)]
pub struct GlassStyle {
    /// Goes over what is behind, so keep it see-through.
    pub tint: Color,
    /// The light on the top and bottom edges, from 0 to 1.
    pub sheen: f32,
    /// The line around the edge.
    pub rim: Color,
    /// How wide the rim is.
    pub rim_width: f32,
    /// How round the corners are.
    pub radius: u32,
    /// The color of the shadow.
    pub shadow: Color,
    /// How far the shadow fades out.
    pub shadow_blur: f32,
    /// What the glass does to what is behind it, such as blurring and bending it.
    pub backdrop: Backdrop,
    /// The colors of the parts of a widget. `None` is the color the theme has for it.
    pub text: Option<Color>,
    /// Placeholders and names of columns.
    pub faint: Option<Color>,
    /// What is filled, on or chosen.
    pub accent: Option<Color>,
    /// What is written on the accent.
    pub on_accent: Option<Color>,
    /// Goes over glass to mark what is chosen or under the mouse.
    pub highlight: Option<Color>,
    /// The knob of a toggle or a slider.
    pub knob: Option<Color>,
    /// What a slider runs in.
    pub track: Option<Color>,
}

impl Default for GlassStyle {
    fn default() -> Self {
        let theme = GlobalGlassTheme::current();
        Self {
            tint: colors::PANEL.alpha(theme.opacity),
            sheen: theme.sheen,
            rim: colors::PANEL_RIM,
            rim_width: theme.rim_width,
            radius: 24,
            shadow: theme.shadow,
            shadow_blur: 22.0,
            backdrop: theme.backdrop,
            text: None,
            faint: None,
            accent: None,
            on_accent: None,
            highlight: None,
            knob: None,
            track: None,
        }
    }
}

impl GlassStyle {
    /// The default glass of a widget, in the colors the theme has for it.
    pub(crate) fn of(kind: Widget) -> Self {
        let opacity = GlobalGlassTheme::current().opacity;
        Self {
            tint: colors::tint(kind, 70).alpha(opacity),
            rim: colors::rim(kind),
            ..Self::default()
        }
    }

    pub(crate) fn text_or(&self, kind: Widget) -> Color {
        self.text.unwrap_or_else(|| colors::text(kind))
    }

    pub(crate) fn faint_or(&self, kind: Widget, alpha: u8) -> Color {
        self.faint.unwrap_or_else(|| colors::faint(kind, alpha))
    }

    pub(crate) fn accent_or(&self, kind: Widget) -> Color {
        self.accent.unwrap_or_else(|| colors::accent(kind))
    }

    pub(crate) fn highlight_or(&self, kind: Widget, alpha: u8) -> Color {
        self.highlight
            .map_or_else(|| colors::highlight(kind, alpha), |c| c.alpha(alpha))
    }

    pub(crate) fn knob_or(&self, kind: Widget) -> Color {
        self.knob.unwrap_or_else(|| colors::knob(kind))
    }

    pub(crate) fn track_or(&self, kind: Widget) -> Color {
        self.track.unwrap_or_else(|| colors::track(kind))
    }

    /// A frame of this glass, one layer above its parent.
    pub(crate) fn frame(&self, width: Size, height: Size) -> Frame {
        let mut frame = Frame::new(width, height, self.tint)
            // top to bottom
            .gradient(self.tint, 180.0)
            .gradient_stop(0.5, self.tint);
        frame.geometry.layer = 1;
        self.apply(&mut frame);
        frame
    }

    /// Gives a built piece of glass this look. One left without a backdrop, as inside a panel,
    /// stays without.
    pub(crate) fn restyle(&self, ui: &mut Ui, id: FrameHandle) {
        if let Some(mut frame) = id.get_mut(ui) {
            let backdrop = frame.backdrop.is_some();
            self.apply(&mut frame);
            if !backdrop {
                frame.backdrop = None;
            }
        }
    }

    /// Gives a frame made by `frame` this look.
    pub(crate) fn apply(&self, frame: &mut Frame) {
        frame.style.radius = Corners::all(self.radius as f32);
        frame.style.border = self.rim_width;
        frame.style.border_color = self.rim;
        frame.style.shadow = Some(Shadow {
            offset: Vec2::new(0.0, (self.shadow_blur / 3.0).min(8.0)),
            blur: self.shadow_blur,
            color: self.shadow,
        });
        frame.backdrop = Some(Box::new(self.backdrop));
        self.paint(frame, self.tint);
    }

    /// The tint, lit from above and a little from below.
    pub(crate) fn paint(&self, frame: &mut Frame, tint: Color) {
        frame.style.color = tint.lighten(self.sheen);
        if let Some(gradient) = &mut frame.style.gradient {
            gradient.to = tint.lighten(self.sheen * 0.5);
        }
        for (_, color) in frame.stops.iter_mut().flat_map(|stops| stops.iter_mut()) {
            *color = tint;
        }
    }
}
