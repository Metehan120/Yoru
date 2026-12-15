//! `NodeId`, the name of a node.

/// Names a node. Ids of removed nodes find nothing, even once their slot is used again.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct NodeId {
    pub index: u32,
    pub generation: u32,
}

impl NodeId {
    /// What a node added under a removed parent is named by. It finds nothing.
    pub const DEAD: NodeId = NodeId {
        index: u32::MAX,
        generation: u32::MAX,
    };
}
