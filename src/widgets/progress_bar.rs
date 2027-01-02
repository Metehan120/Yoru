use std::{cell::Cell, rc::Rc, time::Duration};

use crate::widgets::motion::{Motion, POP};
use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, Ui,
    input::MouseEvent,
    raw_elements::MouseHandler,
    raw_elements::{NodeId, frame::Frame},
    utils::{Backdrop, Color, Ease, Size, Vec2},
    widgets::common::glass,
};

/// Colors and sizes of a `ProgressBar`. No `radius` makes the ends round.
#[derive(Clone, Copy)]
pub struct ProgressBarStyle {
    pub track: Color,
    pub fill: Color,
    pub fill_gradient: Option<Color>,
    pub height: f32,
    pub radius: Option<u32>,
}

impl Default for ProgressBarStyle {
    fn default() -> Self {
        Self {
            track: WidgetColor::Track.of(Widget::ProgressBar, Color::hex(0x23262F)),
            fill: Widget::ProgressBar.accent(),
            fill_gradient: None,
            height: 8.0,
            radius: None,
        }
    }
}

/// How much of the track the moving part of an indeterminate bar takes, and the time it needs to
/// get across.
const RUNNER: f32 = 0.35;
const CROSSING: Duration = Duration::from_millis(1300);

/// Shared with `yoru-glass`, not API.
///
/// Lets `fill` run across a track that is `width` wide and starts at `at`, over and over while it
/// is shown. It ends for good once something else has moved or sized the fill.
pub fn run_across(ui: &mut Ui, fill: FrameHandle, at: Vec2, width: f32) {
    let place = move |t: f32| {
        let long = width * RUNNER;
        let start = (width + long) * t - long;
        let end = (start + long).min(width);
        // not where a bar at 0 is, even while there is nothing of it to see
        let from = if end > 0.0 { start.max(0.0) } else { start };
        (
            at + Vec2::new(from, 0.0),
            Size::Px((end - from.max(0.0)).max(0.0)),
        )
    };
    let last = Rc::new(Cell::new(place(0.0)));
    let put = move |ui: &mut Ui, now: (Vec2, Size)| {
        if let Some(mut fill) = fill.get_mut(ui) {
            (fill.geometry.offset, fill.geometry.width) = now;
        }
    };
    put(ui, last.get());
    let kept = last.clone();
    let untouched = move |ui: &mut Ui| {
        fill.get_mut(ui)
            .is_some_and(|fill| (fill.geometry.offset, fill.geometry.width) == kept.get())
    };

    // as in `Spinner`: an update runs after the animations of its frame
    let crossing = Rc::new(Cell::new(false));
    let hook = Rc::new(Cell::new(None));
    let own = hook.clone();
    let id = fill.on_update(ui, move |ui, fill| {
        if crossing.get() {
            return;
        }
        if !untouched(ui) {
            if let Some(id) = own.take() {
                ui.remove_on_update(id);
            }
            return;
        }
        if !fill.is_shown(ui) {
            return;
        }
        crossing.set(true);
        let (crossing, untouched, last) = (crossing.clone(), untouched.clone(), last.clone());
        fill.animate(ui, CROSSING, Ease::Linear, move |ui, _, t| {
            crossing.set(t < 1.0);
            if untouched(ui) {
                last.set(place(t));
                put(ui, place(t));
            }
        });
    });
    hook.set(id);
}

/// Moves a built `ProgressBar`.
#[derive(Clone, Copy)]
pub struct ProgressHandle {
    motion: Motion,
    pub bar: FrameHandle,
    fill: FrameHandle,
    width: f32,
}

impl ProgressHandle {
    pub fn set_style(&self, ui: &mut Ui, style: ProgressBarStyle) {
        let look = |color: Color, to: Option<Color>| {
            let mut frame = Frame::new(Size::Px(0.0), Size::Px(0.0), color);
            if let Some(to) = to {
                frame = frame.gradient(to, 90.0);
            }
            match style.radius {
                Some(radius) => frame.radius(radius).style,
                None => frame.circle().style,
            }
        };
        for (id, look) in [
            (self.bar, look(style.track, None)),
            (self.fill, look(style.fill, style.fill_gradient)),
        ] {
            if let Some(mut frame) = id.get_mut(ui) {
                frame.style = look;
                frame.geometry.height = Size::Px(style.height);
            }
        }
    }

    /// For work that cannot tell how far it is: a part of the bar runs across it, until the next
    /// `set`. Frames are drawn as long as it does and is shown.
    pub fn set_indeterminate(&self, ui: &mut Ui) {
        run_across(ui, self.fill, Vec2::ZERO, self.width);
    }

    /// From 0 (empty) to 1 (full).
    pub fn set(&self, ui: &mut Ui, value: f32) {
        let to = value.clamp(0.0, 1.0) * self.width;
        let Some(mut f) = self.fill.get_mut(ui) else {
            return;
        };
        let from = match f.geometry.width {
            Size::Px(width) => width,
            _ => to,
        };
        f.geometry.width = Size::Px(to);
        f.geometry.offset = Vec2::ZERO;
        let Some(time) = self.motion.time(POP) else {
            return;
        };
        self.fill.animate(ui, time, Ease::Out, move |ui, fill, t| {
            if let Some(geometry) = fill.get_geometry(ui) {
                geometry.width = Size::Px(from + (to - from) * t);
            }
        });
    }
}

/// A track filled from the left. It takes no input unless given `on_mouse`.
///
/// The value goes from 0 to 1:
///
/// ```
/// # use yoru::{widgets::ProgressBar};
/// # fn demo(ui: &mut yoru::Ui) {
/// let bar = ProgressBar::new(240.0).value(0.25).build(ui);
/// bar.set(ui, 0.75);
/// # }
/// ```
pub struct ProgressBar {
    motion: Motion,
    width: f32,
    value: f32,
    indeterminate: bool,
    at: Vec2,
    visible: bool,
    on_mouse: Option<MouseHandler>,
    style: ProgressBarStyle,
    backdrop: Option<Backdrop>,
}

impl ProgressBar {
    pub fn new(width: f32) -> Self {
        Self {
            width,
            value: 0.0,
            indeterminate: false,
            motion: Motion::default(),
            at: Vec2::ZERO,
            visible: true,
            on_mouse: None,
            style: ProgressBarStyle::default(),
            backdrop: None,
        }
    }

    /// From 0 (empty) to 1 (full).
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    /// Starts as `ProgressHandle::set_indeterminate` makes it, for a loading line:
    ///
    /// ```
    /// # use yoru::widgets::ProgressBar;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let bar = ProgressBar::new(240.0).indeterminate(true).build(ui);
    /// // once it is known how far it is
    /// bar.set(ui, 0.25);
    /// # }
    /// ```
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    pub fn at(mut self, offset: impl Into<Vec2>) -> Self {
        self.at = offset.into();
        self
    }

    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// ```
    /// # use yoru::{widgets::ProgressBar, input::MouseKind};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ProgressBar::new(240.0)
    ///     .on_mouse(|_, _, event| {
    ///         if let MouseKind::Press(_) = event.kind {
    ///             println!("seek to {}", event.local.x() / event.size.x());
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn on_mouse<F>(mut self, f: F) -> Self
    where
        F: FnMut(&mut Ui, NodeId, &MouseEvent) + 'static,
    {
        self.on_mouse = Some(Box::new(f));
        self
    }

    animated_builder!(motion);

    backdrop_builder!("the track", backdrop);

    pub fn style(mut self, style: ProgressBarStyle) -> Self {
        self.style = style;
        self
    }

    pub fn build(self, ui: &mut Ui) -> ProgressHandle {
        let ProgressBar {
            width,
            value,
            indeterminate,
            at,
            visible,
            style,
            backdrop,
            on_mouse,
            motion,
        } = self;

        let rounded = |frame: Frame| match style.radius {
            Some(radius) => frame.radius(radius),
            None => frame.circle(),
        };

        let track = rounded(
            Frame::new(Size::Px(width), Size::Px(style.height), style.track)
                .visible(visible)
                .at(at),
        );
        let bar = ui.frame(glass(track, backdrop));

        if on_mouse.is_some()
            && let Some(mut frame) = bar.get_mut(ui)
        {
            frame.handlers.get_or_insert_default().input.mouse = on_mouse;
        }

        let mut fill = None;
        bar.add(ui, |ui| {
            let mut frame = Frame::new(Size::Px(value * width), Size::Px(style.height), style.fill);
            if let Some(to) = style.fill_gradient {
                frame = frame.gradient(to, 90.0);
            }
            fill = Some(ui.frame(rounded(frame)));
        });

        let handle = ProgressHandle {
            bar,
            fill: fill.expect("child_of runs its closure"),
            width,
            motion,
        };
        if indeterminate {
            handle.set_indeterminate(ui);
        }
        handle
    }
}
