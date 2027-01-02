//! Looks that several elements have in common, changed in one place.
//!
//! A window keeps them in an arena. Nothing is looked up as it paints: a change is written into the
//! elements that are attached, and only those are walked.

use std::{any::Any, cell::RefCell, rc::Rc};

use crate::{
    NodeId, Ui, UiError,
    raw_elements::{frame, text},
    utils::{Backdrop, Color, Cursor},
};

/// A look that elements are attached to, made by `Ui::create_shared`. Like a `NodeId` it is `Copy`
/// and of one window, and finds nothing once it is removed.
///
/// It has parts, each set on its own. A frame takes the frame style, the stops, the backdrop and
/// the cursor, a text takes the text style and the cursor. A part that was never set is left as the
/// element has it.
///
/// Widgets work out their own colors, such as under the mouse, so writing into their frames would
/// not last. Attach them with [`attach_widget`](Self::attach_widget) and give their style to
/// [`set_value`](Self::set_value).
///
/// ```
/// # use yoru::{utils::{Backdrop, Color, Size}, widgets::{Rect, Slider, SliderStyle}};
/// # fn demo(ui: &mut yoru::Ui) -> Result<(), yoru::UiError> {
/// let card = ui.create_shared();
/// card.set_backdrop(ui, Backdrop::blur(14.0))?;
/// let (left, right) = (
///     Rect::new(Size::Px(80.0), Size::Px(80.0), Color::rgba(0, 0, 0, 60)).build(ui),
///     Rect::new(Size::Px(80.0), Size::Px(80.0), Color::rgba(0, 0, 0, 60)).build(ui),
/// );
/// card.attach(ui, left)?;
/// card.attach(ui, right)?;
/// // both are blurred more from the next frame on
/// card.set_backdrop(ui, Backdrop::blur(28.0))?;
///
/// let sliders = ui.create_shared();
/// let volume = Slider::new(200.0).build(ui);
/// sliders.attach_widget(ui, &volume)?;
/// sliders.set_value(ui, SliderStyle::default())?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Shared {
    index: u32,
    generation: u32,
}

/// A widget that can be restyled, which [`Shared::attach_widget`] takes. The handles of `yoru` and
/// `yoru-glass` are, and a widget of your own can be.
pub trait Styled: Clone + 'static {
    type Style: 'static;

    /// The element the widget goes away with. `None` for one that has none, which is attached until
    /// the shared look is removed.
    fn node(&self) -> Option<NodeId>;

    fn apply(&self, ui: &mut Ui, style: &Self::Style);
}

/// The parts that go into frames and texts. `None` is one that was never set.
#[derive(Clone, Default)]
struct Look {
    style: Option<frame::Style>,
    text: Option<text::Style>,
    backdrop: Option<Option<Backdrop>>,
    stops: Option<Option<Vec<(f32, Color)>>>,
    cursor: Option<Option<Cursor>>,
}

impl Look {
    /// Takes the parts that `new` has. Whether any of them is another than before.
    fn take(&mut self, new: &Self) -> bool {
        fn part<T: Clone + PartialEq>(old: &mut Option<T>, new: &Option<T>) -> bool {
            let differs = new.is_some() && old != new;
            if differs {
                old.clone_from(new);
            }
            differs
        }
        // each has to run
        part(&mut self.style, &new.style)
            | part(&mut self.text, &new.text)
            | part(&mut self.backdrop, &new.backdrop)
            | part(&mut self.stops, &new.stops)
            | part(&mut self.cursor, &new.cursor)
    }

    fn write(&self, ui: &mut Ui, node: NodeId) {
        if let Some(mut frame) = ui.frame_mut(node) {
            if let Some(style) = self.style {
                frame.style = style;
            }
            if let Some(backdrop) = self.backdrop {
                frame.backdrop = backdrop.map(Box::new);
            }
            if let Some(stops) = &self.stops {
                frame.stops = stops.clone().map(Box::new);
            }
            if let Some(cursor) = self.cursor {
                frame.cursor = cursor;
            }
        } else if let Some(mut text) = ui.text_mut(node) {
            if let Some(style) = self.text {
                text.style = style;
            }
            if let Some(cursor) = self.cursor {
                text.cursor = cursor;
            }
        }
    }
}

type Apply = Rc<RefCell<dyn FnMut(&mut Ui, &dyn Any)>>;

#[derive(Default)]
struct Entry {
    look: Look,
    value: Option<Rc<dyn Any>>,
    /// Frames and texts that take the look.
    elements: Vec<NodeId>,
    /// What applies the value itself.
    users: Vec<(Option<NodeId>, Apply)>,
}

#[derive(Default)]
struct Slot {
    generation: u32,
    entry: Option<Entry>,
}

/// The shared looks of one window.
#[derive(Default)]
pub(crate) struct Shareds {
    slots: Vec<Slot>,
    free: Vec<u32>,
    /// The generation new slots start at, so ids from another window do not match.
    floor: u32,
}

impl Shareds {
    pub fn starting_at(generation: u32) -> Self {
        Self {
            floor: generation,
            ..Self::default()
        }
    }

    fn add(&mut self) -> Shared {
        let index = self.free.pop().unwrap_or_else(|| {
            let index = u32::try_from(self.slots.len()).expect("too many shared looks");
            self.slots.push(Slot {
                generation: self.floor,
                entry: None,
            });
            index
        });
        let slot = &mut self.slots[index as usize];
        slot.entry = Some(Entry::default());
        Shared {
            index,
            generation: slot.generation,
        }
    }

    fn get(&mut self, id: Shared) -> Result<&mut Entry, UiError> {
        self.slots
            .get_mut(id.index as usize)
            .filter(|slot| slot.generation == id.generation)
            .and_then(|slot| slot.entry.as_mut())
            .ok_or(UiError::NoShared)
    }

    fn remove(&mut self, id: Shared) -> Result<(), UiError> {
        self.get(id)?;
        let slot = &mut self.slots[id.index as usize];
        slot.entry = None;
        // a slot that ran out of generations is retired, so an old id can never match again
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(id.index);
        }
        Ok(())
    }
}

/// Drops what was removed, but only when the vec is about to grow, so attaching stays cheap.
fn make_room<T>(ui: &Ui, list: &mut Vec<T>, node: impl Fn(&T) -> Option<NodeId>) {
    if list.len() == list.capacity() {
        list.retain(|item| node(item).is_none_or(|node| !ui.is_stale(node)));
    }
}

impl Ui<'_> {
    /// A look for elements to have in common, see [`Shared`].
    pub fn create_shared(&mut self) -> Shared {
        self.shareds().add()
    }

    /// What is attached keeps the look it has.
    pub fn remove_shared(&mut self, shared: Shared) -> Result<(), UiError> {
        self.shareds().remove(shared)
    }
}

impl Shared {
    /// The style of the attached frames, all of it: the shape and the gradient too.
    pub fn set_style_frame(self, ui: &mut Ui, style: frame::Style) -> Result<(), UiError> {
        self.change(
            ui,
            Look {
                style: Some(style),
                ..Look::default()
            },
        )
    }

    /// The style of the attached texts.
    pub fn set_style_text(self, ui: &mut Ui, style: text::Style) -> Result<(), UiError> {
        self.change(
            ui,
            Look {
                text: Some(style),
                ..Look::default()
            },
        )
    }

    /// `None` takes the backdrop of the attached frames away.
    pub fn set_backdrop(
        self,
        ui: &mut Ui,
        backdrop: impl Into<Option<Backdrop>>,
    ) -> Result<(), UiError> {
        self.change(
            ui,
            Look {
                backdrop: Some(backdrop.into()),
                ..Look::default()
            },
        )
    }

    /// The colors between the two ends of the gradient of the attached frames, by position from 0
    /// to 1. `None` takes them away.
    pub fn set_stops(
        self,
        ui: &mut Ui,
        stops: impl Into<Option<Vec<(f32, Color)>>>,
    ) -> Result<(), UiError> {
        let mut stops = stops.into();
        if let Some(stops) = &mut stops {
            stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        self.change(
            ui,
            Look {
                stops: Some(stops),
                ..Look::default()
            },
        )
    }

    /// The mouse cursor over the attached elements.
    pub fn set_cursor(self, ui: &mut Ui, cursor: impl Into<Option<Cursor>>) -> Result<(), UiError> {
        self.change(
            ui,
            Look {
                cursor: Some(cursor.into()),
                ..Look::default()
            },
        )
    }

    /// Anything else, such as the style of a widget. What was attached with
    /// [`attach_with`](Self::attach_with) for its type runs now.
    pub fn set_value<T: 'static>(self, ui: &mut Ui, value: T) -> Result<(), UiError> {
        let value: Rc<dyn Any> = Rc::new(value);
        let entry = ui.shareds().get(self)?;
        entry.value = Some(value.clone());
        let mut users = std::mem::take(&mut entry.users);
        users.retain(|user| user.0.is_none_or(|node| !ui.is_stale(node)));
        // a copy runs, as they may attach or detach
        ui.shareds().get(self)?.users = users.clone();
        for (_, apply) in users {
            // one that sets the value it is running for is not run inside of itself
            if let Ok(mut apply) = apply.try_borrow_mut() {
                apply(ui, &*value);
            }
        }
        Ok(())
    }

    /// Gives a frame or a text what is set now, and every later change.
    pub fn attach(self, ui: &mut Ui, element: impl Into<NodeId>) -> Result<(), UiError> {
        let node = element.into();
        if ui.is_stale(node) {
            return Err(UiError::NoNode);
        }
        if ui.frame_mut(node).is_none() && ui.text_mut(node).is_none() {
            return Err(UiError::Layout);
        }
        let entry = ui.shareds().get(self)?;
        let mut elements = std::mem::take(&mut entry.elements);
        let look = entry.look.clone();
        make_room(ui, &mut elements, |&node| Some(node));
        if !elements.contains(&node) {
            elements.push(node);
        }
        ui.shareds().get(self)?.elements = elements;
        look.write(ui, node);
        Ok(())
    }

    /// Runs `apply` with the value of [`set_value`](Self::set_value), now if there is one and then
    /// on every change, for as long as `node` is there. A value of another type than `T` is not for
    /// it.
    pub fn attach_with<T: 'static>(
        self,
        ui: &mut Ui,
        node: impl Into<NodeId>,
        apply: impl FnMut(&mut Ui, &T) + 'static,
    ) -> Result<(), UiError> {
        let node = node.into();
        if ui.is_stale(node) {
            return Err(UiError::NoNode);
        }
        self.add_user(ui, Some(node), apply)
    }

    /// Styles a widget with the value of [`set_value`](Self::set_value) of its kind of style, now
    /// and on every change. `detach` takes its [`node`](Styled::node).
    pub fn attach_widget<W: Styled>(self, ui: &mut Ui, widget: &W) -> Result<(), UiError> {
        let (node, widget) = (widget.node(), widget.clone());
        if node.is_some_and(|node| ui.is_stale(node)) {
            return Err(UiError::NoNode);
        }
        self.add_user(ui, node, move |ui, style| widget.apply(ui, style))
    }

    /// Lets go of an element, which keeps the look it has.
    pub fn detach(self, ui: &mut Ui, element: impl Into<NodeId>) -> Result<(), UiError> {
        let node = element.into();
        let entry = ui.shareds().get(self)?;
        entry.elements.retain(|&other| other != node);
        entry.users.retain(|user| user.0 != Some(node));
        Ok(())
    }

    fn add_user<T: 'static>(
        self,
        ui: &mut Ui,
        node: Option<NodeId>,
        mut apply: impl FnMut(&mut Ui, &T) + 'static,
    ) -> Result<(), UiError> {
        let apply: Apply = Rc::new(RefCell::new(move |ui: &mut Ui, value: &dyn Any| {
            if let Some(value) = value.downcast_ref() {
                apply(ui, value);
            }
        }));
        let entry = ui.shareds().get(self)?;
        let mut users = std::mem::take(&mut entry.users);
        let value = entry.value.clone();
        make_room(ui, &mut users, |user| user.0);
        users.push((node, apply.clone()));
        ui.shareds().get(self)?.users = users;
        if let Some(value) = value {
            (apply.borrow_mut())(ui, &*value);
        }
        Ok(())
    }

    fn change(self, ui: &mut Ui, new: Look) -> Result<(), UiError> {
        let entry = ui.shareds().get(self)?;
        if !entry.look.take(&new) {
            return Ok(());
        }
        let mut elements = std::mem::take(&mut entry.elements);
        elements.retain(|&node| !ui.is_stale(node));
        ui.shareds().get(self)?.elements = elements.clone();
        for node in elements {
            new.write(ui, node);
        }
        Ok(())
    }
}
