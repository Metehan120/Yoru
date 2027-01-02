//! The retained tree: nodes, their links, and what changed since the last layout.

use std::{cell::Cell, iter::successors};

use crate::utils::Color;
use crate::{
    raw_elements::{Element, ElementKind, NodeId},
    renderer::arena::Arena,
    utils::Vec2,
};

pub struct Node {
    pub element: Element,
    pub parent: Option<NodeId>,
    /// The top of the node's tree, `None` on a root itself. Nodes never change parents.
    pub root: Option<NodeId>,
    pub children: Vec<NodeId>,
    /// The size the node asks for, with the `Nodes::sizes` it was measured at.
    pub wanted: Cell<Option<(u64, Vec2)>>,
    /// What a screen reader is told of it, see `Ui::access`.
    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    pub access: Option<Box<crate::access::Access>>,
}

impl Node {
    pub fn new(element: Element, parent: Option<NodeId>, root: Option<NodeId>) -> Self {
        Self {
            element,
            parent,
            root,
            children: Vec::new(),
            wanted: Cell::new(None),
            #[cfg(all(
                feature = "accessibility",
                any(target_os = "linux", windows, target_os = "macos")
            ))]
            access: None,
        }
    }
}

#[derive(Default)]
pub struct Nodes {
    pub arena: Arena,
    pub roots: Vec<NodeId>,
    /// The top of the tree a screen reader is told, see `Ui::access_root`.
    #[cfg(all(
        feature = "accessibility",
        any(target_os = "linux", windows, target_os = "macos")
    ))]
    pub access_roots: Vec<NodeId>,
    /// Set when the tree has to be laid out again.
    pub dirty: bool,
    /// Bumping it drops every cached size at once.
    pub sizes: u64,
    /// The node the next layout scrolls into view, and whether to the top of it, see
    /// `Ui::scroll_to` and `Ui::scroll_to_top`.
    pub reveal: Option<(NodeId, bool)>,
    /// The node the focus ring is drawn around.
    pub ring: Option<NodeId>,
}

impl Nodes {
    /// Forgetting the parents' sizes is left to the caller, so many children can be added for one
    /// walk.
    pub fn insert(&mut self, element: Element, parent: Option<NodeId>) -> NodeId {
        self.dirty = true;
        let root = parent.and_then(|parent| self.root_of(parent));
        let id = self.arena.insert(Node::new(element, parent, root));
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

    pub fn root_of(&self, id: NodeId) -> Option<NodeId> {
        self.get(id).map(|node| node.root.unwrap_or(id))
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.arena.contains_key(&id)
    }

    /// Whether a node exists, and neither it nor a parent is hidden.
    pub fn is_shown(&self, id: NodeId) -> bool {
        self.contains(id)
            && successors(self.get(id), |node| self.get(node.parent?))
                .all(|node| node.element.visible())
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node(&self, id: NodeId) -> &Node {
        self.get(id).expect("unknown NodeId")
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.get_mut(id).expect("unknown NodeId")
    }

    /// The focus ring color of the closest of the node and what it is in that was given one.
    pub fn ring_color(&mut self, id: NodeId) -> Option<Color> {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|id| self.get_mut(id)) {
            if let Some(color) = node.element.input_mut().and_then(|h| h.ring) {
                return Some(color);
            }
            at = node.parent;
        }
        None
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// For changes that cannot affect any size.
    pub fn repaint(&mut self, id: NodeId) {
        self.dirty |= self.contains(id);
    }

    /// For changes that can affect a size.
    pub fn relayout(&mut self, id: NodeId) {
        if self.contains(id) {
            self.dirty = true;
            self.forget_sizes();
        }
    }

    /// `repaint` for a node known to be alive. Never borrows a node.
    pub fn repaint_mutator(&mut self) {
        self.dirty = true;
    }

    /// `relayout` for a node known to be alive. Never borrows a node.
    pub fn relayout_mutator(&mut self) {
        self.dirty = true;
        self.forget_sizes();
    }

    /// Forgets cached sizes without asking for a redraw.
    pub fn forget_sizes(&mut self) {
        self.sizes += 1;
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
