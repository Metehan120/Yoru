/// How an image is sized into its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Fit {
    /// Fills the frame, whatever that does to the proportions.
    #[default]
    Stretch,
    /// Fills the frame and keeps the proportions, cutting off what sticks out.
    Cover,
    /// Shows all of the image and keeps the proportions, which can leave room around it.
    Contain,
}
