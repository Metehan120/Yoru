use crate::elements::Geometry;
use crate::utils::{Size, Vec2};

/// Space kept free inside a layout's edges.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Padding {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Padding {
    pub const ZERO: Self = Self::all(0.0);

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
            Vec2::new(pos.x() + self.left, pos.y() + self.top),
            Vec2::new(
                (size.x() - total.x()).max(0.0),
                (size.y() - total.y()).max(0.0),
            ),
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

/// The builders every layout has.
macro_rules! common {
    () => {
        pub const fn current_layer(&self) -> u16 {
            self.geometry.layer
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.visible = visible;
            self
        }

        pub fn gap(mut self, gap: f32) -> Self {
            self.gap = gap;
            self
        }

        pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
            self.padding = padding.into();
            self
        }

        /// The offset inside a parent frame. Parent layouts place their children themselves.
        pub fn at(mut self, offset: Vec2) -> Self {
            self.geometry.offset = offset;
            self
        }

        pub fn rotation(mut self, degrees: f32) -> Self {
            self.geometry.rotation = degrees;
            self
        }

        pub fn clip(mut self, clip: bool) -> Self {
            self.geometry.clip = clip;
            self
        }

        pub fn scrollable(mut self, scrollable: bool) -> Self {
            self.geometry.scrollable = scrollable;
            self
        }

        pub fn scroll_bar(mut self, scroll_bar: bool) -> Self {
            self.geometry.scroll_bar = scroll_bar;
            self
        }
    };
}

macro_rules! stack {
    ($name:ident) => {
        pub struct $name {
            pub geometry: Geometry,
            pub gap: f32,
            pub visible: bool,
            pub padding: Padding,
            pub align: Align,
            pub justify: Justify,
        }

        impl $name {
            pub const fn new(width: Size, height: Size) -> Self {
                Self {
                    geometry: Geometry::new(width, height),
                    gap: 0.0,
                    visible: true,
                    padding: Padding::ZERO,
                    align: Align::Start,
                    justify: Justify::Start,
                }
            }

            common!();

            pub fn align(mut self, align: Align) -> Self {
                self.align = align;
                self
            }

            pub fn justify(mut self, justify: Justify) -> Self {
                self.justify = justify;
                self
            }
        }
    };
}

stack!(VerticalLayout);
stack!(HorizontalLayout);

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

    common!();

    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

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
