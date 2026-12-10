//! `NodeId`, the name of a node.

/// Names a node. Ids of removed nodes find nothing, even once their slot is used again.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId {
    pub(crate) index: u32,
    pub(crate) generation: u32,
}
