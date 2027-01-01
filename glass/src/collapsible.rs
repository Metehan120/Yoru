use crate::colors;
use crate::common::{Callback, Place};
use std::{cell::Cell, rc::Rc, time::Duration};
use yoru::widgets::Widget;

use yoru_core::{
    NodeId, TaskId, Ui,
    layout::StackLayout,
    raw_elements::frame::Frame,
    utils::{Color, Cursor, Direction, Ease, Size, Vec2},
};

use crate::{GlassStyle, panel::flatten, popup};

const HEADER: f32 = 40.0;
const SLIDE: Duration = Duration::from_millis(220);

/// Opens and closes a built `GlassCollapsible`.
#[derive(Clone)]
pub struct GlassCollapsibleHandle {
    pub root: NodeId,
    /// The title row, which opens and closes it.
    pub header: NodeId,
    body: NodeId,
    arrow: NodeId,
    open: Rc<Cell<bool>>,
    height: f32,
    /// How much of the content shows, from 0 to 1.
    shown: Rc<Cell<f32>>,
    tasks: Rc<Cell<Option<(TaskId, TaskId)>>>,
    on_change: Callback<bool>,
}

impl GlassCollapsibleHandle {
    /// The look of the surface.
    pub fn set_style(&self, ui: &mut Ui, style: GlassStyle) {
        style.restyle(ui, self.root);
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    pub fn set_on_change(&self, f: impl FnMut(&mut Ui, bool) + 'static) {
        self.on_change.set(f);
    }

    /// Opens or shuts it, and calls `on_change`, as a click on the header does.
    pub fn toggle(&self, ui: &mut Ui) {
        let open = !self.is_open();
        self.set_open(ui, open);
        self.on_change.call(ui, open);
    }

    /// The title.
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(&label) = ui.children(self.header).get(1)
            && let Some(mut label) = ui.text_mut(label)
        {
            label.text = text.to_string().into();
        }
    }

    /// Does not call `on_change`.
    pub fn set_open(&self, ui: &mut Ui, open: bool) {
        if self.open.replace(open) == open {
            return;
        }
        if let Some((slide, hide)) = self.tasks.take() {
            ui.cancel(slide);
            ui.cancel(hide);
        }
        if let Some(mut body) = ui.frame_mut(self.body) {
            body.visible = true;
        }
        let (from, to) = (self.shown.get(), if open { 1.0 } else { 0.0 });
        let section = self.clone();
        let slide = ui.animate(self.body, SLIDE, Ease::Out, move |ui, _, t| {
            section.place(ui, from + (to - from) * t);
        });
        let (body, open) = (self.body, self.open.clone());
        // or what cannot be seen would keep the focus
        let hide = ui.timeout(SLIDE, move |ui| {
            if !open.get()
                && let Some(mut body) = ui.frame_mut(body)
            {
                body.visible = false;
            }
        });
        self.tasks.set(Some((slide, hide)));
    }

    fn place(&self, ui: &mut Ui, shown: f32) {
        self.shown.set(shown);
        if let Some(mut body) = ui.frame_mut(self.body) {
            body.geometry.height = Size::Px(self.height * shown);
        }
        // the arrow turns from the side to down
        if let Some(mut arrow) = ui.frame_mut(self.arrow) {
            arrow.geometry.rotation = 90.0 * (shown - 1.0);
        }
    }
}

/// A glass section whose content shows or hides with a click on its title. It is as high as what
/// it shows.
///
/// ```
/// # use yoru_glass::{GlassCheckbox, GlassCollapsible};
/// # fn demo(ui: &mut yoru_core::Ui) {
/// GlassCollapsible::new("Advanced", 240.0, 80.0).build(ui, |ui| {
///     GlassCheckbox::new("Verbose", 160.0).at((16.0, 8.0)).build(ui);
/// });
/// # }
/// ```
pub struct GlassCollapsible {
    title: String,
    width: f32,
    height: f32,
    place: Place,
    style: Option<GlassStyle>,
    open: bool,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl GlassCollapsible {
    /// `height` is of the content.
    pub fn new(title: impl Into<String>, width: f32, height: f32) -> Self {
        Self {
            title: title.into(),
            width,
            height,
            place: Place::default(),
            style: None,
            open: false,
            on_change: None,
        }
    }

    style_builder!(
        /// The look of the surface.
    );

    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    placement_builders!();

    /// Called when the user opens or shuts it.
    pub fn on_change(mut self, f: impl FnMut(&mut Ui, bool) + 'static) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> GlassCollapsibleHandle {
        let style = self.style.unwrap_or_else(|| GlassStyle {
            radius: 16,
            ..GlassStyle::of(Widget::Collapsible)
        });
        let surface = style.frame(Size::Px(self.width), Size::Auto);
        let root = ui.frame(surface);
        crate::colors::ringed(ui, root);
        self.place.apply(ui, root);
        let (mut header, mut body, mut arrow) = (root, root, root);
        ui.child_of(root, |ui| {
            ui.stack(
                StackLayout::vertical(Size::Px(self.width), Size::Auto),
                |ui| {
                    let mut title =
                        Frame::new(Size::Px(self.width), Size::Px(HEADER), Color::TRANSPARENT);
                    title.cursor = Some(Cursor::Click);
                    header = ui.frame(title);
                    ui.child_of(header, |ui| {
                        arrow = ui.frame(
                            Frame::new(
                                Size::Px(9.0),
                                Size::Px(9.0),
                                colors::text(Widget::Collapsible),
                            )
                            .triangle(Direction::Down)
                            .at(Vec2::new(16.0, (HEADER - 9.0) / 2.0)),
                        );
                        let mut label = popup::label(
                            Widget::Collapsible,
                            self.title,
                            self.width - 48.0,
                            HEADER,
                        );
                        label.geometry.offset = Vec2::new(34.0, label.geometry.offset.y());
                        ui.text(label);
                    });
                    let cut = Frame::new(
                        Size::Px(self.width),
                        Size::Px(self.height),
                        Color::TRANSPARENT,
                    );
                    // the content stays where it is, and is cut off as this gets shorter
                    body = ui.frame(cut.clip(true));
                    ui.child_of(body, content);
                },
            );
        });
        flatten(ui, root);

        let handle = GlassCollapsibleHandle {
            root,
            header,
            body,
            arrow,
            open: Rc::new(Cell::new(self.open)),
            height: self.height,
            shown: Rc::default(),
            tasks: Rc::default(),
            on_change: Callback::new(self.on_change),
        };
        handle.place(ui, if self.open { 1.0 } else { 0.0 });
        if let Some(mut body) = ui.frame_mut(body) {
            body.visible = self.open;
        }
        let inner = handle.clone();
        if let Some(mut title) = ui.frame_mut(header) {
            title.set_on_click(move |ui, _| inner.toggle(ui));
        }
        handle
    }
}

handle_methods!(GlassCollapsibleHandle);
