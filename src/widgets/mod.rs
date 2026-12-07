macro_rules! frame_methods {
    () => {
        pub fn at(mut self, offset: $crate::utils::Vec2) -> Self {
            self.frame = self.frame.at(offset);
            self
        }

        pub fn visible(mut self, visible: bool) -> Self {
            self.frame = self.frame.visible(visible);
            self
        }

        pub fn change_cursor(mut self, cursor: $crate::utils::Cursor) -> Self {
            self.frame.cursor = Some(cursor);
            self
        }

        pub fn border(mut self, width: f32, color: $crate::utils::Color) -> Self {
            self.frame = self.frame.border(width, color);
            self
        }

        pub fn shadow(
            mut self,
            offset: $crate::utils::Vec2,
            blur: f32,
            color: $crate::utils::Color,
        ) -> Self {
            self.frame = self.frame.shadow(offset, blur, color);
            self
        }

        pub fn gradient(mut self, to: $crate::utils::Color, angle: f32) -> Self {
            self.frame = self.frame.gradient(to, angle);
            self
        }

        pub fn on_click<F: FnMut(&mut $crate::Ui) + 'static>(mut self, mut f: F) -> Self {
            self.frame.set_on_click(move |ui, _| f(ui));
            self
        }

        pub fn on_mouse<
            F: FnMut(
                    &mut $crate::Ui,
                    $crate::raw_elements::NodeId,
                    &$crate::raw_elements::MouseEvent,
                ) + 'static,
        >(
            mut self,
            f: F,
        ) -> Self {
            self.frame.set_on_mouse(f);
            self
        }

        pub fn into_frame(self) -> $crate::raw_elements::frame::Frame {
            self.frame
        }
    };
}

macro_rules! rounded_methods {
    () => {
        pub fn radius(mut self, radius: u32) -> Self {
            self.frame = self.frame.radius(radius);
            self
        }

        pub fn corners(
            mut self,
            top_left: u32,
            top_right: u32,
            bottom_right: u32,
            bottom_left: u32,
        ) -> Self {
            self.frame = self
                .frame
                .corners(top_left, top_right, bottom_right, bottom_left);
            self
        }

        pub fn circle(mut self) -> Self {
            self.frame = self.frame.circle();
            self
        }
    };
}

#[macro_use]
mod common;
mod button;
mod checkbox;
mod dropdown;
mod hover_area;
mod image;
mod panel;
mod progress_bar;
mod shapes;
mod slider;
mod tabs;
mod text;
mod text_input;
mod toggle;
mod virtual_list;
pub use {
    button::*,
    checkbox::*,
    dropdown::{Dropdown, DropdownHandle, DropdownStyle},
    hover_area::*,
    image::*,
    panel::*,
    progress_bar::*,
    shapes::*,
    slider::*,
    tabs::*,
    text::*,
    text_input::*,
    toggle::*,
    virtual_list::*,
};
