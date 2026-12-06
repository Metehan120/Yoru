use std::{cell::RefCell, rc::Rc};

use crate::{
    elements::{Geometry, NodeId},
    ui::Ui,
    utils::Size,
};

pub type DrawFn = Rc<RefCell<dyn FnMut(&mut Ui, NodeId)>>;

#[derive(Clone)]
pub struct OnDraw {
    pub(crate) f: DrawFn,
    pub(crate) geometry: Geometry,
}

impl OnDraw {
    pub fn new<F: FnMut(&mut Ui, NodeId) + 'static>(f: F) -> Self {
        Self {
            f: Rc::new(RefCell::new(f)),
            geometry: Geometry::new(Size::Px(0.0), Size::Px(0.0)),
        }
    }
}
