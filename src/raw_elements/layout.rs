//! `StackLayout` and `GridLayout`, the elements that place their children, and the `Padding`,
//! alignment and justification they share.

use crate::raw_elements::Geometry;
use crate::utils::{Size, Vec2};

/// Space kept free inside a layout's edges.
///
/// ```
/// # use yoru::{layout::{Padding, StackLayout}, utils::Size};
/// # fn demo(ui: &mut yoru::Ui) {
/// let column = StackLayout::vertical(Size::Fill, Size::Fill).padding(8.0);
/// let wide = StackLayout::vertical(Size::Fill, Size::Fill).padding(Padding::symmetric(24.0, 8.0));
/// # }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Padding {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Padding {
    pub const ZERO: Self = Self::all(0.0);

    /// The same on every side.
    pub const fn all(v: f32) -> Self {
        Self::symmetric(v, v)
    }

    /// `x` on the left and right, `y` on the top and bottom.
    pub const fn symmetric(x: f32, y: f32) -> Self {
        Self {
            left: x,
            top: y,
            right: x,
            bottom: y,
        }
    }

    /// The width and height the padding takes up.
    pub(crate) fn total(&self) -> Vec2 {
        Vec2::new(self.left + self.right, self.top + self.bottom)
    }

    /// The box left inside a box.
    pub(crate) fn inside(&self, pos: Vec2, size: Vec2) -> (Vec2, Vec2) {
        let total = self.total();
        (
            pos + Vec2::new(self.left, self.top),
            (size - total).max(Vec2::ZERO),
        )
    }
}

impl From<f32> for Padding {
    fn from(v: f32) -> Self {
        Self::all(v)
    }
}

/// Where children sit across a stack: left to right in a column, top to bottom in a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
}

impl Align {
    /// How much of the leftover room goes before the child.
    pub(crate) fn factor(self) -> f32 {
        match self {
            Align::Start => 0.0,
            Align::Center => 0.5,
            Align::End => 1.0,
        }
    }
}

/// Where children sit along a stack when they leave room over. A `Fill` child takes all of it,
/// so this has no effect next to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    /// The room is shared out between the children.
    SpaceBetween,
}

/// The direction a stack places its children in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Horizontal,
    Vertical,
}

impl Axis {
    /// The two values as `(along the axis, across it)`.
    pub(crate) fn split<T>(self, width: T, height: T) -> (T, T) {
        match self {
            Axis::Horizontal => (width, height),
            Axis::Vertical => (height, width),
        }
    }

    pub(crate) fn main(self, v: Vec2) -> f32 {
        self.split(v.x(), v.y()).0
    }

    pub(crate) fn join(self, main: f32, cross: f32) -> Vec2 {
        let (x, y) = self.split(main, cross);
        Vec2::new(x, y)
    }
}

/// The builders every layout has.
macro_rules! layout_builders {
    () => {
        geometry_builders!();

        /// Space between children.
        pub fn gap(mut self, gap: f32) -> Self {
            self.gap = gap;
            self
        }

        pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
            self.padding = padding.into();
            self
        }
    };
}

/// A row or a column.
pub struct StackLayout {
    pub geometry: Geometry,
    pub axis: Axis,
    pub gap: f32,
    pub visible: bool,
    pub padding: Padding,
    pub align: Align,
    pub justify: Justify,
}

impl StackLayout {
    pub const fn new(axis: Axis, width: Size, height: Size) -> Self {
        Self {
            geometry: Geometry::new(width, height),
            axis,
            gap: 0.0,
            visible: true,
            padding: Padding::ZERO,
            align: Align::Start,
            justify: Justify::Start,
        }
    }

    pub const fn vertical(width: Size, height: Size) -> Self {
        Self::new(Axis::Vertical, width, height)
    }

    pub const fn horizontal(width: Size, height: Size) -> Self {
        Self::new(Axis::Horizontal, width, height)
    }

    layout_builders!();

    /// See `Align`.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// See `Justify`.
    ///
    /// One button at each end, both centered vertically:
    ///
    /// ```
    /// # use yoru::{layout::{Align, Justify, StackLayout}, utils::Size, widgets::Button};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// let toolbar = StackLayout::horizontal(Size::Fill, Size::Px(48.0))
    ///     .align(Align::Center)
    ///     .justify(Justify::SpaceBetween);
    /// ui.stack(toolbar, |ui| {
    ///     Button::new("Back", 80.0, 32.0).build(ui);
    ///     Button::new("Next", 80.0, 32.0).build(ui);
    /// });
    /// # }
    /// ```
    pub fn justify(mut self, justify: Justify) -> Self {
        self.justify = justify;
        self
    }
}

/// Children in equal columns, row by row.
pub struct GridLayout {
    pub geometry: Geometry,
    pub gap: f32,
    pub visible: bool,
    pub padding: Padding,
    pub columns: usize,
    pub min_cell: Option<f32>,
}

impl GridLayout {
    pub const fn new(width: Size, height: Size) -> Self {
        Self {
            geometry: Geometry::new(width, height),
            gap: 0.0,
            visible: true,
            padding: Padding::ZERO,
            columns: 1,
            min_cell: None,
        }
    }

    layout_builders!();

    /// A fixed number of columns, at least one.
    ///
    /// ```
    /// # use yoru::{layout::GridLayout, utils::Size};
    /// # fn demo(ui: &mut yoru::Ui) {
    /// ui.grid(GridLayout::new(Size::Fill, Size::Auto).columns(3), |_| {});
    /// # }
    /// ```
    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    /// As many columns as fit at this width or wider, instead of a fixed number.
    pub fn min_cell(mut self, width: f32) -> Self {
        self.min_cell = Some(width);
        self
    }

    /// How many columns fit in a grid `width` wide, padding included.
    pub fn columns_for(&self, width: f32) -> usize {
        match self.min_cell {
            Some(m) => {
                let inner = (width - self.padding.total().x()).max(0.0);
                (((inner + self.gap) / (m + self.gap)) as usize).max(1)
            }
            None => self.columns.max(1),
        }
    }
}
