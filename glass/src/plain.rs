//! What of `yoru` has no glass look to take: shapes, images and the like, under `Plain` names so
//! an app on glass finds them here. They are the types of `yoru` themselves.
//!
//! ```
//! # use yoru_core::utils::{Color, Size};
//! # use yoru_glass::{PlainCircle, PlainRect};
//! # fn demo(ui: &mut yoru_core::Ui) {
//! PlainRect::new(Size::Px(120.0), Size::Px(40.0), Color::hex(0xFFB454))
//!     .radius(12)
//!     .build(ui);
//! PlainCircle::new(32.0, Color::WHITE).build(ui);
//! # }
//! ```

pub use yoru::widgets::{
    Canvas as PlainCanvas, Circle as PlainCircle, Ellipse as PlainEllipse,
    HoverArea as PlainHoverArea, HoverAreaStyle as PlainHoverAreaStyle, Image as PlainImage,
    Panel as PlainPanel, Polygon as PlainPolygon, Rect as PlainRect, Ring as PlainRing,
    Star as PlainStar, Text as PlainText, Triangle as PlainTriangle,
};
