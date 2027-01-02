use crate::common::Place;
use crate::common::time;
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::__private::Motion;
use yoru::widgets::Widget;

use yoru_core::{
    FrameHandle, TaskId, Ui,
    raw_elements::frame::Frame,
    utils::{Ease, Size, Vec2},
};

use crate::GlassStyle;

const HEIGHT: f32 = 16.0;
const INSET: f32 = 3.0;
const MOVE: Duration = Duration::from_millis(350);

/// Reads and changes a built `GlassProgressBar`.
#[derive(Clone)]
pub struct GlassProgressBarHandle {
    motion: Motion,
    /// The frame of the whole widget.
    pub root: FrameHandle,
    pub(crate) fill: FrameHandle,
    width: f32,
    value: Rc<Cell<f32>>,
    task: Rc<Cell<Option<TaskId>>>,
}

impl GlassProgressBarHandle {
    /// The look of the bar, and of the fill by its `accent`.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        style.restyle(ui, self.root);
        if let Some(mut fill) = self.fill.get_mut(ui) {
            fill.style.color = style.accent_or(Widget::ProgressBar);
        }
    }

    /// How far it is, from 0 to 1.
    pub fn value(&self) -> f32 {
        self.value.get()
    }

    /// Clamped to 0..1, and the bar moves there.
    pub fn set(&self, ui: &mut Ui, value: f32) {
        let value = value.clamp(0.0, 1.0);
        self.value.set(value);
        if let Some(task) = self.task.take() {
            let _ = ui.cancel(task);
        }
        let Some(Size::Px(from)) = self.fill.get_mut(ui).map(|fill| fill.geometry.width) else {
            return;
        };
        let to = value * (self.width - 2.0 * INSET);
        let bar = self.fill;
        let task = self
            .fill
            .animate(ui, time(self.motion, MOVE), Ease::Out, move |ui, _, t| {
                if let Some(mut fill) = bar.get_mut(ui) {
                    fill.geometry.width = Size::Px(from + (to - from) * t);
                }
            });
        self.task.set(Some(task));
    }
}

/// How far something has got, from 0 to 1.
///
/// ```
/// # use yoru_glass::GlassProgressBar;
/// # fn demo(ui: &mut yoru_core::Ui) {
/// let bar = GlassProgressBar::new(240.0).build(ui);
/// bar.set(ui, 0.7);
/// # }
/// ```
pub struct GlassProgressBar {
    motion: Motion,
    width: f32,
    value: f32,
    place: Place,
    style: Option<GlassStyle>,
}

impl GlassProgressBar {
    animated_builder!();

    /// An empty bar `width` wide.
    pub fn new(width: f32) -> Self {
        Self {
            motion: Motion::default(),
            width,
            value: 0.0,
            place: Place::default(),
            style: None,
        }
    }

    style_builder!(
        /// The look of the bar under the fill.
    );

    /// How far it starts, clamped to 0..1.
    pub fn value(mut self, value: f32) -> Self {
        self.value = value.clamp(0.0, 1.0);
        self
    }

    placement_builders!();

    /// Adds the progress bar to `ui`.
    pub fn build(self, ui: &mut Ui) -> GlassProgressBarHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: (HEIGHT / 2.0) as u32,
            shadow_blur: 8.0,
            ..GlassStyle::of(Widget::ProgressBar)
        });
        let root = ui.frame(style.frame(Size::Px(self.width), Size::Px(HEIGHT)));
        self.place.apply(ui, root);
        let inner = HEIGHT - 2.0 * INSET;
        let bar = Frame::new(
            Size::Px(self.value * (self.width - 2.0 * INSET)),
            Size::Px(inner),
            style.accent_or(Widget::ProgressBar),
        )
        .radius((inner / 2.0) as u32)
        .at(Vec2::splat(INSET));
        let mut fill = root;
        root.add(ui, |ui| fill = ui.frame(bar));
        GlassProgressBarHandle {
            motion: self.motion,
            root: root,
            fill: fill,
            width: self.width,
            value: Rc::new(Cell::new(self.value)),
            task: Rc::default(),
        }
    }
}

handle_methods!(GlassProgressBarHandle);
