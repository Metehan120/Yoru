//! Where the colors of the variables are kept: an arena of each window, and two more for the colors
//! of all windows.

use std::sync::{
    PoisonError, RwLock,
    atomic::{AtomicU32, Ordering},
};

use crate::utils::{
    BUILTIN_IDS, Color, ColorId, GENERATIONS, INDEX_BITS, toward_white,
};

#[derive(Default, Clone, Copy)]
struct Slot {
    generation: u32,
    color: Option<Color>,
}

/// The colors of the variables, in an arena as the one of the nodes: finding one is an array index.
/// The first slots are those of the built-in colors, which are only filled once they are set.
#[derive(Default)]
pub(crate) struct Colors {
    slots: Vec<Slot>,
    /// Slots of removed colors, used before the vec grows.
    free: Vec<u32>,
    /// The generation new slots start at.
    floor: u32,
}

impl Colors {
    const fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            floor: 0,
        }
    }

    /// An arena whose added colors start at `generation`, so ids from another window do not match.
    pub fn starting_at(generation: u32) -> Self {
        Self {
            floor: generation % GENERATIONS,
            ..Self::new()
        }
    }

    pub fn add(&mut self, color: Color) -> ColorId {
        let index = self.free.pop().unwrap_or_else(|| {
            let index = self.slots.len().max(BUILTIN_IDS as usize);
            assert!(index < 1 << INDEX_BITS, "too many colors");
            self.slots.resize(index, Slot::default());
            self.slots.push(Slot {
                generation: self.floor,
                color: None,
            });
            index as u32
        });
        let slot = &mut self.slots[index as usize];
        slot.color = Some(color);
        ColorId {
            index,
            generation: slot.generation,
            fallback: color,
        }
    }

    /// Whether there was a color to remove.
    pub fn remove(&mut self, color: ColorId) -> bool {
        // the built-in ones are not of this arena to remove
        if color.index < BUILTIN_IDS {
            return false;
        }
        let slot = self.slots.get_mut(color.index as usize);
        let Some(slot) =
            slot.filter(|slot| slot.generation == color.generation && slot.color.is_some())
        else {
            return false;
        };
        slot.color = None;
        // a slot that ran out of generations is retired, so an old id can never match again
        if slot.generation + 1 < GENERATIONS {
            slot.generation += 1;
            self.free.push(color.index);
        }
        true
    }

    /// `None` goes back to the fallback. The id of a removed color is left.
    pub fn set(&mut self, id: u32, color: Option<Color>) {
        let (index, generation) = place(id);
        if index >= self.slots.len() {
            // past the built-in ones, slots are only made by `add`
            if index >= BUILTIN_IDS as usize || color.is_none() {
                return;
            }
            self.slots.resize(index + 1, Slot::default());
        }
        let slot = &mut self.slots[index];
        if slot.generation == generation {
            slot.color = color;
        }
    }

    fn own(&self, id: u32) -> Option<Color> {
        let (index, generation) = place(id);
        let slot = self.slots.get(index)?;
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
        let next = || color.0[2].to_bits().checked_sub(1);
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

/// The slot of an id and its generation.
const fn place(id: u32) -> (usize, u32) {
    ((id & ((1 << INDEX_BITS) - 1)) as usize, id >> INDEX_BITS)
}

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
pub fn set_global_colors(layer: ColorLayer, colors: impl IntoIterator<Item = (ColorId, Color)>) {
    let mut new = Colors::new();
    for (id, color) in colors {
        new.set(id.number(), Some(color));
    }
    GLOBAL.write().unwrap_or_else(PoisonError::into_inner)[layer as usize] = new;
    GLOBAL_VERSION.fetch_add(1, Ordering::Release);
}

pub(crate) fn global_version() -> u32 {
    GLOBAL_VERSION.load(Ordering::Acquire)
}
