/// How an animation's progress moves from 0 to 1.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ease {
    Linear,
    /// Starts slow.
    In,
    /// Ends slow.
    #[default]
    Out,
    InOut,
    /// Goes a bit past the end and comes back.
    Back,
}

impl Ease {
    /// The eased value of a progress from 0 to 1.
    pub fn apply(self, t: f32) -> f32 {
        let left = 1.0 - t;
        match self {
            Ease::Linear => t,
            Ease::In => t * t * t,
            Ease::Out => 1.0 - left * left * left,
            Ease::InOut if t < 0.5 => 4.0 * t * t * t,
            Ease::InOut => 1.0 - 4.0 * left * left * left,
            Ease::Back => {
                let past = 1.70158;
                1.0 - (past + 1.0) * left * left * left + past * left * left
            }
        }
    }
}
