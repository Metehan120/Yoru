use crate::elements::Geometry;
use crate::utils::Size;

macro_rules! layout {
    ($name:ident) => {
        pub struct $name {
            pub geometry: Geometry,
            pub gap: f32,
        }

        impl $name {
            pub fn new(width: Size, height: Size) -> Self {
                Self {
                    geometry: Geometry::new(width, height),
                    gap: 0.0,
                }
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
