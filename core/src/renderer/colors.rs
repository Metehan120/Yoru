//! Where the colors of the variables are kept: an arena of each window, and three more for the colors
//! of all windows.

use std::cell::{Cell, RefCell};

use crate::utils::{
    BUILTIN_IDS, Color, ColorId, EVERYWHERE, GENERATIONS, INDEX_BITS, toward_white,
};

#[derive(Default, Clone, Copy)]
struct Slot {
    generation: u32,
    /// Added and not removed. Never set for the built-in ones.
    live: bool,
    color: Option<Color>,
}

/// The colors of the variables, in an arena as the one of the nodes: finding one is an array index.
/// The first slots are those of the built-in colors, which are only filled once they are set.
#[derive(Default)]
pub(crate) struct Colors {
    slots: Vec<Slot>,
    /// What was given for the ids of `ColorId::new`, which are of no window.
    everywhere: Vec<Option<Color>>,
    /// Slots of removed colors, used before the vec grows.
    free: Vec<u32>,
    /// The generation new slots start at.
    floor: u32,
}

impl Colors {
    const fn new() -> Self {
        Self {
            slots: Vec::new(),
            everywhere: Vec::new(),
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
                live: false,
                color: None,
            });
            index as u32
        });
        let slot = &mut self.slots[index as usize];
        (slot.live, slot.color) = (true, Some(color));
        ColorId {
            index,
            generation: slot.generation,
            fallback: color,
        }
    }

    /// Whether there was a color to remove.
    pub fn remove(&mut self, color: ColorId) -> bool {
        // the built-in ones and those of all windows are not of this arena to remove
        if color.index < BUILTIN_IDS || color.generation == EVERYWHERE {
            return false;
        }
        let slot = self.slots.get_mut(color.index as usize);
        let Some(slot) = slot.filter(|slot| slot.live && slot.generation == color.generation)
        else {
            return false;
        };
        (slot.live, slot.color) = (false, None);
        // a slot that ran out of generations is retired, so an old id can never match again
        if slot.generation + 1 < GENERATIONS {
            slot.generation += 1;
            self.free.push(color.index);
        }
        true
    }

    /// `None` goes back to the fallback. Gives `None` if there is no such color, such as a removed
    /// one, or else whether this changed it.
    pub fn set(&mut self, id: u32, color: Option<Color>) -> Option<bool> {
        let (index, generation) = place(id);
        if generation == EVERYWHERE {
            if index >= self.everywhere.len() {
                self.everywhere.resize(index + 1, None);
            }
            let old = std::mem::replace(&mut self.everywhere[index], color);
            return Some(old != color);
        }
        let slot = if index >= BUILTIN_IDS as usize {
            // past the built-in ones, slots are only made by `add`
            let slot = self.slots.get_mut(index)?;
            Some(slot).filter(|slot| slot.live && slot.generation == generation)?
        } else {
            if generation != 0 {
                return None;
            }
            if index >= self.slots.len() {
                if color.is_none() {
                    return Some(false);
                }
                self.slots.resize(index + 1, Slot::default());
            }
            &mut self.slots[index]
        };
        Some(std::mem::replace(&mut slot.color, color) != color)
    }

    fn own(&self, id: u32) -> Option<Color> {
        let (index, generation) = place(id);
        if generation == EVERYWHERE {
            return *self.everywhere.get(index)?;
        }
        let slot = self.slots.get(index)?;
        slot.color.filter(|_| slot.generation == generation)
    }

    /// The window's color for `id`, or else a global one.
    fn find(&self, id: u32) -> Option<Color> {
        self.own(id).or_else(|| {
            if global_version() == 0 {
                return None;
            }
            GLOBAL.with_borrow(|layers| layers.iter().find_map(|colors| colors.own(id)))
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

thread_local! {
    /// What every window has for the variables it has no color of its own for. Of the UI thread, as
    /// the windows are.
    static GLOBAL: RefCell<[Colors; 3]> =
        const { RefCell::new([Colors::new(), Colors::new(), Colors::new()]) };
    /// Counts the changes of `GLOBAL`, so windows can tell.
    static GLOBAL_VERSION: Cell<u32> = const { Cell::new(0) };
}

fn change_global(layer: ColorLayer, change: impl FnOnce(&mut Colors)) {
    GLOBAL.with_borrow_mut(|layers| change(&mut layers[layer as usize]));
    GLOBAL_VERSION.set(GLOBAL_VERSION.get().wrapping_add(1));
}

/// Which of the sets of global colors to give, so that one does not take the place of another. Where
/// several have an id, the first of these goes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorLayer {
    /// The app's own, such as those of `ColorId::new`.
    App,
    /// What `GlobalGlassTheme` gives.
    Glass,
    /// What `GlobalWidgetTheme` gives.
    Widgets,
}

/// Gives variables colors for all windows, in place of what this layer had before. `Ui::set_color`
/// of a window goes over these. An id of `Ui::add_color` is only known to its window and is left
/// out: make one with `ColorId::new` instead. Call it on the UI thread, before the app runs or from a handler.
pub fn set_global_colors(layer: ColorLayer, colors: impl IntoIterator<Item = (ColorId, Color)>) {
    let mut new = Colors::new();
    for (id, color) in colors {
        new.set(id.number(), Some(color));
    }
    change_global(layer, |layer| *layer = new);
}

pub(crate) fn global_version() -> u32 {
    GLOBAL_VERSION.get()
}
