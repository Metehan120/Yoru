//! The retained tree: nodes, their links, and what changed since the last layout.

use std::cell::Cell;

use crate::{
    raw_elements::{Element, NodeId},
    renderer::arena::Arena,
    utils::Vec2,
};

pub(crate) struct Node {
    pub element: Element,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// The size the node asks for, kept until something below it changes.
    pub wanted: Cell<Option<Vec2>>,
    dirty: Cell<bool>,
    child_dirty: Cell<bool>,
}

impl Node {
    pub fn new(element: Element, parent: Option<NodeId>) -> Self {
        Self {
            element,
            parent,
            children: Vec::new(),
            wanted: Cell::new(None),
            dirty: Cell::new(true),
            child_dirty: Cell::new(false),
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty.get() || self.child_dirty.get()
    }

    pub fn clean(&self) {
        self.dirty.set(false);
        self.child_dirty.set(false);
    }
}

#[derive(Default)]
pub(crate) struct Nodes {
    pub arena: Arena,
    pub roots: Vec<NodeId>,
    /// Set when the whole tree has to be laid out again. Single edits use the per-node flags.
    pub dirty: bool,
}

impl Nodes {
    /// Marking the parents is left to the caller, so many children can be added for one walk.
    pub fn insert(&mut self, element: Element, parent: Option<NodeId>) -> NodeId {
        let id = self.arena.insert(Node::new(element, parent));
        match parent {
            Some(parent) => self.node_mut(parent).children.push(id),
            None => self.roots.push(id),
        }
        id
    }

    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.arena.get(&id)
    }

    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.arena.get_mut(&id)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.arena.contains_key(&id)
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node(&self, id: NodeId) -> &Node {
        self.get(id).expect("unknown NodeId")
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.get_mut(id).expect("unknown NodeId")
    }

    /// `child_dirty` bubbles up, so only the roots have to be asked.
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.roots.iter().any(|&root| self.node(root).is_dirty())
    }

    /// For changes that cannot affect any size.
    pub fn repaint(&self, id: NodeId) {
        self.bubble::<false>(id);
    }

    /// For changes that can affect a size.
    pub fn relayout(&self, id: NodeId) {
        self.bubble::<true>(id);
    }

    /// Never stops early: a hidden subtree can hold stale flags.
    fn bubble<const RESIZED: bool>(&self, id: NodeId) {
        let Some(mut node) = self.get(id) else {
            return;
        };
        node.dirty.set(true);
        loop {
            if RESIZED {
                node.wanted.set(None);
            }
            let Some(parent) = node.parent.and_then(|id| self.get(id)) else {
                return;
            };
            parent.child_dirty.set(true);
            node = parent;
        }
    }

    /// Forgets cached sizes without asking for a redraw.
    pub fn forget_sizes(&self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|id| self.get(id)) {
            node.wanted.set(None);
            at = node.parent;
        }
    }

    pub fn clear_children(&mut self, id: NodeId) -> bool {
        let Some(node) = self.get_mut(id) else {
            return false;
        };
        let children = std::mem::take(&mut node.children);
        self.relayout(id);
        self.drop_subtrees(children);
        true
    }

    /// Removing many siblings one by one is quadratic, `clear_children` is not.
    pub fn remove(&mut self, id: NodeId) -> bool {
        let Some(node) = self.arena.remove(&id) else {
            return false;
        };
        match node.parent {
            Some(parent) => {
                self.relayout(parent);
                if let Some(parent) = self.get_mut(parent) {
                    parent.children.retain(|&child| child != id);
                }
            }
            None => {
                self.roots.retain(|&root| root != id);
                self.dirty = true;
            }
        }
        self.drop_subtrees(node.children);
        true
    }

    /// A stack instead of recursion, so deep trees are safe.
    fn drop_subtrees(&mut self, mut stack: Vec<NodeId>) {
        while let Some(id) = stack.pop() {
            if let Some(node) = self.arena.remove(&id) {
                stack.extend(node.children);
            }
        }
    }
}
