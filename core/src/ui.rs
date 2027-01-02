//! `Ui`, the only way to read or change a window's tree. Handlers get one, and so does `App::setup`.

use crate::UiError;
use crate::{
    Theme,
    app::Mailbox,
    dnd::DragOut,
    input::MouseButton,
    raw_elements::ElementKind,
    shared::Shareds,
    states::{SharedState, State, StateId},
    utils::{Color, ColorId},
};
use std::{
    cell::{RefCell, UnsafeCell},
    ops::{Deref, DerefMut},
    rc::Rc,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[cfg(feature = "profile")]
pub use crate::renderer::profile::Recording;
pub use crate::renderer::{hooks::HookId, input::EventId, tasks::TaskId};

use crate::{
    FrameHandle, GridHandle, StackHandle, TextHandle,
    mutable::{ElementMut, FrameMut, GridMut, StackMut, TextMut},
    raw_elements::{
        DropEvent, Element, FileDrop, MouseEvent, NodeId,
        events::Interest,
        frame::Frame,
        layout::{GridLayout, StackLayout},
        text::RawText,
    },
    renderer::{draw::scroll_for, input::Dragging, render_tree::RenderTree},
    utils::{Area, Cursor, Ease, Font, TextAlign, TextLayout, Vec2},
    window::{Request, WindowId, WindowOptions},
};

/// A window's tree behind an `UnsafeCell`, so that `frame_mut` and the like can hand out an element
/// together with its tree. See `mutable` for what keeps that sound.
pub(crate) struct TreeCell<'a>(&'a UnsafeCell<RenderTree>);

impl<'a> TreeCell<'a> {
    pub fn new(tree: &'a mut RenderTree) -> Self {
        Self(UnsafeCell::from_mut(tree))
    }

    pub fn get_mut(&self) -> *mut RenderTree {
        self.0.get()
    }

    pub fn reborrow(&self) -> TreeCell<'_> {
        TreeCell(self.0)
    }
}

impl Deref for TreeCell<'_> {
    type Target = RenderTree;

    fn deref(&self) -> &RenderTree {
        unsafe { &*self.0.get() }
    }
}

impl DerefMut for TreeCell<'_> {
    fn deref_mut(&mut self) -> &mut RenderTree {
        unsafe { &mut *self.0.get() }
    }
}

/// The tree of one window, and everything that can be done with it. `App::setup` and every handler
/// get one.
///
/// Elements are added under the current parent: the window itself at first, or the node whose
/// children are being built. They are named by `NodeId`, and stay until removed. Changing one through
/// `frame_mut` and the like marks it, and the next frame shows it. Methods given the id of a removed
/// node do nothing, and say so where they return something.
pub struct Ui<'a> {
    pub(crate) tree: TreeCell<'a>,
    pub(crate) parent: Option<NodeId>,
}

impl Ui<'_> {
    /// Adds a frame under the current parent, drawn above it.
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let card = ui.frame(Frame::new(Size::Px(200.0), Size::Px(120.0), Color::hex(0x181A20)));
    /// # }
    /// ```
    pub fn frame(&mut self, frame: Frame) -> FrameHandle {
        FrameHandle {
            id: self.add(Element::Frame(frame)),
        }
    }

    /// Adds a text under the current parent.
    ///
    /// ```
    /// # use yoru::{raw_elements::text::RawText, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let label = RawText::new("hi".into(), Size::Px(80.0), Size::Px(24.0), 16.0, Color::WHITE);
    /// let label = ui.text(label);
    /// # }
    /// ```
    pub fn text(&mut self, text: RawText) -> TextHandle {
        TextHandle {
            id: self.add(Element::Text(text)),
        }
    }

    /// Under a parent that was removed nothing is added, and the id returned finds nothing, like
    /// any other id of a removed node.
    fn add(&mut self, element: Element) -> NodeId {
        if self
            .parent
            .is_some_and(|parent| self.tree.nodes.get(parent).is_none())
        {
            return NodeId::DEAD;
        }
        self.tree.nodes.insert(element, self.parent)
    }

    /// A `Ui` for the same window that adds roots instead of children, for what must not be
    /// clipped or moved by a parent, such as a popup.
    pub fn at_root(&mut self) -> Ui<'_> {
        Ui {
            tree: self.tree.reborrow(),
            parent: None,
        }
    }

    /// Where `id` was placed by the last layout, in window coordinates, or `None` if there is no
    /// such node.
    pub fn area(&self, id: impl Into<NodeId>) -> Option<Area> {
        let id = id.into();
        self.tree
            .nodes
            .get(id)
            .map(|node| node.element.geometry().area())
    }

    /// Runs `f` with `id` as the parent, so what it adds becomes children of `id`.
    ///
    /// ```
    /// # use yoru::{widgets::{Rect, Text}, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let list = Rect::new(Size::Px(200.0), Size::Px(120.0), Color::hex(0x181A20)).build(ui);
    /// ui.child_of(list, |ui| {
    ///     Text::new("added later").build(ui);
    /// });
    /// # }
    /// ```
    pub fn child_of(&mut self, id: impl Into<NodeId>, f: impl FnOnce(&mut Ui)) {
        let id = id.into();
        f(&mut Ui {
            tree: self.tree.reborrow(),
            parent: Some(id),
        });
        self.tree.nodes.relayout(id);
    }

    /// The top level node `id` is under, or `id` itself if it is one.
    pub fn root_of(&self, id: impl Into<NodeId>) -> Option<NodeId> {
        let id = id.into();
        self.tree.nodes.root_of(id)
    }

    /// What the node is a child of. `None` for a root, and once it is removed.
    pub fn parent_of(&self, id: impl Into<NodeId>) -> Option<NodeId> {
        self.tree.nodes.get(id.into())?.parent
    }

    /// Whether a node exists, and neither it nor a parent is hidden. It may still be scrolled out of
    /// view.
    pub fn is_shown(&self, id: impl Into<NodeId>) -> bool {
        let id = id.into();
        self.tree.nodes.is_shown(id)
    }

    /// Where the last layout put the current parent. `None` at the top level.
    pub fn parent_area(&self) -> Option<Area> {
        Some(self.tree.nodes.get(self.parent?)?.element.geometry().area())
    }

    /// Adds the faces of a font file, for all windows. Returns the family of the first one, or `None`
    /// if the data is not a font.
    ///
    /// ```
    /// # use yoru::{widgets::{Button, ButtonStyle, Text}, utils::Font};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// if let Ok(data) = std::fs::read("Inter.ttf")
    ///     && let Ok(inter) = ui.load_font(data)
    /// {
    ///     ui.set_default_font(inter);
    /// }
    ///
    /// Text::new("let x = 1;").font(Font::Monospace).build(ui);
    /// Button::new("Save", 120.0, 36.0)
    ///     .style(ButtonStyle { font: Font::named("DejaVu Serif"), ..ButtonStyle::default() })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn load_font(&mut self, data: Vec<u8>) -> Result<Font, UiError> {
        let mut found = cosmic_text::fontdb::Database::new();
        found.load_font_data(data.clone());
        let family = found.faces().next().and_then(|face| face.families.first());
        let font = Font::named(&family.ok_or(UiError::BadFont)?.0);
        self.tree.requests.push(Request::Font(data.clone()));
        self.tree.new_fonts.push(data);
        self.tree.apply_fonts();
        Ok(font)
    }

    /// What `Font::Default` stands for, in all windows.
    pub fn set_default_font(&mut self, font: Font) {
        self.tree.requests.push(Request::DefaultFont(font));
        self.tree.new_default_font = Some(font);
        self.tree.apply_fonts();
    }

    /// The width of a text on one line. `None` until there is a window, whose fonts measure it.
    ///
    /// There is no GPU while the main window is being built, so this is `None` in `setup`.
    ///
    /// ```
    /// # use yoru::{utils::Font};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// if let Some(width) = ui.text_width("Save", 15.0, Font::Default) {
    ///     println!("a button needs {} px", width + 32.0);
    /// }
    /// # }
    /// ```
    pub fn text_width(&mut self, text: &str, font_size: f32, font: Font) -> Option<f32> {
        Some(self.tree.gpu.as_mut()?.measure_text(text, font_size, font))
    }

    /// Where the lines and carets of a text wrapped at `width` would be. `None` until there is a
    /// window.
    ///
    /// ```
    /// # use yoru::{utils::{Font, TextAlign}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let text = "a long line that wraps";
    /// if let Some(layout) = ui.text_layout(text, 15.0, 100.0, TextAlign::Left, Font::Default) {
    ///     println!("{} px tall, caret at {:?}", layout.height(), layout.caret(text.len()));
    /// }
    /// # }
    /// ```
    pub fn text_layout(
        &mut self,
        text: &str,
        font_size: f32,
        width: f32,
        align: TextAlign,
        font: Font,
    ) -> Option<TextLayout> {
        Some(
            self.tree
                .gpu
                .as_mut()?
                .text_layout(text, font_size, width, align, font.into()),
        )
    }

    /// Where the last layout put a node, in window coordinates.
    pub fn position_of(&self, id: impl Into<NodeId>) -> Option<Vec2> {
        let id = id.into();
        Some(self.tree.nodes.get(id)?.element.geometry().pos)
    }

    /// Where the input method shows its candidates, usually at the caret.
    pub fn set_ime_area(&mut self, pos: Vec2, size: Vec2) {
        self.tree.window.ime_area(pos, size);
    }

    /// The mouse cursor where nothing under the mouse has its own, see `change_cursor`.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.tree.window.cursor = cursor;
        self.tree.window.apply_cursor();
    }

    /// Makes the window borderless fullscreen on its current monitor, or restores it. The change
    /// is reported back as a resize. Before the window exists it is kept, and done when it opens.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_fullscreen(!ui.is_fullscreen());
    /// # }
    /// ```
    pub fn set_fullscreen(&mut self, on: bool) {
        use winit::monitor::Fullscreen;
        self.tree.window.wanted.fullscreen = Some(on);
        if let Some(w) = &self.tree.window.handle {
            w.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
        }
    }

    /// Whether the window is fullscreen.
    pub fn is_fullscreen(&self) -> bool {
        let window = &self.tree.window;
        window.handle.as_ref().map_or_else(
            // what was asked for, until there is a window
            || window.wanted.fullscreen == Some(true),
            |w| w.fullscreen().is_some(),
        )
    }

    /// Maximizes the window or restores it.
    pub fn set_maximized(&mut self, on: bool) {
        self.tree.window.wanted.maximized = Some(on);
        if let Some(w) = &self.tree.window.handle {
            w.set_maximized(on);
        }
    }

    /// Whether the window is maximized.
    pub fn is_maximized(&self) -> bool {
        let window = &self.tree.window;
        window.handle.as_ref().map_or_else(
            // what was asked for, until there is a window
            || window.wanted.maximized == Some(true),
            |w| w.is_maximized(),
        )
    }

    /// Minimizes the window, which the desktop may ignore (Wayland cannot restore it).
    pub fn set_minimized(&mut self, on: bool) {
        if let Some(w) = &self.tree.window.handle {
            w.set_minimized(on);
        }
    }

    /// Shows or hides the title bar and borders.
    pub fn set_decorations(&mut self, on: bool) {
        self.tree.window.wanted.decorations = Some(on);
        if let Some(w) = &self.tree.window.handle {
            w.set_decorations(on);
        }
    }

    /// Lets the user resize the window or not.
    pub fn set_resizable(&mut self, on: bool) {
        self.tree.window.wanted.resizable = Some(on);
        if let Some(w) = &self.tree.window.handle {
            w.set_resizable(on);
        }
    }

    /// Changes the window title.
    pub fn set_title(&mut self, title: &str) {
        self.tree.window.wanted.title = Some(title.to_string());
        if let Some(w) = &self.tree.window.handle {
            w.set_title(title);
        }
    }

    /// Keeps the window over or under the others, which Wayland has no way to ask for.
    pub fn set_window_level(&mut self, level: winit::window::WindowLevel) {
        self.tree.window.wanted.level = Some(level);
        if let Some(w) = &self.tree.window.handle {
            w.set_window_level(level);
        }
    }

    /// The smallest the window can be made, in logical pixels. `None` takes the limit away.
    pub fn set_min_window_size(&mut self, size: Option<Vec2>) {
        self.tree.window.wanted.min_size = Some(size);
        if let Some(w) = &self.tree.window.handle {
            w.set_min_surface_size(size.map(logical));
        }
    }

    /// The biggest the window can be made, in logical pixels. `None` takes the limit away.
    pub fn set_max_window_size(&mut self, size: Option<Vec2>) {
        self.tree.window.wanted.max_size = Some(size);
        if let Some(w) = &self.tree.window.handle {
            w.set_max_surface_size(size.map(logical));
        }
    }

    /// Asks the desktop for another window size, in logical pixels. It may say no, and what it
    /// gives is reported back as a resize.
    pub fn request_window_size(&mut self, size: Vec2) {
        if let Some(w) = &self.tree.window.handle {
            // an answer at once comes as an event too
            let _ = w.request_surface_size(logical(size));
        }
    }

    /// Hides the window, or shows it again. The app keeps running, with its UI, timers and other
    /// windows, so have something that shows it, such as a [tray icon](Self::set_tray) or a timer.
    ///
    /// The OS window is closed and a new one is made, as Wayland can not hide one. Its title, size
    /// and whether it was maximized are kept. Size limits and the window level changed while
    /// running go back to those of its `WindowOptions`.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.on_close(|ui| {
    ///     ui.set_window_visible(false);
    ///     ui.timeout(std::time::Duration::from_secs(5), |ui| ui.set_window_visible(true));
    ///     false
    /// });
    /// # }
    /// ```
    pub fn set_window_visible(&mut self, visible: bool) {
        self.tree.window.hidden = !visible;
        self.tree.requests.push(Request::Visible(visible));
    }

    /// Makes closing this window hide it and leave the app running, until `close` is called. Its
    /// `on_close` handlers are still asked first. No tray icon is needed, and
    /// `Tray::run_in_background` is not changed by this.
    ///
    /// # Safety
    ///
    /// No memory safety is at stake. The caller promises that the app has a way of its own to show
    /// the window again or to quit, such as a timer or a message from another thread. Without one,
    /// closing the window leaves a process running that the user cannot see.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// // SAFETY: the window is back in an hour
    /// unsafe { ui.set_run_in_background(true) };
    /// ui.on_close(|ui| {
    ///     ui.timeout(std::time::Duration::from_secs(3600), |ui| ui.set_window_visible(true));
    ///     true
    /// });
    /// # }
    /// ```
    pub unsafe fn set_run_in_background(&mut self, on: bool) {
        self.tree.window.run_in_background = on;
    }

    /// False after `set_window_visible(false)`.
    pub fn window_visible(&self) -> bool {
        !self.tree.window.hidden
    }

    /// Puts an icon with a menu in the system tray, in place of the one there. The app has one.
    /// It goes away with the app, or with the window that asked for it.
    ///
    /// The error is [`UiError::ImageSize`], for pixels that do not match the size. An icon the
    /// system will not take is reported on standard error, once the app runs.
    #[cfg(feature = "tray")]
    pub fn set_tray(&mut self, tray: crate::Tray) -> Result<(), UiError> {
        use crate::tray::{TrayEvent, TraySpec};

        let crate::Tray {
            rgba,
            width,
            height,
            tooltip,
            entries,
            mut on_click,
            mut on_select,
            mut on_error,
            background,
        } = tray;
        let icon = tray_icon::Icon::from_rgba(rgba, width, height)
            .map_err(|_| UiError::ImageSize { width, height })?;
        if let Some(old) = self.tree.tray.take() {
            let _ = self.cancel(old);
        }
        let events = self.on_message(move |ui, event| match event {
            TrayEvent::Click => {
                if let Some(f) = &mut on_click {
                    f(ui);
                }
            }
            TrayEvent::Item(item) => {
                if let Some(f) = &mut on_select {
                    f(ui, item);
                }
            }
            TrayEvent::Refused(reason) => match &mut on_error {
                Some(f) => f(ui, &reason),
                None => eprintln!("yoru: no tray icon: {reason}"),
            },
        });
        self.tree.tray = Some(events.task());
        self.tree
            .requests
            .push(Request::Tray(Some(Box::new(TraySpec {
                icon,
                tooltip,
                entries,
                events,
                background,
            }))));
        Ok(())
    }

    /// Takes the icon out of the system tray.
    #[cfg(feature = "tray")]
    pub fn remove_tray(&mut self) {
        if let Some(old) = self.tree.tray.take() {
            let _ = self.cancel(old);
        }
        self.tree.requests.push(Request::Tray(None));
    }

    /// Brings the window to the front with the keyboard, where the desktop allows it.
    pub fn focus_window(&mut self) {
        if let Some(w) = &self.tree.window.handle {
            w.focus_window();
        }
    }

    /// Moves the window with the pointer until the button is let go, for a title bar of the app's
    /// own. Call it on the press.
    ///
    /// ```
    /// # use yoru::{input::{MouseButton, MouseKind}, widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Button::new("My title bar", 400.0, 32.0)
    ///     .on_mouse(|ui, _, event| {
    ///         if event.kind == MouseKind::Press(MouseButton::Left) {
    ///             ui.drag_window();
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn drag_window(&mut self) -> Result<(), UiError> {
        let moving = self
            .tree
            .window
            .handle
            .as_ref()
            .is_some_and(|w| w.drag_window().is_ok());
        if !moving {
            return Err(UiError::WindowNotMoved);
        }
        // the release goes to the desktop
        self.tree.input.held.clear();
        self.tree.input.captured = None;
        self.tree.input.dragging = None;
        Ok(())
    }

    /// Gives a node the focus, which key events go to. It has to have a key or a click
    /// handler. Enter and Space click a focused node that has no key handler.
    ///
    /// Keys go to the focused element:
    ///
    /// ```
    /// # use yoru::{widgets::HoverArea, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let board = HoverArea::new(Size::Fill, Size::Fill)
    ///     .on_key(|_, _, event| println!("{:?}", event.logical_key))
    ///     .build(ui, |_| {})
    ///     .root
    ///     .id;
    ///
    /// ui.focus(board);
    /// assert_eq!(ui.focused(), Some(board));
    /// ui.blur();
    /// # }
    /// ```
    pub fn focus(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        let id = id.into();
        if self.tree.input.focused == Some(id) {
            return match self.tree.nodes.contains(id) {
                true => Ok(()),
                false => Err(UiError::NoNode),
            };
        }
        let node = self.tree.nodes.get(id).ok_or(UiError::NoNode)?;
        let takes = |n: &crate::renderer::nodes::Node| {
            n.element.listens(Interest::Focus) || n.element.listens(Interest::Activate)
        };
        if !takes(node) {
            return Err(UiError::NotFocusable);
        }
        self.tree.set_focus(Some(id));
        Ok(())
    }

    /// Makes a frame or a text a drop target, told of what `set_drag_data` gave a drag. A node
    /// that follows the pointer while dragged needs `block_under(false)`, or to be inside the
    /// dragged one, so it does not hide the targets. Layouts cannot be targets.
    ///
    /// ```
    /// # use yoru::{input::{DragPhase, DropPhase}, raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut card = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));
    /// card.set_on_drag(|ui, _, drag| {
    ///     if drag.phase == DragPhase::Start {
    ///         ui.set_drag_data(7_usize);
    ///     }
    /// });
    /// ui.frame(card);
    ///
    /// let bin = ui.frame(Frame::new(Size::Px(80.0), Size::Px(80.0), Color::hex(0x181A20)));
    /// ui.on_drop(bin, |_, _, event| {
    ///     if event.phase == DropPhase::Drop
    ///         && let Some(card) = event.data::<usize>()
    ///     {
    ///         println!("dropped {card}");
    ///     }
    /// });
    /// # }
    /// ```
    pub fn on_drop<F>(&mut self, id: impl Into<NodeId>, f: F) -> Result<(), UiError>
    where
        F: FnMut(&mut Ui, NodeId, &DropEvent) + 'static,
    {
        let id = id.into();
        match self.tree.element_mut(id) {
            Some(Element::Frame(frame)) => frame.set_on_drop(f),
            Some(Element::Text(text)) => text.set_on_drop(f),
            Some(_) => return Err(UiError::Layout),
            None => return Err(UiError::NoNode),
        }
        // it has to be found under the cursor from now on
        self.tree.nodes.repaint_mutator();
        Ok(())
    }

    /// What the drag going on carries to drop targets, usually given in its `DragPhase::Start`.
    pub fn set_drag_data<T: 'static>(&mut self, data: T) -> Result<(), UiError> {
        let dragging = matches!(self.tree.input.dragging, Some(Dragging::Frame { .. }));
        if !dragging {
            return Err(UiError::NotDragging);
        }
        self.tree.input.carried = Some(Rc::new(data));
        Ok(())
    }

    /// Drags text or files out to another app. Call it with the left button down, usually from
    /// `on_drag` once the pointer has moved a little. The desktop takes over the pointer, so that
    /// drag ends there and then, along with what it carried to drop targets. The button
    /// has to be down.
    ///
    /// It takes Wayland, Windows or macOS: on X11 `DragOut::on_end` hears false at once. Files
    /// dropped back on a window of the app arrive at `on_file_drop`.
    ///
    /// ```
    /// # use yoru::{input::{DragOut, DragPhase}, raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut file = Frame::new(Size::Px(80.0), Size::Px(40.0), Color::hex(0xFFB454));
    /// file.set_on_drag(|ui, _, drag| {
    ///     if drag.phase == DragPhase::Move && drag.total.abs().max_element() > 4.0 {
    ///         ui.start_drag(DragOut::files(["report.pdf"]).on_end(|_, dropped| {
    ///             println!("dropped: {dropped}");
    ///         }));
    ///     }
    /// });
    /// ui.frame(file);
    /// # }
    /// ```
    pub fn start_drag(&mut self, drag: DragOut) -> Result<(), UiError> {
        let held = self.tree.input.held.contains(&MouseButton::Left);
        if !held {
            return Err(UiError::ButtonUp);
        }
        self.tree.requests.push(Request::Drag(drag));
        Ok(())
    }

    /// Focuses the next node in line, as Tab does. False if there is none.
    pub fn focus_next(&mut self) -> bool {
        self.tree.focus_step(false)
    }

    /// Like `focus_next`, going back as Shift+Tab does.
    pub fn focus_previous(&mut self) -> bool {
        self.tree.focus_step(true)
    }

    /// Gives the focus ring a color of its own on this node and everything inside it, in place of
    /// `WindowColor::FocusRing`. `None` takes it back. Layouts have no ring of their own.
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let card = ui.frame(Frame::new(Size::Px(200.0), Size::Px(80.0), Color::hex(0x181A20)));
    /// ui.set_focus_ring(card, Color::WHITE);
    /// # }
    /// ```
    pub fn set_focus_ring(
        &mut self,
        id: impl Into<NodeId>,
        color: impl Into<Option<Color>>,
    ) -> Result<(), UiError> {
        let id = id.into();
        let color = color.into();
        match self.tree.element_mut(id) {
            Some(Element::Frame(frame)) => frame.handlers_mut().input.ring = color,
            Some(Element::Text(text)) => text.handlers_mut().input.ring = color,
            Some(_) => return Err(UiError::Layout),
            None => return Err(UiError::NoNode),
        }
        self.tree.nodes.repaint_mutator();
        Ok(())
    }

    /// Whether Tab stops at a node that takes keys or is clicked, which it does unless told not
    /// to here. The node has to have handlers.
    pub fn set_tab_stop(&mut self, id: impl Into<NodeId>, stops: bool) -> Result<(), UiError> {
        let id = id.into();
        let element = self.tree.element_mut(id).ok_or(UiError::NoNode)?;
        let input = element.input_mut().ok_or(UiError::NoHandlers)?;
        input.skip_tab = !stops;
        Ok(())
    }

    /// Gives Tab to the node's key handler instead of moving the focus on, for what types it,
    /// such as a code editor. The node has to have handlers.
    pub fn set_keeps_tab(&mut self, id: impl Into<NodeId>, keeps: bool) -> Result<(), UiError> {
        let id = id.into();
        let element = self.tree.element_mut(id).ok_or(UiError::NoNode)?;
        let input = element.input_mut().ok_or(UiError::NoHandlers)?;
        input.keeps_tab = keeps;
        Ok(())
    }

    /// Takes the focus away from whatever has it.
    pub fn blur(&mut self) -> bool {
        self.tree.set_focus(None)
    }

    /// Puts a node in the tree a screen reader is told, or changes what is told of it. Nothing
    /// is in that tree unless you put it there, with `access_root` at its top and
    /// `Access::children` below. A click from the screen reader runs the node's `on_click`.
    ///
    /// Only with the `accessibility` feature.
    ///
    /// ```
    /// # use yoru_core::{NodeId, Ui, access::{Access, Role}};
    /// # fn demo(ui: &mut Ui, panel: NodeId, save: NodeId) {
    /// ui.access(save, Access::new(Role::Button).label("Save"));
    /// ui.access(panel, Access::new("toolbar").children([save]));
    /// ui.access_root([panel]);
    /// # }
    /// ```
    #[cfg(any(feature = "accessibility", doc))]
    pub fn access(&mut self, id: impl Into<NodeId>, access: crate::access::Access) {
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        if let Some(node) = self.tree.nodes.get_mut(id.into())
            && node.access.as_deref() != Some(&access)
        {
            node.access = Some(Box::new(access));
            self.tree.nodes.repaint_mutator();
        }
        #[cfg(not(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        )))]
        let _ = (id.into(), access);
    }

    /// Takes a node out of that tree again.
    #[cfg(any(feature = "accessibility", doc))]
    pub fn clear_access(&mut self, id: impl Into<NodeId>) {
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        if let Some(node) = self.tree.nodes.get_mut(id.into())
            && node.access.take().is_some()
        {
            self.tree.nodes.repaint_mutator();
        }
        #[cfg(not(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        )))]
        let _ = id.into();
    }

    /// The nodes at the top of that tree, in the order they are read.
    #[cfg(any(feature = "accessibility", doc))]
    pub fn access_root<I: Into<NodeId>>(&mut self, ids: impl IntoIterator<Item = I>) {
        let ids: Vec<NodeId> = ids.into_iter().map(Into::into).collect();
        #[cfg(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        ))]
        if self.tree.nodes.access_roots != ids {
            self.tree.nodes.access_roots = ids;
            self.tree.nodes.repaint_mutator();
        }
        #[cfg(not(all(
            feature = "accessibility",
            any(target_os = "linux", windows, target_os = "macos")
        )))]
        let _ = ids;
    }

    /// The node with the focus.
    pub fn focused(&self) -> Option<NodeId> {
        self.tree
            .input
            .focused
            .filter(|&id| self.tree.nodes.contains(id))
    }

    /// The mouse cursor over a frame or text and its children.
    ///
    /// ```
    /// # use yoru::{widgets::Button, utils::Cursor};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let save = Button::new("Save", 120.0, 36.0).build(ui);
    /// ui.change_cursor(save.root, Cursor::Normal);
    /// # }
    /// ```
    pub fn change_cursor(&mut self, id: impl Into<NodeId>, cursor: Cursor) -> Result<(), UiError> {
        let id = id.into();
        self.tree.nodes.relayout(id);
        match self.tree.element_mut(id) {
            Some(Element::Frame(f)) => f.cursor = Some(cursor),
            Some(Element::Text(l)) => l.cursor = Some(cursor),
            Some(_) => return Err(UiError::Layout),
            None => return Err(UiError::NoNode),
        }
        Ok(())
    }

    /// Asks the input method to treat typing as a password: no suggestions, no history.
    pub fn set_ime_password(&mut self, password: bool) {
        use winit::window::ImePurpose;
        self.tree.window.ime_purpose(if password {
            ImePurpose::Password
        } else {
            ImePurpose::Normal
        });
    }

    /// Whether Ctrl is held.
    pub fn ctrl(&self) -> bool {
        self.tree.input.modifiers.control_key()
    }

    /// How many clicks in a row the last press was: 1, 2 or 3, then 1 again.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Text::new("double click me")
    ///     .on_click(|ui| {
    ///         if ui.clicks() == 2 {
    ///             println!("twice");
    ///         }
    ///     })
    ///     .build(ui);
    /// # }
    /// ```
    pub fn clicks(&self) -> u8 {
        self.tree.input.clicks
    }

    /// Whether the modifier for shortcuts is held: Command on macOS, Ctrl elsewhere.
    pub fn shortcut(&self) -> bool {
        self.tree.input.shortcut()
    }

    /// What is selected in a `Text`.
    ///
    /// ```
    /// # use yoru::{clipboard, input::{ElementState, Key}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.on_keyboard_event(|ui, event| {
    ///     let c = event.logical_key == Key::Character("c".into());
    ///     if c && ui.shortcut() && event.state == ElementState::Pressed {
    ///         if let Some(text) = ui.selected_text() {
    ///             clipboard::set(&text);
    ///         }
    ///     }
    /// });
    /// # }
    /// ```
    pub fn selected_text(&self) -> Option<String> {
        self.tree.selected_text()
    }

    /// The modifier for jumping by word: Option on macOS, Ctrl elsewhere.
    pub fn word_jump(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.tree.input.modifiers.alt_key()
        } else {
            self.tree.input.modifiers.control_key()
        }
    }

    /// Whether Shift is held.
    pub fn shift(&self) -> bool {
        self.tree.input.modifiers.shift_key()
    }

    /// Adds a row or column, with the children `f` adds.
    ///
    /// ```
    /// # use yoru::{widgets::Button, utils::Size, layout::StackLayout};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.stack(
    ///     StackLayout::horizontal(Size::Fill, Size::Px(48.0)).gap(8.0).padding(8.0),
    ///     |ui| {
    ///         Button::new("Open", 100.0, 32.0).build(ui);
    ///         Button::new("Save", 100.0, 32.0).build(ui);
    ///     },
    /// );
    /// # }
    /// ```
    pub fn stack(&mut self, layout: StackLayout, f: impl FnOnce(&mut Ui)) -> StackHandle {
        let id = self.add(Element::Stack(layout));
        self.child_of(id, f);
        StackHandle { id }
    }

    /// Adds a grid, with the children `f` adds.
    ///
    /// As many 150px cells as the width allows, wrapping on resize:
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}, layout::GridLayout};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.grid(
    ///     GridLayout::new(Size::Fill, Size::Auto).min_cell(150.0).gap(16.0),
    ///     |ui| {
    ///         for _ in 0..12 {
    ///             ui.frame(Frame::new(Size::Px(150.0), Size::Px(200.0), Color::hex(0xFFB454)).radius(10));
    ///         }
    ///     },
    /// );
    /// # }
    /// ```
    pub fn grid(&mut self, layout: GridLayout, f: impl FnOnce(&mut Ui)) -> GridHandle {
        let id = self.add(Element::Grid(layout));
        self.child_of(id, f);
        GridHandle { id }
    }

    /// A frame to read or change. Writing to it marks the tree to be laid out and drawn again.
    /// `None` if `id` is not a frame.
    ///
    /// ```
    /// # use yoru::{widgets::Rect, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let card = Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0x181A20)).build(ui);
    /// if let Some(mut frame) = ui.frame_mut(card) {
    ///     frame.style.color = Color::hex(0xFFB454);
    ///     frame.geometry.width = Size::Px(160.0);
    /// }
    /// # }
    /// ```
    pub fn frame_mut(&mut self, id: impl Into<NodeId>) -> Option<FrameMut<'_>> {
        let id = id.into();
        let tree = self.tree.get_mut();
        match self.tree.element_mut(id)? {
            Element::Frame(f) => Some(FrameMut::new(f, unsafe { &mut *tree })),
            _ => None,
        }
    }

    /// `frame_mut` for a text.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let label = Text::new("quiet").build(ui);
    /// if let Some(mut text) = ui.text_mut(label) {
    ///     text.style.font_size = 24.0;
    /// }
    /// # }
    /// ```
    pub fn text_mut(&mut self, id: impl Into<NodeId>) -> Option<TextMut<'_>> {
        let id = id.into();
        let tree = self.tree.get_mut();
        match self.tree.element_mut(id)? {
            Element::Text(t) => Some(TextMut::new(t, unsafe { &mut *tree })),
            _ => None,
        }
    }

    /// `frame_mut` for a row or column.
    ///
    /// ```
    /// # use yoru::{layout::StackLayout, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let row = ui.stack(StackLayout::horizontal(Size::Fill, Size::Px(48.0)), |_| {});
    /// if let Some(mut stack) = ui.stack_mut(row) {
    ///     stack.gap = 16.0;
    /// }
    /// # }
    /// ```
    pub fn stack_mut(&mut self, id: impl Into<NodeId>) -> Option<StackMut<'_>> {
        let id = id.into();
        let tree: *mut RenderTree = self.tree.get_mut();
        match self.tree.element_mut(id)? {
            Element::Stack(s) => Some(StackMut::new(s, unsafe { &mut *tree })),
            _ => None,
        }
    }

    /// `frame_mut` for a grid.
    pub fn grid_mut(&mut self, id: impl Into<NodeId>) -> Option<GridMut<'_>> {
        let id = id.into();
        let tree: *mut RenderTree = self.tree.get_mut();
        match self.tree.element_mut(id)? {
            Element::Grid(g) => Some(GridMut::new(g, unsafe { &mut *tree })),
            _ => None,
        }
    }

    /// The children of a node, in the order they were added. Empty if there is no such node.
    pub fn children(&self, id: impl Into<NodeId>) -> &[NodeId] {
        let id = id.into();
        self.tree.nodes.get(id).map_or(&[], |node| &node.children)
    }

    /// The child at `index` to read or change, whatever kind of element it is. Only writing to it
    /// marks the tree, as with `frame_mut`. `None` past the last child.
    ///
    /// ```
    /// # use yoru::{NodeId, mutable::ElementMut, utils::Color};
    /// # fn demo(ui: &mut yoru::Ui, row: NodeId) {
    /// for i in 0..ui.children(row).len() {
    ///     match ui.child_mut(row, i) {
    ///         Some(ElementMut::Frame(mut frame)) => frame.style.color = Color::hex(0xFFB454),
    ///         Some(ElementMut::Text(mut text)) => text.style.font_size = 18.0,
    ///         _ => {}
    ///     }
    /// }
    /// # }
    /// ```
    pub fn child_mut(&mut self, id: impl Into<NodeId>, index: usize) -> Option<ElementMut<'_>> {
        let id = id.into();
        let child = *self.children(id).get(index)?;
        self.any_mut(child)
    }

    /// Runs `f` on every element of the window, whatever kind it is, one after the other. That
    /// includes hidden ones and the parts widgets are made of. The order is not that of the tree.
    ///
    /// Only writing marks the tree. A widget's handle keeps its own style, so a later `set_style`
    /// or a hover can undo what is written to its parts here.
    ///
    /// ```
    /// # use yoru::{mutable::ElementMut, utils::Font};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.all_elements_mut(|_, element| {
    ///     if let ElementMut::Text(mut text) = element {
    ///         text.style.font = Font::Monospace;
    ///     }
    /// });
    /// # }
    /// ```
    pub fn all_elements_mut(&mut self, mut f: impl FnMut(NodeId, ElementMut<'_>)) {
        // `f` has no way to add or remove nodes, so the slots stay as they are
        for slot in 0..self.tree.nodes.arena.slots() {
            if let Some(id) = self.tree.nodes.arena.id_at(slot)
                && let Some(element) = self.any_mut(id)
            {
                f(id, element);
            }
        }
    }

    fn any_mut(&mut self, id: NodeId) -> Option<ElementMut<'_>> {
        let tree: *mut RenderTree = self.tree.get_mut();
        Some(match self.tree.element_mut(id)? {
            Element::Frame(f) => ElementMut::Frame(FrameMut::new(f, unsafe { &mut *tree })),
            Element::Text(t) => ElementMut::Text(TextMut::new(t, unsafe { &mut *tree })),
            Element::Stack(s) => ElementMut::Stack(StackMut::new(s, unsafe { &mut *tree })),
            Element::Grid(g) => ElementMut::Grid(GridMut::new(g, unsafe { &mut *tree })),
        })
    }

    /// Removes a frame's image. False if there was none.
    pub fn unload_texture(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        let id = id.into();
        if !self.tree.nodes.contains(id) {
            return Err(UiError::NoNode);
        }
        let mut frame = self.frame_mut(id).ok_or(UiError::NotFrame)?;
        // one without an image is as asked already
        frame.borrow_mut().unload_texture();
        Ok(())
    }

    /// Gives a frame an image of RGBA pixels, replacing any it had. The length has to match the size.
    ///
    /// ```
    /// # use yoru::{raw_elements::frame::Frame, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let frame = ui.frame(Frame::new(Size::Px(64.0), Size::Px(64.0), Color::hex(0x181A20)));
    ///
    /// ui.load_texture(frame, vec![255; 64 * 64 * 4], 64, 64);
    /// ui.unload_texture(frame);
    /// # }
    /// ```
    pub fn load_texture(
        &mut self,
        id: impl Into<NodeId>,
        rgba: Vec<u8>,
        width: u32,
        height: u32,
    ) -> Result<(), UiError> {
        let id = id.into();
        if !self.tree.nodes.contains(id) {
            return Err(UiError::NoNode);
        }
        let mut frame = self.frame_mut(id).ok_or(UiError::NotFrame)?;
        match frame
            .borrow_mut()
            .load_texture(Arc::new(rgba), width, height)
        {
            true => Ok(()),
            false => Err(UiError::ImageSize { width, height }),
        }
    }

    /// Runs `f` before every frame that is drawn. It does not cause frames: for continuous motion,
    /// ask for the next one with a `Waker`, or use `animate`.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let hook = ui.add_on_draw(|ui| println!("drawing at {:?}", ui.window_size().get()));
    /// ui.remove_on_draw(hook);
    /// # }
    /// ```
    pub fn add_on_draw<F: FnMut(&mut Ui) + 'static>(&mut self, f: F) -> HookId {
        self.tree.hooks.draw.add(Rc::new(RefCell::new(f)))
    }

    pub fn remove_on_draw(&mut self, id: HookId) {
        self.tree.hooks.draw.remove(id);
    }

    /// Runs `f` once after layout on frames that lay out the tree, before drawing.
    /// Use it to read fresh geometry, such as [`Ui::position_of`]. Changes that dirty the tree
    /// are laid out on the next frame. Registering a hook does not request a layout or a redraw.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui, node: yoru::NodeId) {
    /// let hook = ui.add_on_layout(move |ui| println!("laid out at {:?}", ui.position_of(node)));
    /// ui.remove_on_layout(hook);
    /// # }
    /// ```
    pub fn add_on_layout<F: FnMut(&mut Ui) + 'static>(&mut self, f: F) -> HookId {
        self.tree.hooks.layout.add(Rc::new(RefCell::new(f)))
    }

    /// Removes a hook registered with [`Ui::add_on_layout`].
    pub fn remove_on_layout(&mut self, id: HookId) {
        self.tree.hooks.layout.remove(id);
    }

    /// Removes a node and everything under it.
    ///
    /// An element can remove itself:
    ///
    /// ```
    /// # use yoru::{widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let banner = Button::new("Dismiss", 120.0, 36.0).build(ui);
    /// banner.set_on_click(ui, move |ui| {
    ///     ui.remove_element(banner.root);
    /// });
    /// # }
    /// ```
    pub fn remove_element(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        let id = id.into();
        self.tree
            .remove_element(id)
            .then_some(())
            .ok_or(UiError::NoNode)
    }

    /// Whether the node `id` names is gone: removed, itself or with a parent. A hidden node is not
    /// stale, see `is_shown`. An id stays stale for good, even once its slot is used again.
    ///
    /// ```
    /// # use yoru::{widgets::Text};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let mut notes = vec![Text::new("a").build(ui), Text::new("b").build(ui)];
    /// ui.remove_element(notes[0]);
    ///
    /// notes.retain(|&id| !ui.is_stale(id));
    /// # }
    /// ```
    pub fn is_stale(&self, id: impl Into<NodeId>) -> bool {
        let id = id.into();
        !self.tree.nodes.contains(id)
    }

    /// Runs `f` before every drawn frame for as long as the node `id` exists. It can have several,
    /// which run in the order they were added. None if there is no such node.
    ///
    /// Writing to a node marks the tree to be laid out again, so write only what changed.
    ///
    /// ```
    /// # use yoru::{widgets::Rect, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let dot = Rect::new(Size::Px(8.0), Size::Px(8.0), Color::hex(0xFFB454)).build(ui);
    /// let added = ui.on_update(dot, |ui, id| {
    ///     let wide = ui.window_size().x() > 600.0;
    ///     if let Some(mut frame) = ui.frame_mut(id)
    ///         && frame.visible != wide
    ///     {
    ///         frame.visible = wide;
    ///     }
    /// });
    /// if let Some(hook) = added {
    ///     ui.remove_on_update(hook);
    /// }
    /// # }
    /// ```
    pub fn on_update<F: FnMut(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: impl Into<NodeId>,
        f: F,
    ) -> Option<HookId> {
        let id = id.into();
        self.tree.nodes.get(id)?;
        Some(self.tree.hooks.add_update(id, Rc::new(RefCell::new(f))))
    }

    /// Removes a handler registered with [`Ui::on_update`]. It can remove itself.
    pub fn remove_on_update(&mut self, id: HookId) {
        self.tree.hooks.remove_update(id);
    }

    /// Runs `f` once, after `delay`, on the UI thread. The task belongs to the node `id` and is dropped
    /// with it.
    ///
    /// ```
    /// # use yoru::{widgets::Button, *};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// # use std::time::Duration;
    /// let save = Button::new("Saved", 120.0, 36.0).build(ui);
    /// ui.after(save.root, Duration::from_secs(2), move |ui, _| save.set_text(ui, "Save"));
    /// # }
    /// ```
    pub fn after<F: FnOnce(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: impl Into<NodeId>,
        delay: Duration,
        f: F,
    ) -> TaskId {
        let id = id.into();
        let mut f = Some(f);
        let once = move |ui: &mut Ui| {
            if let Some(f) = f.take() {
                f(ui, id);
            }
        };
        let tree = &mut *self.tree;
        let now = tree.clock.now();
        tree.tasks
            .schedule(&tree.nodes, Some(id), delay, None, Box::new(once), now)
    }

    /// Runs `f` every `period`, at least a millisecond, until cancelled or the node `id` is removed.
    /// The next run is timed from the last one, so after a stall it runs once instead of catching up.
    ///
    /// ```
    /// # use yoru::{widgets::Button, *};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// # use std::time::Duration;
    /// # let save = Button::new("Save", 120.0, 36.0).build(ui);
    /// let blink = ui.every(save.root, Duration::from_millis(500), |_, _| {});
    /// ui.cancel(blink);
    /// # }
    /// ```
    pub fn every<F: FnMut(&mut Ui, NodeId) + 'static>(
        &mut self,
        id: impl Into<NodeId>,
        period: Duration,
        f: F,
    ) -> TaskId {
        let id = id.into();
        let mut f = f;
        let tree = &mut *self.tree;
        let now = tree.clock.now();
        tree.tasks.schedule(
            &tree.nodes,
            Some(id),
            period,
            Some(period),
            Box::new(move |ui| f(ui, id)),
            now,
        )
    }

    /// `after` for a task of no node: it lives until it ran, was cancelled or the window closed.
    ///
    /// ```
    /// # use std::time::Duration;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.timeout(Duration::from_secs(2), |ui| ui.set_title("still here"));
    /// # }
    /// ```
    pub fn timeout<F: FnOnce(&mut Ui) + 'static>(&mut self, delay: Duration, f: F) -> TaskId {
        let mut f = Some(f);
        let once = move |ui: &mut Ui| {
            if let Some(f) = f.take() {
                f(ui);
            }
        };
        let tree = &mut *self.tree;
        let now = tree.clock.now();
        tree.tasks
            .schedule(&tree.nodes, None, delay, None, Box::new(once), now)
    }

    /// `every` for a task of no node: it runs until cancelled or the window closes.
    ///
    /// ```
    /// # use std::time::Duration;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let autosave = ui.interval(Duration::from_secs(60), |_| println!("saved"));
    /// ui.cancel(autosave);
    /// # }
    /// ```
    pub fn interval<F: FnMut(&mut Ui) + 'static>(&mut self, period: Duration, f: F) -> TaskId {
        let tree = &mut *self.tree;
        let now = tree.clock.now();
        tree.tasks
            .schedule(&tree.nodes, None, period, Some(period), Box::new(f), now)
    }

    /// Calls `f` once per frame for `duration`, with the progress from 0 to 1 shaped by `ease`. The
    /// last call gets the end. Frames are drawn as long as it runs. It belongs to the node `id` and is
    /// dropped with it.
    ///
    /// ```
    /// # use yoru::{widgets::Rect, utils::{Color, Ease, Size, Vec2}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// # use std::time::Duration;
    /// let card = Rect::new(Size::Px(100.0), Size::Px(100.0), Color::hex(0xFFB454)).build(ui);
    /// ui.animate(card, Duration::from_millis(300), Ease::Out, |ui, id, t| {
    ///     if let Some(mut frame) = ui.frame_mut(id) {
    ///         frame.geometry.offset = Vec2::ZERO.lerp(Vec2::new(200.0, 0.0), t);
    ///     }
    /// });
    /// # }
    /// ```
    pub fn animate<F: FnMut(&mut Ui, NodeId, f32) + 'static>(
        &mut self,
        id: impl Into<NodeId>,
        duration: Duration,
        ease: Ease,
        f: F,
    ) -> TaskId {
        let id = id.into();
        let start = self.tree.window.handle.is_some().then(Instant::now);
        let tree = &mut *self.tree;
        tree.animations
            .add(&tree.nodes, id, duration, ease, start, Box::new(f))
    }

    /// Runs `f` on the UI thread for every message sent through the `Mailbox` it returns, which
    /// is `Send` and `Clone`, so threads can hold it. Messages arrive in the order they were
    /// sent, and sending wakes the window. The handler stays until `cancel` or the window closes,
    /// and after that `send` hands the message back.
    ///
    /// Your own enum makes a good message, as `match` makes sure every case is handled:
    ///
    /// ```no_run
    /// # fn demo(ui: &mut yoru::Ui) {
    /// enum Loaded {
    ///     Progress(f32),
    ///     Done(Vec<u8>),
    /// }
    ///
    /// let mailbox = ui.on_message(|ui, message: Loaded| match message {
    ///     Loaded::Progress(done) => println!("{done}"),
    ///     Loaded::Done(bytes) => println!("{} bytes", bytes.len()),
    /// });
    /// std::thread::spawn(move || {
    ///     mailbox.send(Loaded::Progress(0.5)).ok();
    ///     mailbox.send(Loaded::Done(vec![0; 16])).ok();
    /// });
    /// # }
    /// ```
    pub fn on_message<M, F>(&mut self, mut f: F) -> Mailbox<M>
    where
        M: Send + 'static,
        F: FnMut(&mut Ui, M) + 'static,
    {
        let (messages, received) = mpsc::channel();
        let task = self.tree.tasks.schedule_wake(Box::new(move |ui| {
            while let Ok(message) = received.try_recv() {
                f(ui, message);
            }
        }));
        Mailbox::new(messages, self.tree.waker.clone(), task)
    }

    /// Stops a task or an animation. False if it already finished.
    pub fn cancel(&mut self, task: TaskId) -> Result<(), UiError> {
        (self.tree.tasks.cancel(task) || self.tree.animations.cancel(task))
            .then_some(())
            .ok_or(UiError::NoTask)
    }

    /// Every key event of the window, whatever has the focus.
    ///
    /// It takes nothing away from other handlers, except that a key press which moved focus stops here.
    ///
    /// ```
    /// # use yoru::{widgets::TextInput, input::{ElementState, Key}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let search = TextInput::new(240.0).build(ui);
    ///
    /// ui.on_keyboard_event(move |ui, event| {
    ///     let k = event.logical_key == Key::Character("k".into());
    ///     if k && ui.shortcut() && event.state == ElementState::Pressed {
    ///         search.focus(ui);
    ///     }
    /// });
    /// # }
    /// ```
    pub fn on_keyboard_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &crate::input::KeyEvent) + 'static,
    {
        self.tree.globals.add_key(Rc::new(RefCell::new(f)))
    }

    /// Runs `f` when these keys are pressed, whatever has the focus. A field to type in keeps the
    /// keys it edits with, such as Ctrl+Z. Of two for the same keys the newer runs, so a dialog can
    /// take one over and give it back with `remove_event`. The press goes no further.
    ///
    /// ```
    /// # use yoru::input::Shortcut;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.on_shortcut(Shortcut::cmd('s'), |_| println!("save"));
    /// # }
    /// ```
    pub fn on_shortcut<F>(&mut self, shortcut: crate::input::Shortcut, mut f: F) -> EventId
    where
        F: FnMut(&mut Ui) + 'static,
    {
        let f = move |ui: &mut Ui, _: &crate::input::KeyEvent| f(ui);
        self.tree
            .globals
            .add_shortcut(shortcut, Rc::new(RefCell::new(f)))
    }

    /// A press of Escape, for what it closes. Only the newest of these handlers runs, so one press
    /// closes what was opened last, such as a list in a modal and not the modal too. Take it away
    /// with `remove_event` when it closes.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let escape = ui.on_escape(|_| println!("close"));
    /// ui.remove_event(escape);
    /// # }
    /// ```
    pub fn on_escape<F>(&mut self, mut f: F) -> EventId
    where
        F: FnMut(&mut Ui) + 'static,
    {
        let f = move |ui: &mut Ui, _: &crate::input::KeyEvent| f(ui);
        self.tree.globals.add_escape(Rc::new(RefCell::new(f)))
    }

    /// Every mouse event of the window, whatever is under the cursor.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let tracker = ui.on_mouse_event(|_, event| println!("{:?} at {:?}", event.kind, event.cursor.get()));
    /// ui.remove_event(tracker);
    /// # }
    /// ```
    pub fn on_mouse_event<F>(&mut self, f: F) -> EventId
    where
        F: FnMut(&mut Ui, &MouseEvent) + 'static,
    {
        self.tree.globals.add_mouse(Rc::new(RefCell::new(f)))
    }

    /// Files dragged onto the window. The paths are read when the drag enters, so
    /// `Hover` carries them, and `Drop` follows when it is let go.
    ///
    /// ```
    /// # use yoru::{input::FileDrop};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.on_file_drop(|_, drop| {
    ///     if let FileDrop::Drop(path) = drop {
    ///         println!("{}", path.display());
    ///     }
    /// });
    /// # }
    /// ```
    pub fn on_file_drop<F: FnMut(&mut Ui, &FileDrop) + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_file(Rc::new(RefCell::new(f)))
    }

    /// Called with whether the window has the focus, when that changes.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.on_window_focus(|_, focused| println!("focused: {focused}"));
    /// # }
    /// ```
    pub fn on_window_focus<F: FnMut(&mut Ui, bool) + 'static>(&mut self, mut f: F) -> EventId {
        let f = move |ui: &mut Ui, &focused: &bool| f(ui, focused);
        self.tree.globals.add_focus(Rc::new(RefCell::new(f)))
    }

    /// Asked when the window is about to be closed by the desktop. Returning false keeps it open.
    /// All close handlers are asked.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// // the first close request is ignored and the second one closes
    /// let mut warned = false;
    /// ui.on_close(move |_| std::mem::replace(&mut warned, true));
    /// # }
    /// ```
    pub fn on_close<F: FnMut(&mut Ui) -> bool + 'static>(&mut self, f: F) -> EventId {
        self.tree.globals.add_close(Rc::new(RefCell::new(f)))
    }

    /// The window this tree belongs to.
    pub fn window_id(&self) -> WindowId {
        self.tree.id
    }

    /// Opens another window. `f` builds it right away, and it appears after the current handler. Each
    /// window has its own tree, so ids from one mean nothing in another.
    ///
    /// A second window that reports back to the first:
    ///
    /// ```
    /// # use yoru::{widgets::{Button, Text}, WindowId, WindowOptions};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let status = Text::new("waiting").build(ui);
    /// ui.open_window(WindowOptions::new("Settings").size(320.0, 200.0), move |ui| {
    ///     Button::new("Done", 120.0, 36.0)
    ///         .on_click(move |ui| {
    ///             ui.in_window(WindowId::MAIN, move |ui| status.set_text(ui, "done"));
    ///             ui.close();
    ///         })
    ///         .build(ui);
    /// });
    /// # }
    /// ```
    pub fn open_window(&mut self, options: WindowOptions, f: impl FnOnce(&mut Ui)) -> WindowId {
        let id = WindowId::next();
        let mut tree = RenderTree::for_window(id);
        tree.window.asked = options.asked_size();
        // before `f`, whose `on_message` hands out copies of it
        tree.waker = self.tree.waker.clone();
        f(&mut tree.ui());
        self.tree
            .requests
            .push(Request::Open(Box::new(tree), options));
        id
    }

    /// Runs `f` with another window's tree, after the current handler. Nothing happens if that window
    /// is gone.
    pub fn in_window(&mut self, id: WindowId, f: impl FnOnce(&mut Ui) + 'static) {
        self.tree.requests.push(Request::Run(id, Box::new(f)));
    }

    /// Closes a window without asking its close handlers.
    ///
    /// ```
    /// # use yoru::{widgets::Button, WindowOptions};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let id = ui.open_window(WindowOptions::new("Help"), |_| {});
    /// Button::new("Close help", 140.0, 36.0)
    ///     .on_click(move |ui| ui.close_window(id))
    ///     .build(ui);
    /// # }
    /// ```
    pub fn close_window(&mut self, id: WindowId) {
        self.tree.requests.push(Request::Close(id));
    }

    /// Closes this window without asking its close handlers. Closing the main one quits.
    ///
    /// ```
    /// # use yoru::{widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// Button::new("Quit", 120.0, 36.0)
    ///     .on_click(|ui| ui.close())
    ///     .build(ui);
    /// # }
    /// ```
    pub fn close(&mut self) {
        self.tree.quit = true;
    }

    /// CPU times of the parts of a frame so far. Goes through every recorded frame, so not for
    /// every frame.
    #[cfg(feature = "profile")]
    pub fn get_recordings(&self) -> Vec<Recording> {
        crate::renderer::profile::recordings()
    }

    /// Removes a window-wide handler. False if it was gone already.
    pub fn remove_event(&mut self, id: EventId) -> Result<(), UiError> {
        self.tree
            .globals
            .remove(id)
            .then_some(())
            .ok_or(UiError::NoEvent)
    }

    /// Turns the debug overlay of this window on or off. Only a `DebugApp` has one, and F12
    /// toggles it there too. It outlines every visible node (frames blue, text green, stacks
    /// orange, grids purple), fills the topmost one under the pointer, rings the node hit testing
    /// picks in magenta, and shows a summary of `debug_at` for the pointer next to it.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_debug_overlay(true);
    /// # }
    /// ```
    pub fn set_debug_overlay(&mut self, on: bool) {
        self.tree.requests.push(Request::Overlay(on));
    }

    /// The tree as text, one node a line and indented by depth: id, kind, box as of the last
    /// layout, the size it asked for, and what it takes. Flags what is hidden or has no size, what
    /// a clip or the window cuts (`CUT`) or leaves nothing of (`OUTSIDE`), and
    /// the layer of the nodes that are hit targets.
    pub fn debug_tree(&self) -> String {
        self.tree.debug_tree()
    }

    /// What is under a window position, as of the last layout: the boxes there and the hit
    /// targets, topmost first, which node a click, hover, drag, raw mouse event and the wheel go
    /// to, what blocks input there, and where the cursor comes from.
    pub fn debug_at(&mut self, pos: Vec2) -> String {
        self.tree.debug_at(pos)
    }

    /// In logical pixels. Before the window exists, in `App::setup` or the `open_window` closure,
    /// it is the size asked for, or `WindowOptions::DEFAULT_SIZE`. The window manager can give
    /// the window another size, so a layout built from it should follow `on_resize`.
    pub fn window_size(&self) -> Vec2 {
        self.tree.window.size()
    }

    /// The winit window, for what Yoru has no call for: decorations, fullscreen, the window icon,
    /// native handles for another library to draw into, and so on. `None` before the window
    /// exists. It is the same `Arc` the renderer holds, so keeping it keeps the window alive.
    ///
    /// # Safety
    ///
    /// Memory is not at risk, but Yoru does not look at what is done to the window except through
    /// the events winit sends back, and it assumes a few things about it:
    ///
    /// - Do not change what Yoru manages: the mouse cursor icon and visibility (`change_cursor`),
    ///   the input method area and the title it was given.
    /// - Resizing and scaling are followed through winit's resize and scale events, so a size you
    ///   request is only used once winit reports it. Do not resize the surface yourself.
    /// - Do not close it from here. Use `ui.close` or `ui.close_window`, which run the close
    ///   handlers.
    ///
    /// ```no_run
    /// # fn demo(ui: &mut yoru::Ui) {
    /// // SAFETY: the window is only asked for its theme
    /// if let Some(window) = unsafe { ui.raw_window() } {
    ///     println!("{:?}", window.theme());
    /// }
    /// # }
    /// ```
    pub unsafe fn raw_window(&self) -> Option<Arc<dyn winit::window::Window>> {
        self.tree.window.handle.clone()
    }

    /// Physical pixels per logical pixel: what `set_scale_factor` asked for, else the display's.
    pub fn scale_factor(&self) -> f32 {
        self.tree.window.scale
    }

    /// The display's own scale factor, whatever `set_scale_factor` says.
    pub fn display_scale_factor(&self) -> f32 {
        self.tree.window.display_scale
    }

    /// What the color `id` is drawn as in this window, see [`ColorId`](crate::utils::ColorId).
    /// `None` goes back to its fallback, and another variable makes it follow that. Everything with it follows on the next frame.
    ///
    /// ```
    /// # use yoru::{Theme, utils::Color, widgets::WidgetColor};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// // every widget that is amber by default is blue in the light theme
    /// ui.on_system_theme(|ui, theme| {
    ///     let blue = (theme == Theme::Light).then_some(Color::hex(0x2F6FED));
    ///     let _ = ui.set_color(WidgetColor::Accent, blue);
    /// });
    /// # }
    /// ```
    pub fn set_color(
        &mut self,
        id: impl Into<ColorId>,
        color: impl Into<Option<Color>>,
    ) -> Result<(), UiError> {
        let (id, color) = (id.into().number(), color.into());
        let changed = self.tree.scene.colors.set(id, color);
        self.repaint_if(changed.ok_or(UiError::NoColor)?);
        Ok(())
    }

    /// Makes a color of this window while the app runs, to change with `set_color` and to
    /// `remove_color` when it is done with.
    ///
    /// ```
    /// # use yoru::utils::Color;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let tag = ui.add_color(Color::hex(0xE5484D));
    /// // `tag.color()` goes wherever a color does
    /// let _ = ui.set_color(tag, Color::hex(0x40C878));
    /// let _ = ui.remove_color(tag);
    /// # }
    /// ```
    pub fn add_color(&mut self, color: Color) -> ColorId {
        // nothing has it yet, so there is nothing to repaint
        self.tree.scene.colors.add(color)
    }

    /// What still has it draws what it was added with.
    pub fn remove_color(&mut self, color: ColorId) -> Result<(), UiError> {
        if !self.tree.scene.colors.remove(color) {
            return Err(UiError::NoColor);
        }
        self.repaint_if(true);
        Ok(())
    }

    pub(crate) fn shareds(&mut self) -> &mut Shareds {
        &mut self.tree.shared
    }

    fn repaint_if(&mut self, changed: bool) {
        if changed {
            self.tree.nodes.repaint_mutator();
        }
    }

    /// The color this window draws for `color`, which is another one only for a variable.
    pub fn color(&self, color: Color) -> Color {
        self.tree.scene.colors.get(color)
    }

    /// `Color::lerp` between what this window draws for the two. At 0 and 1 it is the color as it
    /// was given, so an animation ends on the variable and not on what it was at the time.
    pub fn mix(&self, from: Color, to: Color, t: f32) -> Color {
        if t == 0.0 || t == 1.0 {
            from.lerp(to, t)
        } else {
            self.color(from).lerp(self.color(to), t)
        }
    }

    /// The color of the window's scrollbar thumbs. The default is a translucent white, which a
    /// light background needs changed.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_scroll_bar_color(yoru::utils::Color::rgba(0, 0, 0, 90));
    /// # }
    /// ```
    pub fn set_scroll_bar_color(&mut self, color: Color) {
        self.tree.scene.bar_color = Some(color);
        self.relayout();
    }

    /// Scales the whole window, like a zoom: at 1.5 everything is half as big again, and the window
    /// has two thirds of the logical size it had. Sizes stay in logical pixels, and text and edges
    /// are drawn at full resolution. It lasts when the window moves to another display, until
    /// `reset_scale_factor`. A value that is not positive and finite, or outside 0.25 to 8.0, is
    /// ignored.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_scale_factor(1.5);
    /// assert_eq!(ui.scale_factor(), 1.5);
    ///
    /// ui.reset_scale_factor();
    /// assert_eq!(ui.scale_factor(), ui.display_scale_factor());
    /// # }
    /// ```
    pub fn set_scale_factor(&mut self, scale: f32) {
        if scale.is_finite() && (0.25..=8.0).contains(&scale) {
            self.tree.set_user_scale(Some(scale));
        }
    }

    /// Selecting across texts, on by default: a drag that starts in one selectable text and ends
    /// in another selects everything between them, and a copy joins the pieces with new lines.
    /// Off, a selection stays inside the text it started in.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_global_select(false);
    /// # }
    /// ```
    pub fn set_global_select(&mut self, on: bool) {
        self.tree.input.global_select = on;
    }

    /// Moving the focus with Tab and Shift+Tab in this window, on by default. Off, key handlers
    /// get Tab like any other key. `focus_next` and `focus_previous` still work.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_tab_focus(false);
    /// # }
    /// ```
    pub fn set_tab_focus(&mut self, on: bool) {
        self.tree.input.tab_focus = on;
    }

    /// Makes a mouse wheel glide to where each notch takes it, instead of jumping there. Off
    /// unless turned on, but in a window with glass widgets, and for this window. A touchpad is smooth already, and what takes the
    /// wheel with `on_wheel` still gets it at once.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_smooth_scrolling(true);
    /// # }
    /// ```
    pub fn set_smooth_scrolling(&mut self, on: bool) {
        self.tree.input.smooth_scroll = Some(on);
    }

    /// How long a wheel notch takes to mostly arrive with `set_smooth_scrolling`, 180 ms
    /// unless set. A shorter time is snappier, a longer one floats more. It is for this window.
    ///
    /// ```
    /// # use std::time::Duration;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_smooth_scroll_time(Duration::from_millis(300));
    /// # }
    /// ```
    pub fn set_smooth_scroll_time(&mut self, time: Duration) {
        // what is left shrinks to a third three times in that. Never none, which would divide by it
        self.tree.input.notch = (time.as_secs_f32() / 3.0).max(0.001);
    }

    /// How long what has `drag_scroll` mostly goes on after a drag is let go, about a second unless
    /// set. A longer time also takes it further, and zero stops it at once. It is for this window,
    /// and a touchpad keeps its own. `drag_scroll_time` on an element goes before it.
    ///
    /// ```
    /// # use std::time::Duration;
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_drag_scroll_time(Duration::from_millis(500));
    /// # }
    /// ```
    pub fn set_drag_scroll_time(&mut self, time: Duration) {
        self.tree.input.coast = time;
    }

    /// Scrolling with the middle mouse button, as in a browser, off unless turned on and for this
    /// window. A middle click on something that scrolls starts it, and then the further the
    /// pointer is from there, the faster it goes. The next click, a key or the wheel ends it, and
    /// so does letting go of the button after moving with it held. It does not start on what has an
    /// `on_mouse` of its own inside of what scrolls.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_autoscroll(true);
    /// # }
    /// ```
    pub fn set_autoscroll(&mut self, on: bool) {
        self.tree.input.autoscroll = on;
        if !on {
            self.tree.input.touchpad.end_autoscroll();
        }
    }

    /// Enables it where the app has not said either way.
    pub(crate) fn default_smooth_scrolling(&mut self) {
        self.tree.input.smooth_scroll.get_or_insert(true);
    }

    /// Keeping one move of the mouse per frame in this window, on by default: while a frame is on
    /// its way only where the pointer got to is kept, and `on_mouse`, `on_mouse_event`,
    /// `on_move`, `on_drag` and hover hear of it once, before that frame. Turn it off where every
    /// move counts, as in a drawing app.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.set_move_coalescing(false);
    /// # }
    /// ```
    pub fn set_move_coalescing(&mut self, on: bool) {
        self.tree.input.coalesce = on;
    }

    /// Goes back to the scale factor of the display.
    pub fn reset_scale_factor(&mut self) {
        self.tree.set_user_scale(None);
    }

    /// Calls `f` with the window size before the first frame and after each change. It is a draw hook,
    /// removed with `remove_on_draw`.
    ///
    /// ```
    /// # use yoru::{widgets::Rect, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let sidebar = Rect::new(Size::Px(240.0), Size::Fill, Color::hex(0x181A20)).build(ui);
    /// ui.on_resize(move |ui, window| {
    ///     if let Some(mut frame) = ui.frame_mut(sidebar) {
    ///         frame.visible = window.x() > 600.0;
    ///     }
    /// });
    /// # }
    /// ```
    pub fn on_resize<F: FnMut(&mut Ui, Vec2) + 'static>(&mut self, mut f: F) -> HookId {
        let mut last = None;
        self.add_on_draw(move |ui| {
            let window = ui.window_size();
            if last != Some(window.get()) {
                last = Some(window.get());
                f(ui, window);
            }
        })
    }

    /// Whether the system is set to light or dark. `None` before the window exists, and where winit
    /// cannot tell, which is on Linux.
    pub fn system_theme(&self) -> Option<Theme> {
        self.tree.window.theme
    }

    /// Calls `f` with the theme of the system before the first frame and after each change. Where
    /// `system_theme` is `None` it is never called, so build with the colors that should be there
    /// without it. It is a draw hook, removed with `remove_on_draw`.
    ///
    /// ```
    /// # use yoru::{Theme, widgets::Rect, utils::{Color, Size}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let page = Rect::new(Size::Fill, Size::Fill, Color::hex(0x181A20)).build(ui);
    /// ui.on_system_theme(move |ui, theme| {
    ///     if let Some(mut frame) = ui.frame_mut(page) {
    ///         frame.style.color = match theme {
    ///             Theme::Dark => Color::hex(0x181A20),
    ///             Theme::Light => Color::hex(0xF4F4F6),
    ///         };
    ///     }
    /// });
    /// # }
    /// ```
    pub fn on_system_theme<F: FnMut(&mut Ui, Theme) + 'static>(&mut self, mut f: F) -> HookId {
        let mut last = None;
        self.add_on_draw(move |ui| {
            let theme = ui.system_theme();
            if theme != last
                && let Some(theme) = theme
            {
                last = Some(theme);
                f(ui, theme);
            }
        })
    }

    /// How far a node's content is scrolled.
    pub fn scroll_of(&self, id: impl Into<NodeId>) -> Option<Vec2> {
        let id = id.into();
        Some(self.tree.nodes.get(id)?.element.geometry().scroll)
    }

    /// The size a node would take if nothing constrained it, as `Size::Auto` uses. Text is
    /// measured once the window exists, and is empty before.
    pub fn wanted_size(&mut self, id: impl Into<NodeId>) -> Option<Vec2> {
        let id = id.into();
        let tree = &mut *self.tree;
        let node = tree.nodes.get(id)?;
        Some(tree.nodes.wanted_of(node, tree.gpu.as_mut()))
    }

    /// Scrolls a node without measuring it again. The next frame keeps the position inside the
    /// content.
    ///
    /// Layout keeps it within the content, so a huge value goes to the end:
    ///
    /// ```
    /// # use yoru::{widgets::{Panel, Rect}, utils::{Color, Size, Vec2}};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let page = Panel::new(Size::Px(200.0), Size::Px(200.0), Color::hex(0x181A20))
    ///     .scrollable(true)
    ///     .build(ui, |ui| {
    ///         Rect::new(Size::Fill, Size::Px(900.0), Color::hex(0xFFB454)).build(ui);
    ///     });
    ///
    /// ui.set_scroll(page, (0.0, f32::MAX));
    /// # }
    /// ```
    pub fn set_scroll(&mut self, id: impl Into<NodeId>, scroll: impl Into<Vec2>) {
        let id = id.into();
        let Some(node) = self.tree.nodes.get_mut(id) else {
            return;
        };
        node.element.geometry_mut().scroll = scroll.into().max(Vec2::ZERO);
        self.tree.nodes.repaint(id);
    }

    /// Scrolls everything a node is in just far enough to show it. The next layout does it, so it
    /// also works for a node that was only just added. What is larger than the view is shown from
    /// its start, and a hidden node is not scrolled to. Of several calls before a frame the last
    /// one counts.
    ///
    /// ```
    /// # use yoru::{widgets::{ScrollArea, Text}, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let chat = ScrollArea::new(Size::Px(320.0), Size::Px(200.0)).build(ui, |_| {});
    ///
    /// chat.add(ui, |ui| {
    ///     let message = Text::new("hello").build(ui);
    ///     ui.scroll_to(message);
    /// });
    /// # }
    /// ```
    pub fn scroll_to(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        self.reveal(id.into(), false)
    }

    /// `scroll_to`, but it goes to the top of what it is in, also when it is in view already: for
    /// a jump to a section. Near the end of the content it goes as far up as that allows.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui, heading: yoru::NodeId) {
    /// let _ = ui.scroll_to_top(heading);
    /// # }
    /// ```
    pub fn scroll_to_top(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        self.reveal(id.into(), true)
    }

    fn reveal(&mut self, id: NodeId, top: bool) -> Result<(), UiError> {
        if self.is_stale(id) {
            return Err(UiError::NoNode);
        }
        self.tree.nodes.reveal = Some((id, top));
        self.tree.nodes.repaint(id);
        Ok(())
    }

    /// Where `scroll_to` would scroll the nearest scrolling node around `id`, without doing it: what
    /// to give `set_scroll`. It is the current scroll if `id` is in view already. `None` if nothing
    /// around it scrolls, for a hidden or removed node, and before the window exists.
    ///
    /// Scrolling there smoothly:
    ///
    /// ```
    /// # use yoru::{NodeId, utils::Ease};
    /// # use std::time::Duration;
    /// # fn demo(ui: &mut yoru::Ui, page: NodeId, row: NodeId) {
    /// if let (Some(from), Some(to)) = (ui.scroll_of(page), ui.scroll_offset_at(row)) {
    ///     ui.animate(page, Duration::from_millis(200), Ease::Out, move |ui, page, t| {
    ///         ui.set_scroll(page, from.lerp(to, t));
    ///     });
    /// }
    /// # }
    /// ```
    pub fn scroll_offset_at(&mut self, id: impl Into<NodeId>) -> Option<Vec2> {
        self.offset_at(id.into(), false)
    }

    /// `scroll_offset_at` for `scroll_to_top`, to go there smoothly.
    pub fn scroll_offset_at_top(&mut self, id: impl Into<NodeId>) -> Option<Vec2> {
        self.offset_at(id.into(), true)
    }

    fn offset_at(&mut self, id: NodeId, top: bool) -> Option<Vec2> {
        if !self.is_shown(id) {
            return None;
        }
        let tree = &mut *self.tree;
        scroll_for(&mut tree.nodes, tree.gpu.as_mut()?, id, top)
    }

    /// Frees the GPU pages that hold no image now, without waiting for them to time out, and
    /// returns how many bytes that gave back.
    pub fn shrink_memory(&mut self) -> usize {
        self.tree.gpu.as_mut().map_or(0, |gpu| gpu.shrink_images())
    }

    /// Removes everything under a node.
    ///
    /// Rebuilding a list after its data changed:
    ///
    /// ```
    /// # use yoru::{layout::StackLayout, widgets::Text, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let rows = ui.stack(StackLayout::vertical(Size::Fill, Size::Auto), |_| {});
    ///
    /// ui.clear_children(rows);
    /// ui.child_of(rows, |ui| {
    ///     for name in ["milk", "eggs"] {
    ///         Text::new(name).build(ui);
    ///     }
    /// });
    /// # }
    /// ```
    pub fn clear_children(&mut self, id: impl Into<NodeId>) -> Result<(), UiError> {
        let id = id.into();
        self.tree
            .clear_children(id)
            .then_some(())
            .ok_or(UiError::NoNode)
    }

    /// Draws again on the next frame, for a change nothing is told about, such as what a `Canvas`
    /// shows. It does not lay out again.
    pub fn repaint(&mut self, id: impl Into<NodeId>) {
        let id = id.into();
        self.tree.nodes.repaint(id);
    }

    /// The GPU device and queue the window draws with, to make textures for
    /// `Image::set_gpu_texture`. `None` before the window opened.
    pub fn gpu(&self) -> Option<(wgpu::Device, wgpu::Queue)> {
        self.tree.gpu.as_ref().map(|gpu| gpu.device())
    }

    /// Lays the tree out and draws it again on the next frame.
    pub fn relayout(&mut self) {
        self.tree.nodes.relayout_mutator();
    }

    /// Keeps `state` in the window and returns a `SharedState` to it, with its `id` for later.
    /// Handlers can use the id without an `Rc` or a `RefCell`: it is `Copy`, and `state_mut` lends
    /// the state to one place at a time. Drop the `SharedState` first, or keep it, as `state_mut`
    /// finds nothing while it is around.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let count = ui.add_state(0).id;
    /// *ui.state_mut::<i32>(count).unwrap() += 1;
    /// assert_eq!(*ui.state_mut::<i32>(count).unwrap(), 1);
    /// ui.remove_state(count);
    /// # }
    /// ```
    pub fn add_state<T: 'static>(&mut self, state: T) -> SharedState<T> {
        self.tree.add_state(state)
    }

    /// The state to change, see `add_state`. The `Ui` stays borrowed while it is held. `None` if
    /// it was removed, is not a `T`, or a handle from `shared_state` is still around.
    pub fn state_mut<T: 'static>(&mut self, id: StateId) -> Option<State<'_, T>> {
        self.tree.state_mut(id)
    }

    /// The state as a `SharedState`, a handle that borrows at runtime like a `RefCell`, to keep in a closure that reads it too often for a
    /// lookup each time. While the handle lives, `state_mut` finds nothing.
    ///
    /// ```
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let id = ui.add_state(0).id;
    /// let shared = ui.shared_state::<i32>(id).unwrap();
    /// *shared.borrow_mut() += 1;
    /// drop(shared);
    /// assert_eq!(*ui.state_mut::<i32>(id).unwrap(), 1);
    /// # }
    /// ```
    pub fn shared_state<T: 'static>(&mut self, id: StateId) -> Option<SharedState<T>> {
        self.tree.shared_state(id)
    }

    /// Drops a state. False if it was already removed. A handle from `shared_state` keeps the
    /// value alive until it is dropped.
    pub fn remove_state(&mut self, id: StateId) -> Result<(), UiError> {
        self.tree
            .remove_state(id)
            .then_some(())
            .ok_or(UiError::NoState)
    }
}

/// A size of ours as winit takes it.
fn logical(size: Vec2) -> winit::dpi::Size {
    winit::dpi::LogicalSize::new(size.x(), size.y()).into()
}
