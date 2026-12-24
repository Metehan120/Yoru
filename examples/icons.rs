//! Every icon that comes with Yoru. Click one to see its name.

use yoru::{
    App,
    layout::{GridLayout, StackLayout},
    utils::{Color, Icon, Size, Span},
    widgets::{Button, ButtonStyle, Panel, Text},
};

const BG: Color = Color::hex(0x0F1014);
const CARD: Color = Color::hex(0x181A20);
const HOVER: Color = Color::hex(0x2A2D38);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new()
        .set_app_title("icons")
        .set_window_size(860.0, 640.0);

    app.setup(|ui| {
        Panel::new(Size::Fill, Size::Fill, BG)
            .scrollable(true)
            .build(ui, |ui| {
                let column = StackLayout::vertical(Size::Fill, Size::Auto);
                ui.stack(column.gap(16.0).padding(24.0), |ui| {
                    let name = Text::new("Click an icon")
                        .font_size(20.0)
                        .width(Size::Px(400.0))
                        .build(ui);
                    Button::new("Save", 120.0, 40.0).icon(Icon::Save).build(ui);

                    let grid = GridLayout::new(Size::Fill, Size::Auto);
                    ui.grid(grid.min_cell(48.0).gap(8.0), |ui| {
                        for &icon in Icon::ALL {
                            Button::new("", 48.0, 48.0)
                                .icon(icon)
                                .style(ButtonStyle {
                                    background: CARD,
                                    hover: HOVER,
                                    text: Color::WHITE,
                                    font_size: 20.0,
                                    ..ButtonStyle::default()
                                })
                                .on_click(move |ui| {
                                    let label = Span::new(format!("  Icon::{icon:?}"));
                                    Text::set_rich(ui, name, [Span::icon(icon), label]);
                                })
                                .build(ui);
                        }
                    });
                });
            });
    });

    app.run()
}
