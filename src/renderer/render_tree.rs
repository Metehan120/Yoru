use std::{error::Error, sync::Arc, time::Instant};

use hashlink::LinkedHashMap;
use winit::{event::MouseButton, keyboard::ModifiersState, window::Window};

use crate::{
    elements::{Element, Geometry, Node, NodeId, on_draw::OnDraw},
    gpu::{FrameElementProperties, Gpu, Layer, Transform},
    gpu_config::WgpuConfig,
    renderer::{
        arena::Arena,
        input::{Dragging, Globals},
        tasks::{Task, TaskId},
    },
    ui::Ui,
    utils::{Cursor, Font, Vec2},
};

/// Where an on-screen node takes input, as of the last layout. The node's geometry is not copied:
/// it is read from the node through the id this is stored under, so it is always current.
pub struct Target {
    pub layer: u16,
    pub clip: [f32; 4],
    /// Index into the tree's `transforms`. `clip` and the geometry are in its unrotated space.
    pub transform: u32,
}

impl Target {
    /// True if the cursor is inside both the node's geometry and the clip its parents allow.
    pub fn contains(
        &self,
        geometry: &Geometry,
        cursor: [f32; 2],
        transforms: &[Transform],
    ) -> bool {
        let t = &transforms[self.transform as usize];
        let inside = |[x, y]: [f32; 2], clip: [f32; 4]| {
            x >= clip[0] && x < clip[2] && y >= clip[1] && y < clip[3]
        };
        let local = t.invert(cursor);
        inside(cursor, t.clip) && inside(local, self.clip) && geometry.contains(local)
    }
}

#[repr(align(64))]
/// The retained UI tree. Nodes live in `dynamic_tree` and are linked by `NodeId`
/// through each node's `parent`/`children`. Methods are spread over the sibling
/// modules: `draw` (layout and drawing), `layout` (sizing), `input` (mouse and keyboard), `tasks` (timers).
pub struct RenderTree {
    /// The topmost hoverable node under the cursor.
    pub hovered: Option<NodeId>,
    /// Every node, see `arena`.
    pub dynamic_tree: Arena,
    /// Nodes with an `on_update` handler, run before each layout. A node that is gone is dropped.
    pub updates: Vec<NodeId>,
    /// Window-wide input handlers, see `input::global`.
    pub globals: Globals,
    /// Set by `Ui::close`, the event loop exits when it sees it.
    pub quit: bool,
    /// Scheduled work, see `tasks`.
    pub tasks: LinkedHashMap<TaskId, Task>,
    /// The next free `TaskId`.
    pub next_task: u64,
    /// The node whose handler is running right now, if any (see `fire`).
    pub firing: Option<NodeId>,
    /// Set when the running handler reached its own node through the `Ui` (`frame_mut`,
    /// `text_mut`, a widget mutator). `fire` then must not write its stale copies over the edit.
    pub touched: bool,
    /// Hooks run before each draw.
    pub draw_list: Vec<(NodeId, OnDraw)>,
    /// Nodes without a parent. Taken out while a draw runs.
    pub roots: Vec<NodeId>,
    /// Set when the whole tree has to be laid out again. Single edits use the per-node flags.
    pub dirty: bool,
    /// Window size in physical pixels. Everything else is in logical ones, see `size`.
    pub window: [u32; 2],
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// Font files and the default font waiting for the GPU, which owns the fonts, see `apply_fonts`.
    pub new_fonts: Vec<Vec<u8>>,
    pub new_default_font: Option<Font>,
    /// Taken out during a draw so the tree can be borrowed alongside it.
    pub gpu: Option<Gpu>,
    /// The window, kept to switch the input method on and off and to place its popup.
    pub window_handle: Option<Arc<Window>>,
    /// The cursor asked for with `Ui::set_cursor`, shown where nothing under the mouse has its own.
    pub cursor: Cursor,
    /// The cursor of what is under the mouse, which wins over `cursor`.
    pub hover_cursor: Option<Cursor>,
    /// What the window shows now.
    pub shown_cursor: Cursor,
    /// The node that receives keys.
    pub focused: Option<NodeId>,
    /// The drag in progress, if any.
    /// The text node holding what the user selected, if any. Only one can have a selection.
    pub selection: Option<NodeId>,
    pub dragging: Option<Dragging>,
    /// When and where the last press was, to tell a double click from two clicks.
    pub last_press: Option<(Instant, [f32; 2])>,
    /// Mouse buttons that are down.
    pub held: Vec<MouseButton>,
    /// The `on_mouse` node that was under the first of them, which keeps the events until all are up.
    pub captured: Option<NodeId>,
    /// 1, 2 or 3: how many quick presses in a row the last one was.
    pub clicks: u8,
    /// Held modifier keys, for `Ui::ctrl` and `Ui::shift`.
    pub modifiers: ModifiersState,
    /// Set during a layout pass when another pass is needed, e.g. a grid changed size.
    pub again: bool,
    /// The last frame's layers, sent again on clean frames.
    pub cache: Vec<Layer>,
    /// The rotations of that frame, indexed by its draw items and targets.
    pub transforms: Vec<Transform>,
    /// The on-screen nodes that take input (handlers or scrolling), in paint order. Rebuilt by
    /// every layout, so input never walks the whole tree.
    pub targets: LinkedHashMap<NodeId, Target>,
    /// Scrollbar thumbs collected during layout, drawn as the top layer.
    pub thumbs: Vec<FrameElementProperties>,
}

impl RenderTree {
    /// Creates an empty tree. Every node starts dirty, so the first draw always lays out.
    pub fn new() -> Self {
        Self {
            dynamic_tree: Arena::default(),
            draw_list: Vec::new(),
            firing: None,
            touched: false,
            updates: Vec::new(),
            globals: Globals::default(),
            quit: false,
            tasks: LinkedHashMap::new(),
            next_task: 0,
            hovered: None,
            roots: Vec::new(),
            dirty: false,
            window: [0, 0],
            scale: 1.0,
            new_fonts: Vec::new(),
            new_default_font: None,
            gpu: None,
            window_handle: None,
            cursor: Cursor::Normal,
            hover_cursor: None,
            shown_cursor: Cursor::Normal,
            focused: None,
            selection: None,
            dragging: None,
            last_press: None,
            clicks: 1,
            held: Vec::new(),
            captured: None,
            modifiers: ModifiersState::empty(),
            again: false,
            cache: Vec::new(),
            transforms: Vec::new(),
            thumbs: Vec::new(),
            targets: LinkedHashMap::new(),
        }
    }

    /// Creates the GPU state for the window. Until this is called `draw` does nothing.
    pub fn run(
        &mut self,
        window: Arc<Window>,
        wgpu_config: &WgpuConfig,
    ) -> Result<(), Box<dyn Error>> {
        self.gpu = Some(Gpu::new(window.clone(), wgpu_config)?);
        self.window_handle = Some(window.clone());
        self.apply_fonts();
        self.apply_cursor();
        let size = window.inner_size();
        self.window = [size.width, size.height];
        self.scale = window.scale_factor() as f32;
        if let Some(id) = self.focused.take() {
            self.set_focus(Some(id));
        }
        Ok(())
    }

    /// Adds a node and links it to its parent (or makes it a root). A new node is dirty and has no
    /// cached size already, and marking the parents is left to the caller, `Ui::child_of` does it once
    /// for all the children it adds, instead of once per node.
    pub fn insert(&mut self, node: Node) -> NodeId {
        // read before the node is moved into the arena
        let parent = node.parent;
        let id = self.dynamic_tree.insert(node);
        self.link(id, parent);

        id
    }

    /// Registers a hook that runs before every draw. The hook gets a `Ui` and can change the tree.
    pub fn insert_on_draw(&mut self, element: OnDraw) -> NodeId {
        let id = self.dynamic_tree.insert(Node::new_element(
            Element::OnDraw(element.clone()),
            None,
            None,
        ));
        self.draw_list.push((id, element));
        id
    }

    /// Unregisters a hook added with `insert_on_draw`.
    pub fn remove_on_draw(&mut self, id: NodeId) {
        self.draw_list.retain(|(hook, _)| *hook != id);
    }

    /// Runs every draw hook. Hooks run first so what they change is part of the same frame.
    pub fn run_on_draw(&mut self) {
        for (id, hook) in self.draw_list.clone() {
            (&mut *hook.f.borrow_mut())(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                id,
            );
        }
    }

    /// Runs the `on_update` handler of every node that has one. Like draw hooks they run before
    /// layout, so what they change is part of the same frame. Handlers of removed nodes are
    /// forgotten here, which is what ties them to the node's lifetime.
    pub fn run_updates(&mut self) {
        self.updates.retain(|id| self.dynamic_tree.contains_key(id));
        for id in self.updates.clone() {
            let Some(mut f) = self
                .dynamic_tree
                .get_mut(&id)
                .and_then(|n| n.element.on_update_mut())
                .and_then(|h| h.take())
            else {
                continue;
            };
            f(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                id,
            );
            if let Some(handler) = self
                .dynamic_tree
                .get_mut(&id)
                .and_then(|n| n.element.on_update_mut())
            {
                handler.get_or_insert(f);
            }
        }
    }

    /// A window position in the unrotated space a node's geometry is in.
    pub fn local_cursor(&self, id: NodeId, cursor: [f32; 2]) -> [f32; 2] {
        match self.targets.get(&id) {
            Some(target) => self.transforms[target.transform as usize].invert(cursor),
            None => cursor,
        }
    }

    /// Sends the cursor that should be visible to the window, if it differs from the one there.
    pub fn apply_cursor(&mut self) {
        let wanted = self.hover_cursor.unwrap_or(self.cursor);
        if wanted == self.shown_cursor {
            return;
        }
        if let Some(w) = &self.window_handle {
            w.set_cursor(wanted.icon());
            self.shown_cursor = wanted;
        }
    }

    /// Whether the shortcut modifier is held: Cmd on macOS, Ctrl elsewhere.
    pub fn shortcut(&self) -> bool {
        if cfg!(target_os = "macos") {
            self.modifiers.super_key()
        } else {
            self.modifiers.control_key()
        }
    }

    /// True if anything changed since the last layout. Only the tree's flag and the roots are checked: `child_dirty` bubbles up, so this does not walk the tree.
    pub fn is_dirty(&self) -> bool {
        self.dirty || self.roots.iter().any(|&r| self.node(r).is_dirty())
    }

    /// Flags `id` as changed. Does not touch cached sizes, use `mark` for that.
    pub fn touch(&self, id: NodeId) {
        self.bubble::<false>(id);
    }

    /// `touch` that also throws away the cached sizes that depended on `id`, in the same walk.
    /// Use this for anything that can change a size.
    pub fn mark(&self, id: NodeId) {
        self.bubble::<true>(id);
    }

    /// Sets `dirty` on `id` and `child_dirty` on every ancestor up to the root. It never stops
    /// early: a hidden subtree can hold stale flags, and an early stop would then skip the redraw.
    fn bubble<const RESIZED: bool>(&self, id: NodeId) {
        let Some(node) = self.dynamic_tree.get(&id) else {
            return;
        };
        node.dirty.set(true);
        if RESIZED {
            node.want.set(None);
        }

        // from here up only `child_dirty` is set, the ancestors themselves did not change
        let mut at = node.parent;
        while let Some(node) = at.and_then(|i| self.dynamic_tree.get(&i)) {
            node.child_dirty.set(true);
            if RESIZED {
                node.want.set(None);
            }
            at = node.parent;
        }
    }

    /// Clears the cached `want` of `id` and of all its ancestors, since a parent that is `Auto` sized depends on its children.
    pub fn invalidate(&self, id: NodeId) {
        let mut at = Some(id);
        while let Some(node) = at.and_then(|i| self.dynamic_tree.get(&i)) {
            node.want.set(None);
            at = node.parent;
        }
    }

    /// Mutable access for the `Ui` accessors (`frame_mut` and friends). The caller gets a raw
    /// `&mut` and we cannot see what it changes, so the node is marked dirty up front.
    pub fn node_mut_for_ui(&mut self, id: NodeId) -> Option<&mut Node> {
        if self.firing == Some(id) {
            self.touched = true;
        }
        self.mark(id);
        self.dynamic_tree.get_mut(&id)
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node_mut(&mut self, id: NodeId) -> &mut Node {
        self.dynamic_tree.get_mut(&id).expect("unknown NodeId")
    }

    /// Panics on an unknown id. Use only for ids that are known to be alive.
    pub fn node(&self, id: NodeId) -> &Node {
        self.dynamic_tree.get(&id).expect("unknown NodeId")
    }

    /// Appends `id` to its parent's children, or to the roots when it has no parent.
    fn link(&mut self, id: NodeId, parent: Option<NodeId>) {
        match parent {
            Some(p) => self.node_mut(p).children.push(id),
            None => self.roots.push(id),
        }
    }

    /// Stores the new window size, resizes the surface and re-lays out every root.
    pub fn resize(&mut self, width: u32, height: u32) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };

        self.window = [width, height];
        gpu.resize(width, height);
        self.dirty = true;
    }

    /// Hands waiting fonts to the GPU. Before `run` there is none, and `run` calls this again.
    pub fn apply_fonts(&mut self) {
        let Some(gpu) = &mut self.gpu else {
            return;
        };
        for data in self.new_fonts.drain(..) {
            gpu.load_font(data);
        }
        if let Some(font) = self.new_default_font.take() {
            gpu.set_default_font(font);
        }
    }

    /// The window moved to a display with another scale, or the user changed it.
    pub fn rescale(&mut self, scale: f32) {
        self.scale = scale;
        if let Some(gpu) = &mut self.gpu {
            gpu.set_scale(scale);
        }
        self.dirty = true;
    }

    /// The window size in logical pixels, which is what layout and input work in.
    pub fn size(&self) -> Vec2 {
        Vec2::new(
            self.window[0] as f32 / self.scale,
            self.window[1] as f32 / self.scale,
        )
    }

    /// Drops the nodes below `stack` and everything under them. A stack is used instead of
    /// recursion, which is also why deep trees are safe. Whatever pointed into the subtree is forgotten.
    fn drop_subtree(&mut self, mut stack: Vec<NodeId>) {
        while let Some(c) = stack.pop() {
            if let Some(child) = self.dynamic_tree.remove(&c) {
                if self.hovered == Some(c) {
                    self.hovered = None;
                }
                self.targets.remove(&c);
                stack.extend(child.children);
            }
        }
    }

    /// Removes everything below a node but keeps the node. The children are taken as one vec, so
    /// this is linear in the subtree, unlike removing them one by one. Marks the node once.
    pub fn clear_children(&mut self, id: NodeId) -> bool {
        let Some(node) = self.dynamic_tree.get_mut(&id) else {
            return false;
        };
        let children = std::mem::take(&mut node.children);
        self.mark(id);
        self.drop_subtree(children);
        self.drop_orphan_tasks();
        true
    }

    /// Removes a node and its whole subtree and marks the old parent dirty.
    /// Removing a root re-lays out the whole tree, and empties the draw cache if none are left.
    /// Note: `retain` on the parent makes removing many siblings one by one quadratic.
    pub fn remove_element(&mut self, id: NodeId) -> bool {
        // the node is out of the map first, so the subtree below only has to be dropped
        let Some(node) = self.dynamic_tree.remove(&id) else {
            return false;
        };

        match node.parent {
            Some(p) => {
                self.mark(p);
                if let Some(parent) = self.dynamic_tree.get_mut(&p) {
                    parent.children.retain(|&c| c != id);
                }
            }
            None => {
                self.roots.retain(|&r| r != id);
                self.dirty = true;
                if self.roots.is_empty() {
                    self.cache.clear();
                }
            }
        }

        self.drop_subtree(node.children);
        self.drop_orphan_tasks();

        self.targets.remove(&id);
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        true
    }
}
