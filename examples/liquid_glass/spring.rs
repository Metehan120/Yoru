//! Everything that moves is on a spring, so it can be sent somewhere else at any time and never
//! jumps.

#[derive(Clone, Copy)]
pub struct Spring {
    pub at: f32,
    pub speed: f32,
    pub to: f32,
    stiffness: f32,
    damping: f32,
}

impl Spring {
    fn new(at: f32, stiffness: f32, damping: f32) -> Self {
        Self {
            at,
            speed: 0.0,
            to: at,
            stiffness,
            damping,
        }
    }

    /// Goes past the end and swings back.
    pub fn bouncy(at: f32) -> Self {
        Self::new(at, 300.0, 19.0)
    }

    /// Gets there quickly, with hardly a swing.
    pub fn quick(at: f32) -> Self {
        Self::new(at, 420.0, 34.0)
    }

    /// Returns whether it still moves.
    pub fn step(&mut self, time: f32) -> bool {
        // in small steps, so it does the same at any frame rate
        let steps = (time * 480.0).ceil().max(1.0);
        let dt = time / steps;
        for _ in 0..steps as u32 {
            self.speed += ((self.to - self.at) * self.stiffness - self.speed * self.damping) * dt;
            self.at += self.speed * dt;
        }
        let moves = (self.to - self.at).abs() > 0.001 || self.speed.abs() > 0.01;
        if !moves {
            (self.at, self.speed) = (self.to, 0.0);
        }
        moves
    }
}
