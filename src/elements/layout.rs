use crate::elements::Geometry;
use crate::utils::Size;

macro_rules! layout {
    ($name:ident) => {
        pub struct $name {
            pub geometry: Geometry,
            pub gap: f32,
            pub visible: bool,
        }

        impl $name {
            pub const fn new(width: Size, height: Size) -> Self {
                Self {
                    geometry: Geometry::new(width, height),
                    gap: 0.0,
                    visible: true,
                }
            }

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
        }
    };
}

layout!(VerticalLayout);
layout!(HorizontalLayout);

pub struct GridLayout {
    pub geometry: Geometry,
    pub gap: f32,
    pub visible: bool,
    pub columns: usize,
    pub min_cell: Option<f32>,
}

impl GridLayout {
    pub const fn new(width: Size, height: Size) -> Self {
        Self {
            geometry: Geometry::new(width, height),
            gap: 0.0,
            visible: true,
            columns: 1,
            min_cell: None,
        }
    }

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

    pub fn columns(mut self, columns: usize) -> Self {
        self.columns = columns.max(1);
        self
    }

    pub fn min_cell(mut self, width: f32) -> Self {
        self.min_cell = Some(width);
        self
    }
}

impl GridLayout {
    pub fn columns_for(&self, width: f32) -> usize {
        match self.min_cell {
            Some(m) => (((width + self.gap) / (m + self.gap)) as usize).max(1),
            None => self.columns,
        }
    }
}
