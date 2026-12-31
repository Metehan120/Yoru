//! Where the colors given for variables are kept: arenas, one for each space of ids, and two more
//! for the colors of all windows.

use std::sync::{
    PoisonError, RwLock,
    atomic::{AtomicU32, Ordering},
};

use crate::utils::{Color, ColorId, SPACE, SPACES, toward_white};

/// The space of the colors made at runtime.
const RUNTIME: usize = 4;
/// A runtime id has its slot below this bit, and the generation above.
const GENERATION: u32 = 12;

#[derive(Default, Clone, Copy)]
struct Slot {
    color: Option<Color>,
    generation: u8,
}

/// The colors given for the variables, in arenas: finding one is an array index.
#[derive(Default)]
pub(crate) struct Colors {
    spaces: [Vec<Slot>; SPACES],
    /// Removed runtime slots.
    free: Vec<u32>,
}

/// The space of an id, its slot in it, and its generation.
fn place(id: u32) -> (usize, usize, u8) {
    let (space, mut index) = ((id >> SPACE) as usize, id & ((1 << SPACE) - 1));
    let mut generation = 0;
    if space == RUNTIME {
        generation = (index >> GENERATION) as u8;
        index &= (1 << GENERATION) - 1;
    }
    (space, index as usize, generation)
}

impl Colors {
    const fn new() -> Self {
        Self {
            spaces: [const { Vec::new() }; SPACES],
            free: Vec::new(),
        }
    }

    pub fn add(&mut self, color: Color) -> ColorId {
        let slots = &mut self.spaces[RUNTIME];
        let index = self.free.pop().unwrap_or_else(|| {
            assert!(slots.len() < 1 << GENERATION, "too many colors");
            slots.push(Slot::default());
            slots.len() as u32 - 1
        });
        let slot = &mut slots[index as usize];
        slot.color = Some(color);
        let id = (RUNTIME as u32) << SPACE | u32::from(slot.generation) << GENERATION | index;
        ColorId {
            id,
            fallback: color,
        }
    }

    /// Whether there was a color to remove.
    pub fn remove(&mut self, color: ColorId) -> bool {
        let (_, index, generation) = place(color.id);
        let slot = self.spaces[RUNTIME].get_mut(index);
        let Some(slot) = slot.filter(|slot| slot.generation == generation && slot.color.is_some())
        else {
            return false;
        };
        slot.color = None;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index as u32);
        true
    }

    /// `None` goes back to the fallback. An id that nothing can have, or of a removed color, is
    /// left.
    pub fn set(&mut self, id: u32, color: Option<Color>) {
        let (space, index, generation) = place(id);
        let Some(slots) = self.spaces.get_mut(space) else {
            return;
        };
        if index >= slots.len() {
            // runtime slots are only made by `add`
            if space == RUNTIME || color.is_none() {
                return;
            }
            slots.resize(index + 1, Slot::default());
        }
        if slots[index].generation == generation {
            slots[index].color = color;
        }
    }

    fn own(&self, id: u32) -> Option<Color> {
        let (space, index, generation) = place(id);
        let slot = self.spaces.get(space)?.get(index)?;
        slot.color.filter(|_| slot.generation == generation)
    }

    /// The window's color for `id`, or else a global one.
    fn find(&self, id: u32) -> Option<Color> {
        self.own(id).or_else(|| {
            if global_version() == 0 {
                return None;
            }
            let layers = GLOBAL.read().unwrap_or_else(PoisonError::into_inner);
            layers.iter().find_map(|colors| colors.own(id))
        })
    }

    /// The color to draw, which is never a variable.
    #[inline]
    pub fn get(&self, color: Color) -> Color {
        self.resolve(color, MOST_STEPS)
    }

    /// What was given for `id`, ready to draw.
    pub fn set_to(&self, id: u32) -> Option<Color> {
        self.find(id).map(|color| self.get(color))
    }

    /// A variable is what was given for its id, else for the id it falls back to, else its own
    /// fallback. `steps` ends variables that were given each other.
    fn resolve(&self, color: Color, steps: u32) -> Color {
        let Some(id) = color.id() else {
            return color;
        };
        let next = || (color.0[2] as u32).checked_sub(1);
        let found = (steps > 0)
            .then(|| self.find(id).or_else(|| self.find(next()?)))
            .flatten();
        let mut shown = match found {
            Some(found) => self.resolve(found, steps - 1).get_color(),
            None => color.fallback(),
        };
        if let Some(alpha) = color.own_alpha() {
            shown[3] = alpha;
        }
        Color(toward_white(shown, color.lightened()))
    }
}

const MOST_STEPS: u32 = 8;

/// What every window has for the variables it has no color of its own for.
static GLOBAL: RwLock<[Colors; 2]> = RwLock::new([Colors::new(), Colors::new()]);
/// Counts the calls of `set_global_colors`, so windows can tell, and 0 spares them the lock.
static GLOBAL_VERSION: AtomicU32 = AtomicU32::new(0);

/// Which of the two sets of global colors to give, so that one does not take the place of the
/// other. Where both have an id, `Glass` goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLayer {
    Glass,
    Widgets,
}

/// Gives variables colors for all windows, in place of what this layer had before. `Ui::set_color`
/// of a window goes over these. Call it on the UI thread, before the app runs or from a handler.
pub fn set_global_colors(layer: ColorLayer, colors: impl IntoIterator<Item = (u32, Color)>) {
    let mut new = Colors::new();
    for (id, color) in colors {
        new.set(id, Some(color));
    }
    GLOBAL.write().unwrap_or_else(PoisonError::into_inner)[layer as usize] = new;
    GLOBAL_VERSION.fetch_add(1, Ordering::Release);
}

pub(crate) fn global_version() -> u32 {
    GLOBAL_VERSION.load(Ordering::Acquire)
}
