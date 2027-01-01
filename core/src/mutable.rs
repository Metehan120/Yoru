//! What `Ui::frame_mut` and the like return. Each derefs to its element, so fields and methods are
//! used directly. Reading marks nothing. The first write lays the tree out again, unless it goes
//! through `borrow_mut_style` on a frame, which only repaints.
//!
//! # Aliasing
//!
//! A wrapper holds `&mut` to its element next to `&mut` to the tree that element lives in, made
//! with `unsafe`. This stays sound only while the wrapper never borrows a node through the tree,
//! so marking goes through `relayout_mutator`, which writes the flags and nothing else. The element
//! cannot move or be removed meanwhile, as the wrapper keeps the `Ui` borrowed.
//!
//! Miri reports no UB under Stacked Borrows or Tree Borrows for the `FrameMut` tests. The other
//! wrappers come from the same macro.

use std::{
    cell::Cell,
    ops::{Deref, DerefMut},
};

use crate::{
    layout::{GridLayout, StackLayout},
    raw_elements::{
        Geometry,
        frame::{self, Frame},
        text::{self, RawText},
    },
    renderer::render_tree::RenderTree,
};

macro_rules! element_mut {
    ($name:ident, $element:ty) => {
        #[doc = concat!("A [`", stringify!($element), "`] to read or change.")]
        pub struct $name<'a> {
            element: &'a mut $element,
            tree: &'a mut RenderTree,
            /// The most the tree has been marked for through this.
            marked: Change,
        }

        impl<'a> $name<'a> {
            pub(crate) const fn new(element: &'a mut $element, tree: &'a mut RenderTree) -> Self {
                Self {
                    element,
                    tree,
                    marked: Change::None,
                }
            }

            /// Marks the tree, unless this has already marked it for as much.
            #[inline(always)]
            fn mark(&mut self, asks: Change) {
                if asks > self.marked {
                    match asks {
                        Change::None => {}
                        Change::Paint => self.tree.nodes.repaint_mutator(),
                        Change::Layout => self.tree.nodes.relayout_mutator(),
                    }
                    self.marked = asks;
                }
            }

            /// The element, without marking anything.
            #[inline]
            pub fn borrow(&self) -> &$element {
                self.element
            }

            /// Marks the tree to be laid out and drawn again.
            #[inline]
            pub fn relayout(&mut self) {
                self.tree.nodes.relayout_mutator();
                self.marked = Change::Layout;
            }

            /// Writes through this don't mark the tree. Call `Ui::relayout` if they should show.
            pub fn no_relayout(mut self) -> Self {
                self.marked = Change::Layout;
                self
            }

            /// The element to change. The first call marks the tree to be laid out again.
            #[inline(always)]
            pub fn borrow_mut(&mut self) -> &mut $element {
                self.mark(Change::Layout);
                self.element
            }

            /// `borrow_mut_geometry`, for as long as the `Ui` is borrowed.
            pub(crate) fn into_geometry(mut self) -> &'a mut Geometry {
                self.mark(Change::Layout);
                &mut self.element.geometry
            }

            /// Only the geometry to change, which asks for a layout.
            #[inline(always)]
            pub fn borrow_mut_geometry(&mut self) -> &mut Geometry {
                self.mark(Change::Layout);
                &mut self.element.geometry
            }
        }

        impl Deref for $name<'_> {
            type Target = $element;

            #[inline]
            fn deref(&self) -> &$element {
                self.borrow()
            }
        }

        impl DerefMut for $name<'_> {
            #[inline(always)]
            fn deref_mut(&mut self) -> &mut $element {
                self.borrow_mut()
            }
        }
    };
    // for an element with a style, and what a write to it asks for
    ($name:ident, $element:ty, $style:ty, $asks:expr) => {
        element_mut!($name, $element);

        impl<'a> $name<'a> {
            /// To set handlers through: they change no size, so this only asks for a repaint,
            /// which finds the node under the cursor from then on.
            #[inline]
            pub(crate) fn for_handlers(&mut self) -> &mut $element {
                self.mark(Change::Paint);
                self.element
            }

            /// `borrow_mut_style`, for as long as the `Ui` is borrowed.
            pub(crate) fn into_style(mut self) -> &'a mut $style {
                self.mark($asks);
                &mut self.element.style
            }

            /// Only the style to change. A frame's asks for a repaint, which keeps the cached sizes,
            /// and a text's for a layout, since its size can change.
            #[inline(always)]
            pub fn borrow_mut_style(&mut self) -> &mut $style {
                self.mark($asks);
                &mut self.element.style
            }
        }
    };
}

element_mut!(FrameMut, Frame, frame::Style, Change::Paint);
// the font size changes the size of the text
element_mut!(TextMut, RawText, text::Style, Change::Layout);
element_mut!(StackMut, StackLayout);
element_mut!(GridMut, GridLayout);

/// An element of any kind to read or change, from `Ui::child_mut`.
pub enum ElementMut<'a> {
    Frame(FrameMut<'a>),
    Text(TextMut<'a>),
    Stack(StackMut<'a>),
    Grid(GridMut<'a>),
}

/// What a handler's writes ask for. The larger one wins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
pub(crate) enum Change {
    #[default]
    None,
    /// Draw again, with the cached sizes kept.
    Paint,
    /// Lay out again, with the cached sizes dropped.
    Layout,
}

/// A value in a handler that notes when it is written to, and how much that asks for. Reading does
/// not count. A geometry always asks for a layout. A frame's style only for a repaint, a text's
/// style for a layout too, since its size can change the size.
pub struct Tracked<'a, T> {
    value: &'a mut T,
    changed: &'a Cell<Change>,
    asks: Change,
}

/// The style a handler gets, see `Tracked`.
pub type StyleMut<'a, S> = Tracked<'a, S>;
/// The geometry a handler gets, see `Tracked`.
pub type GeometryMut<'a> = Tracked<'a, Geometry>;

impl<'a, T> Tracked<'a, T> {
    pub(crate) const fn new(value: &'a mut T, changed: &'a Cell<Change>, asks: Change) -> Self {
        Self {
            value,
            changed,
            asks,
        }
    }

    /// Lends it on, so it can be passed to a function and used again afterwards.
    #[inline]
    pub fn reborrow(&mut self) -> Tracked<'_, T> {
        Tracked {
            value: &mut *self.value,
            changed: self.changed,
            asks: self.asks,
        }
    }
}

impl<T> Deref for Tracked<'_, T> {
    type Target = T;

    #[inline]
    fn deref(&self) -> &T {
        self.value
    }
}

impl<T> DerefMut for Tracked<'_, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut T {
        self.changed.set(self.changed.get().max(self.asks));
        self.value
    }
}
