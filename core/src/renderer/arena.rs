//! Node storage. A `NodeId` is a slot number plus the generation of the slot, so finding a node is
//! an array index instead of a hash lookup. Removing a node moves its slot to the next generation,
//! so ids of removed nodes find nothing, even after the slot is used again.

use crate::{raw_elements::NodeId, renderer::nodes::Node};

struct Slot {
    generation: u32,
    node: Option<Node>,
}

#[derive(Default)]
pub struct Arena {
    slots: Vec<Slot>,
    /// Slots without a node, reused before the vec grows.
    free: Vec<u32>,
    /// The generation new slots start at, past every generation of the slots `shrink` cut off.
    floor: u32,
}

impl Arena {
    /// An arena whose ids start at `generation`.
    pub fn starting_at(generation: u32) -> Self {
        Self {
            floor: generation,
            ..Self::default()
        }
    }

    pub fn insert(&mut self, node: Node) -> NodeId {
        let index = self.free.pop().unwrap_or_else(|| {
            let index = u32::try_from(self.slots.len()).expect("too many nodes");
            self.slots.push(Slot {
                generation: self.floor,
                node: None,
            });
            index
        });
        let slot = &mut self.slots[index as usize];
        slot.node = Some(node);
        NodeId {
            index,
            generation: slot.generation,
        }
    }

    pub fn get(&self, id: &NodeId) -> Option<&Node> {
        let slot = self.slots.get(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.node.as_ref()
    }

    pub fn get_mut(&mut self, id: &NodeId) -> Option<&mut Node> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        slot.node.as_mut()
    }

    /// How many slots there are, with or without a node.
    pub fn slots(&self) -> usize {
        self.slots.len()
    }

    /// The id of the node in a slot, if there is one.
    pub fn id_at(&self, index: usize) -> Option<NodeId> {
        let slot = self.slots.get(index)?;
        slot.node.as_ref()?;
        Some(NodeId {
            index: index as u32,
            generation: slot.generation,
        })
    }

    pub fn contains_key(&self, id: &NodeId) -> bool {
        self.get(id).is_some()
    }

    pub fn remove(&mut self, id: &NodeId) -> Option<Node> {
        let slot = self.slots.get_mut(id.index as usize)?;
        if slot.generation != id.generation {
            return None;
        }
        let node = slot.node.take()?;
        // a slot that ran out of generations is retired, so an old id can never match again
        if let Some(next) = slot.generation.checked_add(1) {
            slot.generation = next;
            self.free.push(id.index);
        }
        Some(node)
    }

    /// Cuts off the empty slots at the end and returns how many bytes that gave back. Live nodes
    /// cannot move, as their ids hold their index, so a node in the last slot keeps everything
    /// before it.
    pub fn shrink(&mut self) -> usize {
        let before = self.allocated();
        // retired slots stay, or their index could be handed out again
        while let Some(slot) = self
            .slots
            .pop_if(|slot| slot.node.is_none() && slot.generation < u32::MAX)
        {
            self.floor = self.floor.max(slot.generation);
        }
        let len = self.slots.len();
        self.free.retain(|&index| (index as usize) < len);
        self.slots.shrink_to_fit();
        self.free.shrink_to_fit();
        before - self.allocated()
    }

    /// Bytes held by the arena itself, not counting what the nodes own on the heap.
    fn allocated(&self) -> usize {
        self.slots.capacity() * size_of::<Slot>() + self.free.capacity() * size_of::<u32>()
    }
}
