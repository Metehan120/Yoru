//! Work that runs every frame: the draw and layout hooks, and the nodes' `on_update` handlers.

use std::{cell::RefCell, rc::Rc};

use crate::{
    raw_elements::NodeId,
    renderer::{next_id, render_tree::RenderTree},
    ui::Ui,
};

/// Names a draw or layout hook, to remove it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HookId(u64);

type FrameHook = Rc<RefCell<dyn FnMut(&mut Ui)>>;

#[derive(Default)]
pub struct Hooks {
    pub draw: HookList,
    pub layout: HookList,
    /// Nodes with an `on_update` handler.
    pub updates: Vec<NodeId>,
    /// The hooks being run, kept between frames so that running them allocates nothing.
    running: Vec<FrameHook>,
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
        self.hooks.updates.retain(|&id| self.nodes.contains(id));
        // handlers only ever add to the list
        for i in 0..self.hooks.updates.len() {
            let id = self.hooks.updates[i];
            self.invoke(id, |h| &mut h.update, |ui, f| f(ui, id));
        }
    }
}
