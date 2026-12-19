use std::{
    any::Any,
    cell::RefCell,
    ops::{Deref, DerefMut},
    rc::Rc,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct StateId {
    index: u32,
    generation: u32,
}

pub struct State<'a, T> {
    state: &'a mut T,
    pub id: StateId,
}

/// A state as a handle that can be kept, with the id it is named by. It borrows at runtime, like
/// the `RefCell` it derefs to, so it can be held while the `Ui` is used. While one exists,
/// `state_mut` finds nothing. Clones are the same state.
pub struct SharedState<T> {
    cell: Rc<RefCell<T>>,
    pub id: StateId,
}

impl<T> Clone for SharedState<T> {
    fn clone(&self) -> Self {
        Self {
            cell: self.cell.clone(),
            id: self.id,
        }
    }
}

impl<T> Deref for SharedState<T> {
    type Target = RefCell<T>;

    fn deref(&self) -> &RefCell<T> {
        &self.cell
    }
}

impl<T> Deref for State<'_, T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        self.state
    }
}

impl<T> DerefMut for State<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.state
    }
}

#[derive(Debug)]
struct Slot {
    generation: u32,
    state: Option<Rc<dyn Any>>,
}

/// Where a window's states live. An id is a slot number plus the generation of the slot, as for
/// nodes, so the id of a removed state finds nothing, even after its slot is used again.
///
/// A state is kept as an `Rc<RefCell<T>>`. The tree is its only owner until `get_mut` hands out
/// another, so `get_mut_arena` can lend `&mut T` without a runtime check, while it is the only one.
#[derive(Debug, Default)]
pub(crate) struct StateTree {
    slots: Vec<Slot>,
    /// Slots without a state, used before `slots` grows.
    free: Vec<u32>,
    /// The generation new slots start at.
    floor: u32,
}

impl StateTree {
    /// A tree whose ids start at `generation`, so ids from another window do not match.
    pub fn starting_at(generation: u32) -> Self {
        Self {
            floor: generation,
            ..Self::default()
        }
    }

    /// Adds a state. The `SharedState` it returns is a handle like any other, so until it is
    /// dropped, `get_mut_arena` finds nothing. Keep only its `id` to use the arena.
    pub fn insert<T: 'static>(&mut self, state: T) -> SharedState<T> {
        let index = self.free.pop().unwrap_or_else(|| {
            let index = u32::try_from(self.slots.len()).expect("too many states");
            self.slots.push(Slot {
                generation: self.floor,
                state: None,
            });
            index
        });
        let slot = &mut self.slots[index as usize];
        let id = StateId {
            index,
            generation: slot.generation,
        };
        let cell = Rc::new(RefCell::new(state));
        slot.state = Some(cell.clone());
        SharedState { cell, id }
    }

    fn slot(&mut self, id: StateId) -> Option<&mut Rc<dyn Any>> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.state.as_mut()
    }

    /// The state to change, checked by the borrow checker. `None` if it was removed, is not a `T`,
    /// or `get_mut` handed it out and the `Rc` is still around.
    pub fn get_mut_arena<T: 'static>(&mut self, id: StateId) -> Option<State<'_, T>> {
        let state = Rc::get_mut(self.slot(id)?)?
            .downcast_mut::<RefCell<T>>()?
            .get_mut();
        Some(State { state, id })
    }

    /// The state to share: a `SharedState` that can be kept and borrowed at runtime, for code that
    /// would otherwise look the state up again and again. While one exists, `get_mut_arena`
    /// finds nothing. `None` if it was removed or is not a `T`.
    pub fn get_mut<T: 'static>(&mut self, id: StateId) -> Option<SharedState<T>> {
        let cell = self.slot(id)?.clone().downcast::<RefCell<T>>().ok()?;
        Some(SharedState { cell, id })
    }

    /// Whether there was a state to remove. A handle from `get_mut` keeps the value alive until
    /// it is dropped.
    pub fn remove(&mut self, id: StateId) -> bool {
        let Some(slot) = self
            .slots
            .get_mut(id.index as usize)
            .filter(|slot| slot.generation == id.generation)
        else {
            return false;
        };
        if slot.state.take().is_none() {
            return false;
        }
        // a slot that ran out of generations is retired, so an old id can never match again
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(id.index);
        }
        true
    }
}
