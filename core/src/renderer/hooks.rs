//! Work that runs every frame: the draw and layout hooks, and the nodes' `on_update` handlers.

use std::{cell::RefCell, rc::Rc};

use crate::{
    raw_elements::NodeId,
    renderer::{next_id, render_tree::RenderTree},
    ui::Ui,
};

/// Names a draw or layout hook or an `on_update` handler, to remove it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HookId(u64);

type FrameHook = Rc<RefCell<dyn FnMut(&mut Ui)>>;
type UpdateHook = Rc<RefCell<dyn FnMut(&mut Ui, NodeId)>>;

#[derive(Default)]
pub struct Hooks {
    pub draw: HookList,
    pub layout: HookList,
    /// The `on_update` handlers and their nodes. A removed one is None until the next run, so that
    /// removing one during a run does not shift the others.
    updates: Vec<(HookId, NodeId, Option<UpdateHook>)>,
    /// The hooks being run, kept between frames so that running them allocates nothing.
    running: Vec<FrameHook>,
}

impl Hooks {
    pub fn add_update(&mut self, node: NodeId, hook: UpdateHook) -> HookId {
        let id = HookId(next_id());
        self.updates.push((id, node, Some(hook)));
        id
    }

    pub fn remove_update(&mut self, id: HookId) {
        if let Some((.., hook)) = self.updates.iter_mut().find(|(hook, ..)| *hook == id) {
            *hook = None;
        }
    }
}

#[derive(Default)]
pub struct HookList(Vec<(HookId, FrameHook)>);

impl HookList {
    pub fn add(&mut self, hook: FrameHook) -> HookId {
        let id = HookId(next_id());
        self.0.push((id, hook));
        id
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn remove(&mut self, id: HookId) {
        self.0.retain(|(hook, _)| *hook != id);
    }
}

impl RenderTree {
    pub fn run_hooks(&mut self, select: impl FnOnce(&Hooks) -> &HookList) {
        // a copy, since hooks can add and remove hooks
        let mut running = std::mem::take(&mut self.hooks.running);
        running.extend(select(&self.hooks).0.iter().map(|(_, hook)| hook.clone()));
        for hook in &running {
            (hook.borrow_mut())(&mut self.ui());
        }
        // the hooks go, so one that was removed is freed now
        running.clear();
        self.hooks.running = running;
    }

    pub fn run_updates(&mut self) {
        self.hooks
            .updates
            .retain(|(_, node, hook)| hook.is_some() && self.nodes.contains(*node));
        // by index, since a handler can add others, which start on the next frame
        for i in 0..self.hooks.updates.len() {
            let (_, node, hook) = self.hooks.updates[i].clone();
            // an earlier handler can have removed the node
            if let Some(hook) = hook.filter(|_| self.nodes.contains(node)) {
                (hook.borrow_mut())(&mut self.ui(), node);
            }
        }
    }
}
