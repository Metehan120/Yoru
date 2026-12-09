//! What `Ui::frame_mut` and the like return. Each derefs to its element, so fields and methods are
//! used directly. Reading marks nothing. The first write lays the tree out again.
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
    raw_elements::{Geometry, frame::Frame, text::Text},
    renderer::render_tree::RenderTree,
};

macro_rules! element_mut {
    ($name:ident, $element:ty) => {
        #[doc = concat!("A [`", stringify!($element), "`] to read or change.")]
        pub struct $name<'a> {
            element: &'a mut $element,
            tree: &'a mut RenderTree,
            /// Set once `borrow_mut` has marked the tree.
            mutated: bool,
        }

        impl<'a> $name<'a> {
            pub(crate) const fn new(element: &'a mut $element, tree: &'a mut RenderTree) -> Self {
                Self {
                    element,
                    tree,
                    mutated: false,
                }
            }

            /// The element, without marking anything.
            pub fn borrow(&self) -> &$element {
                self.element
            }

            /// Marks the tree to be laid out and drawn again.
            pub fn relayout(&mut self) {
                self.tree.nodes.relayout_mutator();
            }

            /// Writes through this don't mark the tree. Call `Ui::relayout` if they should show.
            pub fn no_relayout(mut self) -> Self {
                self.mutated = true;
                self
            }

            /// The element to change. The first call marks the tree.
            pub fn borrow_mut(&mut self) -> &mut $element {
                if !self.mutated {
                    self.mutated = true;
                    self.tree.nodes.relayout_mutator();
                }
                self.element
            }
        }

        impl Deref for $name<'_> {
            type Target = $element;

            fn deref(&self) -> &$element {
                self.borrow()
            }
        }

        impl DerefMut for $name<'_> {
            fn deref_mut(&mut self) -> &mut $element {
                self.borrow_mut()
            }
        }
    };
}

element_mut!(FrameMut, Frame);
element_mut!(TextMut, Text);
element_mut!(StackMut, StackLayout);
element_mut!(GridMut, GridLayout);

/// A value in a handler that notes when it is written to. Reading does not count.
pub struct Tracked<'a, T> {
    value: &'a mut T,
    changed: &'a Cell<bool>,
}

/// The style a handler gets, see `Tracked`.
pub type StyleMut<'a, S> = Tracked<'a, S>;
/// The geometry a handler gets, see `Tracked`.
pub type GeometryMut<'a> = Tracked<'a, Geometry>;

impl<'a, T> Tracked<'a, T> {
    pub(crate) const fn new(value: &'a mut T, changed: &'a Cell<bool>) -> Self {
        Self { value, changed }
    }

    /// Lends it on, so it can be passed to a function and used again afterwards.
    pub fn reborrow(&mut self) -> Tracked<'_, T> {
        Tracked {
            value: &mut *self.value,
            changed: self.changed,
        }
    }
}

impl<T> Deref for Tracked<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        self.value
    }
}

impl<T> DerefMut for Tracked<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        self.changed.set(true);
        self.value
    }
}
