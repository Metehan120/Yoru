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
            pub fn new(width: Size, height: Size) -> Self {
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
