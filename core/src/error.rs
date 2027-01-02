//! Why something asked of a `Ui` was not done.

/// What the methods of `Ui` and of the handles return when they could not do what was asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum UiError {
    #[error("the node was removed")]
    NoNode,
    #[error("the shared look was removed, or is of another window")]
    NoShared,
    #[error("the color was removed, or is not one of this window to remove")]
    NoColor,
    #[error("only a frame or a text can do this, not a layout")]
    Layout,
    #[error("the node has no handlers, so it takes no input")]
    NoHandlers,
    #[error("the node has neither a key nor a click handler, so it cannot be focused")]
    NotFocusable,
    #[error("the node is not a frame")]
    NotFrame,
    #[error("the pixels do not match an image of {width}x{height}")]
    ImageSize { width: u32, height: u32 },
    #[error("no frame is being dragged")]
    NotDragging,
    #[error("the left button is not down")]
    ButtonUp,
    #[error("the desktop would not move the window")]
    WindowNotMoved,
}
