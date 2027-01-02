//! The tree the app built for a screen reader, and what the screen reader asks of it. Only nodes
//! that were given an `Access` are looked at.

use std::collections::HashMap;

use accesskit::{
    Action, ActionRequest, Affine, Live, Node, NodeId as Id, Rect, Role as As, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};

use super::Event;
use crate::{
    access::{Access, Role, Value},
    raw_elements::{ElementKind, NodeId, events::Interest},
    renderer::render_tree::RenderTree,
};

/// The id of the window, which no node has.
const WINDOW: Id = Id(u64::MAX);

/// What the screen reader of a window has been told, so only changes are sent.
pub type Told = HashMap<Id, Node>;

const fn id_of(id: NodeId) -> Id {
    Id((id.generation as u64) << 32 | id.index as u64)
}

const fn node_of(id: Id) -> NodeId {
    NodeId {
        index: id.0 as u32,
        generation: (id.0 >> 32) as u32,
    }
}

impl RenderTree {
    /// What changed since `told`, which is everything if that is empty.
    pub fn access_update(&self, told: &mut Told) -> TreeUpdate {
        let first = told.is_empty();
        let mut now = Told::new();

        let mut window = Node::new(As::Window);
        window.set_transform(Affine::scale(f64::from(self.window.scale)));
        // parents first, and a node is only taken once, so a loop or a second parent does no harm
        let mut left = Vec::new();
        window.set_children(self.take(&self.nodes.access_roots, &mut now, &mut left));
        now.insert(WINDOW, window);
        while let Some(id) = left.pop() {
            let Some((node, access)) = self
                .nodes
                .get(id)
                .and_then(|node| Some((node, node.access.as_deref()?)))
            else {
                continue;
            };
            let mut out = describe(access);
            let geometry = node.element.geometry();
            let (at, size) = (geometry.pos, geometry.size);
            out.set_bounds(Rect {
                x0: at.x().into(),
                y0: at.y().into(),
                x1: (at.x() + size.x()).into(),
                y1: (at.y() + size.y()).into(),
            });
            let clicked = node.element.listens(Interest::Activate);
            if clicked {
                out.add_action(Action::Click);
            }
            if clicked || node.element.listens(Interest::Focus) {
                out.add_action(Action::Focus);
            }
            let children = self.take(&access.children, &mut now, &mut left);
            if !children.is_empty() {
                out.set_children(children);
            }
            now.insert(id_of(id), out);
        }

        let focus = self.input.focused.map(id_of);
        let nodes = now
            .iter()
            .filter(|&(id, node)| told.get(id) != Some(node))
            .map(|(&id, node)| (id, node.clone()))
            .collect();
        let update = TreeUpdate {
            nodes,
            tree: first.then(|| TreeInfo::new(WINDOW)),
            tree_id: TreeId::ROOT,
            focus: focus.filter(|id| now.contains_key(id)).unwrap_or(WINDOW),
        };
        *told = now;
        update
    }

    /// The ids of those of `ids` that are told, which are left to be described.
    fn take(&self, ids: &[NodeId], now: &mut Told, left: &mut Vec<NodeId>) -> Vec<Id> {
        let mut taken = Vec::new();
        for &id in ids {
            let told = self.nodes.is_shown(id)
                && self.nodes.get(id).is_some_and(|node| node.access.is_some());
            if told && !now.contains_key(&id_of(id)) {
                // its place is held until it is described
                now.insert(id_of(id), Node::default());
                left.push(id);
                taken.push(id_of(id));
            }
        }
        taken
    }

    /// Does what the screen reader asks, if the node can be got to. True if it did.
    pub fn access_action(&mut self, request: &ActionRequest) -> bool {
        let id = node_of(request.target_node);
        // not under a modal
        if !self.reach().contains(&id) {
            return false;
        }
        let Some(node) = self.nodes.get(id) else {
            return false;
        };
        let clicked = node.element.listens(Interest::Activate);
        let focused = clicked || node.element.listens(Interest::Focus);
        match request.action {
            Action::Click if clicked => self.fire(id, Event::Click),
            Action::Focus if focused => {
                // into view and with the ring, as with Tab. Before the handlers run, as they can
                // move the focus on
                self.nodes.reveal = Some((id, false));
                self.nodes.ring = Some(id);
                self.nodes.repaint_mutator();
                self.ui().focus(id).is_ok()
            }
            _ => false,
        }
    }
}

fn describe(access: &Access) -> Node {
    let role = match &access.role {
        Role::Group | Role::Custom(_) => As::Group,
        Role::Label => As::Label,
        Role::Heading => As::Heading,
        Role::Link => As::Link,
        Role::Image => As::Image,
        Role::Button => As::Button,
        Role::CheckBox => As::CheckBox,
        Role::Switch => As::Switch,
        Role::RadioGroup => As::RadioGroup,
        Role::RadioButton => As::RadioButton,
        Role::Slider => As::Slider,
        Role::ProgressBar => As::ProgressIndicator,
        Role::TextInput => As::TextInput,
        Role::ComboBox => As::ComboBox,
        Role::List => As::List,
        Role::ListItem => As::ListItem,
        Role::Tree => As::Tree,
        Role::TreeItem => As::TreeItem,
        Role::Menu => As::Menu,
        Role::MenuItem => As::MenuItem,
        Role::Tab => As::Tab,
        Role::Dialog => As::Dialog,
        Role::Status => As::Status,
    };
    let mut node = Node::new(role);
    if let Role::Custom(name) = &access.role {
        node.set_role_description(&**name);
    }
    if let Some(label) = &access.label
        && access.role != Role::Label
    {
        node.set_label(&**label);
    }
    if let Some(description) = &access.description {
        node.set_description(&**description);
    }
    match &access.value {
        Some(Value::Text(value)) => node.set_value(&**value),
        Some(Value::Number(value)) => node.set_numeric_value(*value),
        None => {}
    }
    // a label is read by its value, so both have to go in it
    if access.role == Role::Label {
        let value = access.value.as_ref().map(|value| match value {
            Value::Text(value) => value.clone(),
            Value::Number(value) => value.to_string(),
        });
        let parts: Vec<&str> = [access.label.as_deref(), value.as_deref()]
            .into_iter()
            .flatten()
            .collect();
        if !parts.is_empty() {
            node.set_value(parts.join(" "));
        }
    }
    if let Some((low, high)) = access.range {
        node.set_min_numeric_value(low);
        node.set_max_numeric_value(high);
    }
    if let Some(checked) = access.checked {
        node.set_toggled(Toggled::from(checked));
    }
    if let Some(selected) = access.selected {
        node.set_selected(selected);
    }
    if let Some(expanded) = access.expanded {
        node.set_expanded(expanded);
    }
    match access.role {
        Role::Dialog => node.set_modal(),
        Role::Status => node.set_live(Live::Polite),
        _ => {}
    }
    node
}
