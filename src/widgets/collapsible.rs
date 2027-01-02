use crate::StackHandle;
use crate::widgets::motion::Motion;
use std::{cell::Cell, rc::Rc};

use crate::widgets::theme::{Widget, WidgetColor};
use crate::{
    FrameHandle, TextHandle, Ui,
    layout::{Padding, StackLayout},
    raw_elements::{frame::Frame, text},
    utils::{Backdrop, Color, Cursor, Direction, Font, Shape, Size, Vec2},
    widgets::common::{Callback, LINE_HEIGHT, glass, line_height},
};

const PADDING: f32 = 12.0;
const CHEVRON: f32 = 10.0;

/// Colors and sizes of a `Collapsible`.
#[derive(Clone, Copy)]
pub struct CollapsibleStyle {
    pub header: Color,
    pub hover: Color,
    pub text: Color,
    pub chevron: Color,
    pub radius: u32,
    pub font_size: f32,
    pub font: Font,
    /// The height of the header.
    pub height: f32,
    /// Between the elements of the content.
    pub gap: f32,
    /// Around the content.
    pub padding: Padding,
}

impl Default for CollapsibleStyle {
    fn default() -> Self {
        Self {
            header: WidgetColor::Surface.of(Widget::Collapsible, Color::hex(0x22242C)),
            hover: WidgetColor::SurfaceHover.of(Widget::Collapsible, Color::hex(0x2E313B)),
            text: Widget::Collapsible.text(),
            chevron: WidgetColor::Faint.of(Widget::Collapsible, Color::hex(0x9A9DAA)),
            radius: 8,
            font_size: 15.0,
            font: Font::Default,
            height: 36.0,
            gap: 8.0,
            padding: Padding::all(12.0),
        }
    }
}

/// Opens and closes a built `Collapsible`.
#[derive(Clone)]
pub struct CollapsibleHandle {
    motion: Motion,
    pub root: FrameHandle,
    pub header: FrameHandle,
    /// The column that holds the content.
    pub body: StackHandle,
    label: TextHandle,
    chevron: FrameHandle,
    open: Rc<Cell<bool>>,
    on_change: Callback<bool>,
}

handle_methods!(CollapsibleHandle);

impl CollapsibleHandle {
    pub fn set_style(&self, ui: &mut Ui, style: CollapsibleStyle) {
        if let Some(mut frame) = self.header.get_mut(ui) {
            frame.geometry.height = Size::Px(style.height);
            frame.style.color = style.header;
            frame.style.radius = yoru_core::utils::Corners::all(style.radius as f32);
            self.motion
                .hover(&mut frame, self.header, style.header, style.hover);
        }
        if let Some(mut body) = ui.stack_mut(self.body) {
            body.gap = style.gap;
            body.padding = style.padding;
        }
        if let Some(mut chevron) = self.chevron.get_mut(ui) {
            chevron.style.color = style.chevron;
            chevron.geometry.offset = Vec2::new(PADDING, (style.height - CHEVRON) / 2.0);
        }
        if let Some(mut label) = self.label.get_mut(ui) {
            let line = line_height(style.font_size);
            label.style.color = style.text;
            label.style.font_size = style.font_size;
            label.style.font = style.font;
            label.geometry.height = Size::Px(line);
            label.geometry.offset = Vec2::new(2.0 * PADDING + CHEVRON, (style.height - line) / 2.0);
        }
    }

    pub fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Does not call `on_change`.
    pub fn set_open(&self, ui: &mut Ui, open: bool) {
        self.open.set(open);
        if let Some(mut element) = self.body.get_mut(ui) {
            element.visible = open;
        }
        if open {
            self.motion
                .slide(ui, self.body, Vec2::ZERO, Vec2::new(0.0, -8.0));
        }
        if let Some(mut chevron) = self.chevron.get_mut(ui) {
            chevron.style.shape = Shape::Triangle(direction(open));
        }
    }

    /// Opens it if it is closed, and closes it if it is open. Does not call `on_change`.
    pub fn toggle(&self, ui: &mut Ui) {
        self.set_open(ui, !self.is_open());
    }

    /// Changes the title.
    pub fn set_text(&self, ui: &mut Ui, text: &str) {
        if let Some(mut element) = self.label.get_mut(ui) {
            element.text = text.to_string().into();
        }
    }

    /// Replaces the handler, see `Collapsible::on_change`.
    pub fn set_on_change<F: FnMut(&mut Ui, bool) + 'static>(&self, mut f: F) {
        self.on_change.set(move |ui, &open| f(ui, open));
    }
}

fn direction(open: bool) -> Direction {
    if open {
        Direction::Down
    } else {
        Direction::Right
    }
}

/// A header that shows and hides the content under it when it is clicked. The content is built
/// once and keeps its state while it is hidden. In a column, what is below moves to make room.
///
/// ```
/// # use yoru::{utils::Size, widgets::{Collapsible, Text}};
/// # fn demo(ui: &mut yoru::Ui) {
/// let advanced = Collapsible::new("Advanced", Size::Px(320.0)).build(ui, |ui| {
///     Text::new("Here be dragons").build(ui);
/// });
/// advanced.set_open(ui, true);
/// # }
/// ```
pub struct Collapsible {
    motion: Motion,
    title: String,
    width: Size,
    open: bool,
    at: Vec2,
    visible: bool,
    style: CollapsibleStyle,
    backdrop: Option<Backdrop>,
    on_change: Option<Box<dyn FnMut(&mut Ui, bool)>>,
}

impl Collapsible {
    /// It is as high as its header, and its content while it is open.
    pub fn new(title: impl Into<String>, width: Size) -> Self {
        Self {
            title: title.into(),
            width,
            open: false,
            motion: Motion::default(),
            at: Vec2::ZERO,
            visible: true,
            style: CollapsibleStyle::default(),
            backdrop: None,
            on_change: None,
        }
    }

    /// Open from the start. It is closed unless this is set.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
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

    animated_builder!(motion);

    backdrop_builder!("the header", backdrop);

    pub fn style(mut self, style: CollapsibleStyle) -> Self {
        self.style = style;
        self
    }

    /// Called when the user opens or closes it.
    ///
    /// ```
    /// # use yoru::{utils::Size, widgets::Collapsible};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Collapsible::new("Details", Size::Fill)
    ///     .on_change(|_, open| println!("open: {open}"))
    ///     .build(ui, |_| {});
    /// # }
    /// ```
    pub fn on_change<F: FnMut(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_change = Some(Box::new(f));
        self
    }

    /// `content` adds what is shown and hidden, one under the other.
    pub fn build(self, ui: &mut Ui, content: impl FnOnce(&mut Ui)) -> CollapsibleHandle {
        let style = self.style;
        let root = ui.frame(
            Frame::new(self.width, Size::Auto, Color::TRANSPARENT)
                .at(self.at)
                .visible(self.visible),
        );

        let mut parts = None;
        root.add(ui, |ui| {
            ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |ui| {
                let mut frame = Frame::new(Size::Fill, Size::Px(style.height), style.header)
                    .radius(style.radius);
                frame.cursor = Some(Cursor::Click);
                let header = ui.frame(glass(frame, self.backdrop));
                if let Some(mut frame) = header.get_mut(ui) {
                    self.motion
                        .hover(&mut frame, header, style.header, style.hover);
                }
                let body = ui.stack(
                    StackLayout::vertical(Size::Fill, Size::Auto)
                        .gap(style.gap)
                        .padding(style.padding)
                        .visible(self.open),
                    content,
                );
                parts = Some((header, body));
            });
        });

        let (header, body) = parts.expect("child_of runs its closure");

        let mut parts = None;
        header.add(ui, |ui| {
            let chevron = ui.frame(
                Frame::new(Size::Px(CHEVRON), Size::Px(CHEVRON), style.chevron)
                    .at(Vec2::new(PADDING, (style.height - CHEVRON) / 2.0))
                    .triangle(direction(self.open)),
            );
            let line = line_height(style.font_size);
            let label = ui.text(
                text::RawText::new(
                    self.title,
                    Size::Fill,
                    Size::Px(line),
                    style.font_size,
                    style.text,
                )
                .font(style.font)
                .line_height(LINE_HEIGHT)
                .at(Vec2::new(
                    2.0 * PADDING + CHEVRON,
                    (style.height - line) / 2.0,
                )),
            );
            parts = Some((label, chevron));
        });
        let (label, chevron) = parts.expect("child_of runs its closure");

        let handle = CollapsibleHandle {
            root: root,
            header,
            body,
            label,
            chevron,
            motion: self.motion,
            open: Rc::new(Cell::new(self.open)),
            on_change: Callback::default(),
        };
        if let Some(mut f) = self.on_change {
            handle.on_change.set(move |ui, &open| f(ui, open));
        }

        let inner = handle.clone();
        if let Some(mut element) = header.get_mut(ui) {
            element.set_on_click(move |ui, _| {
                inner.toggle(ui);
                inner.on_change.call(ui, &inner.is_open());
            });
        }
        handle
    }
}
