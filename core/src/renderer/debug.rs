//! The debug overlay of a `DebugApp`, and the reports `Ui::debug_tree` and `Ui::debug_at` print.
//! Boxes come from walking the tree after the layout, so the layout itself records nothing.

use std::{fmt::Write, sync::Arc};

use crate::{
    gpu::{Layer, RectInstance, TextItem, Transform},
    raw_elements::{Element, ElementKind, NodeId, events::Interest, text::Style},
    renderer::render_tree::RenderTree,
    utils::{Bounds, Color, Corners, Font, Size, TextAlign, Vec2},
};

/// A visible node and where the last layout put it.
#[derive(Clone, Copy)]
struct Placed {
    id: NodeId,
    /// In the unrotated space of `transform`.
    area: Bounds,
    /// The rotation of the node and its ancestors.
    transform: Transform,
}

impl Placed {
    fn hit(&self, at: Vec2) -> bool {
        self.area.contains(self.transform.invert(at))
    }

    /// The upright box around it, which is where the overlay draws.
    fn bounds(&self) -> Bounds {
        self.transform.bounds(self.area)
    }
}

const LABEL_SIZE: f32 = 12.0;
const LABEL_PAD: f32 = 6.0;

/// The kinds of input that go to one node, which the reports name.
const WINNERS: [(&str, Interest); 7] = [
    ("click", Interest::Click),
    ("hover", Interest::Hover),
    ("drag", Interest::Drag),
    ("mouse", Interest::Mouse),
    ("wheel", Interest::Wheel),
    ("pinch", Interest::Pinch),
    ("touchpad", Interest::Touchpad),
];

fn rect(
    area: Bounds,
    clip: Bounds,
    fill: Color,
    border: f32,
    edge: Color,
    transform: u32,
) -> RectInstance {
    let (start, end) = (area.start(), area.end());
    RectInstance {
        pos: start,
        size: (end - start).max(Vec2::ZERO),
        color: fill,
        radius: Corners::ZERO,
        clip,
        border,
        border_color: edge,
        color2: fill,
        grad_dir: Vec2::ZERO,
        shape: 0.0,
        transform,
        stops: 0,
    }
}

/// The outline color of each kind of node.
fn tint(element: &Element) -> Color {
    match element {
        Element::Frame(_) => Color::rgba(90, 170, 255, 170),
        Element::Text(_) => Color::rgba(120, 230, 120, 170),
        Element::Stack(_) => Color::rgba(255, 170, 60, 170),
        Element::Grid(_) => Color::rgba(200, 120, 255, 170),
    }
}

fn kind(element: &Element) -> String {
    match element {
        Element::Frame(_) => "Frame".into(),
        Element::Text(text) => {
            let mut shown: String = text.text.chars().take(24).collect();
            if shown.len() < text.text.len() {
                shown.push('…');
            }
            format!("Text {shown:?}")
        }
        Element::Stack(stack) => format!("Stack {:?} gap {}", stack.axis, stack.gap),
        Element::Grid(grid) => format!("Grid gap {}", grid.gap),
    }
}

fn short(id: Option<NodeId>) -> String {
    id.map_or("-".into(), |id| format!("#{}", id.index))
}

fn asked(size: Size) -> String {
    match size {
        Size::Px(px) => format!("{px}"),
        Size::Fill => "Fill".into(),
        Size::Auto => "Auto".into(),
        Size::Percent(percent) => format!("{percent}%"),
    }
}

/// How much of `area` is lost to `clip`, as a flag.
fn cut(area: Bounds, clip: Bounds) -> &'static str {
    let seen = clip.intersect(area);
    let size = seen.end() - seen.start();
    if size.x() <= 0.0 || size.y() <= 0.0 {
        " OUTSIDE"
    } else if seen.start() != area.start() || seen.end() != area.end() {
        " CUT"
    } else {
        ""
    }
}

/// What a node takes and asks for, as short words.
fn flags(element: &Element) -> String {
    let mut out = String::new();
    let interests = [
        (Interest::Click, "click"),
        (Interest::Hover, "hover"),
        (Interest::Drag, "drag"),
        (Interest::Focus, "keys"),
        (Interest::Mouse, "mouse"),
        (Interest::Wheel, "wheel"),
        (Interest::Pinch, "pinch"),
        (Interest::Touchpad, "touchpad"),
        (Interest::Select, "select"),
    ];

    for (interest, name) in interests {
        if element.listens(interest) {
            write!(out, " {name}").ok();
        }
    }

    if element.blocks_input() {
        out.push_str(" blocks-input");
    }
    if matches!(element, Element::Frame(_) | Element::Text(_)) && !element.blocks_under() {
        out.push_str(" passes-under");
    }
    if let Some(cursor) = element.cursor() {
        write!(out, " cursor={cursor:?}").ok();
    }
    if element.geometry().scrolls() {
        out.push_str(" scrolls");
    }
    if !element.visible() {
        out.push_str(" HIDDEN");
    }
    out
}

impl RenderTree {
    /// Every visible node in paint order, the last being on top. What is hidden is skipped with
    /// what is inside it, as the layout does.
    fn placed(&self) -> Vec<Placed> {
        let mut out = Vec::new();
        let mut stack: Vec<(NodeId, Transform)> = (self.nodes.roots.iter().rev())
            .map(|&id| (id, Transform::IDENTITY))
            .collect();
        while let Some((id, parent)) = stack.pop() {
            let Some(node) = self.nodes.get(id) else {
                continue;
            };
            if !node.element.visible() {
                continue;
            }
            let geometry = node.element.geometry();
            let area = geometry.area();
            let transform = match geometry.rotation {
                0.0 => parent,
                degrees => parent.rotated(area.center(), degrees),
            };
            out.push(Placed {
                id,
                area: area.bounds(),
                transform,
            });
            stack.extend(node.children.iter().rev().map(|&child| (child, transform)));
        }
        out
    }

    /// One line about a node: id, kind, box, the layer if it is a hit target, and what it takes.
    fn describe(&self, id: NodeId) -> String {
        let Some(node) = self.nodes.get(id) else {
            return format!("#{} removed", id.index);
        };
        let geometry = node.element.geometry();
        let mut line = format!(
            "#{} {} at ({:.0}, {:.0}) size {:.0}x{:.0} asked {}x{}",
            id.index,
            kind(&node.element),
            geometry.pos.x(),
            geometry.pos.y(),
            geometry.size.x(),
            geometry.size.y(),
            asked(geometry.width),
            asked(geometry.height),
        );

        if let Some(target) = self.scene.target(id) {
            write!(line, " layer {}", target.layer).ok();
        }
        line.push_str(&flags(&node.element));
        if geometry.size.x() <= 0.0 || geometry.size.y() <= 0.0 {
            line.push_str(" ZERO-SIZE");
        }
        line
    }

    /// The tree, one node a line, indented by depth. What is shown is flagged when it sticks out
    /// of what clips it, the window being the first to.
    pub fn debug_tree(&self) -> String {
        let mut out = String::new();
        let window = Bounds::new(Vec2::ZERO, self.window.size());
        // the clip around each node, or `None` under a hidden one
        let mut stack: Vec<(NodeId, usize, Option<Bounds>)> =
            (self.nodes.roots.iter().rev())
                .map(|&id| (id, 0, Some(window)))
                .collect();
        while let Some((id, depth, mut clip)) = stack.pop() {
            write!(out, "{}{}", "  ".repeat(depth), self.describe(id)).ok();
            if let Some(node) = self.nodes.get(id) {
                let geometry = node.element.geometry();
                clip = clip.filter(|_| node.element.visible());
                if let Some(clip) = clip {
                    out.push_str(cut(geometry.area().bounds(), clip));
                }
                if geometry.scrolls() || geometry.clip {
                    clip = clip.map(|clip| clip.intersect(geometry.area().bounds()));
                }
                stack.extend(
                    (node.children.iter().rev()).map(|&child| (child, depth + 1, clip)),
                );
            }
            out.push('\n');
        }
        out
    }

    /// The nodes whose box has `at` in it, topmost first. A node a clip cuts off still counts,
    /// which the hit targets below do not.
    fn placed_at(&self, at: Vec2) -> Vec<Placed> {
        let mut found = self.placed();
        found.retain(|placed| placed.hit(at));
        found.reverse();
        found
    }

    /// What is under a window position and which node each kind of input goes to, and why.
    pub fn debug_at(&mut self, at: Vec2) -> String {
        let mut out = format!("at ({:.0}, {:.0})\n", at.x(), at.y());
        out.push_str("boxes under it, topmost first:\n");
        for placed in self.placed_at(at) {
            let note = match self.scene.target(placed.id) {
                Some(_) => "",
                None => " (no hit target)",
            };
            writeln!(out, "  {}{note}", self.describe(placed.id)).ok();
        }

        out.push_str("hit targets under it, topmost first:\n");
        let mut targets: Vec<(u16, NodeId)> = (self.scene.candidates(at))
            .filter(|target| self.scene.hit(target, at))
            .map(|target| (target.layer, target.id))
            .collect();
        targets.reverse();
        targets.sort_by_key(|&(layer, _)| std::cmp::Reverse(layer));
        for (_, id) in targets {
            writeln!(out, "  {}", self.describe(id)).ok();
        }
        for (name, interest) in WINNERS {
            let winner = self.top(at, interest);
            writeln!(out, "{name} -> {}", self.name(winner)).ok();
        }
        let blocker = self.top_where(at, Element::blocks_input);
        if blocker.is_some() {
            writeln!(out, "nothing under {} gets input", self.name(blocker)).ok();
        }
        match self.cursor_source(at) {
            Some((cursor, from)) => writeln!(out, "cursor -> {cursor:?} from {}", self.name(from)),
            None => writeln!(out, "cursor -> the window's"),
        }
        .ok();
        out
    }

    /// The few lines of `debug_at` the overlay shows: the topmost node, the winners and the
    /// cursor.
    fn summary(&mut self, at: Vec2) -> String {
        let mut out = match self.placed_at(at).first() {
            Some(top) => self.describe(top.id),
            None => "nothing".into(),
        };
        out.push('\n');
        for (name, interest) in WINNERS {
            write!(out, "{name} {}  ", short(self.top(at, interest))).ok();
        }
        if let Some((cursor, from)) = self.cursor_source(at) {
            write!(out, "\ncursor {cursor:?} from {}", short(from)).ok();
        }
        let blocker = self.top_where(at, Element::blocks_input);
        if blocker.is_some() {
            write!(out, "\nblocked under {}", short(blocker)).ok();
        }
        out
    }

    fn name(&self, id: Option<NodeId>) -> String {
        match id.and_then(|id| Some((id, self.nodes.get(id)?))) {
            Some((id, node)) => format!("#{} {}", id.index, kind(&node.element)),
            None => "nothing".into(),
        }
    }

    /// Outlines every visible node, fills the topmost under `pointer`, marks the node hit
    /// testing picks, and labels it with a summary of `debug_at`. Rotated nodes are outlined by
    /// the upright box around them.
    pub fn debug_layer(&mut self, pointer: Vec2) -> Layer {
        let mut layer = Layer::default();
        let window = Bounds::new(Vec2::ZERO, self.window.size());
        let placed = self.placed();
        for node in &placed {
            let Some(element) = self.nodes.get(node.id).map(|node| &node.element) else {
                continue;
            };
            let edge = tint(element);
            let fill = Color::TRANSPARENT;
            layer
                .rects
                .push(rect(node.bounds(), window, fill, 1.0, edge, 0));
        }

        if !window.contains(pointer) {
            return layer;
        }
        if let Some(top) = placed.iter().rev().find(|placed| placed.hit(pointer)) {
            let fill = Color::rgba(90, 200, 255, 50);
            let edge = Color::rgba(90, 200, 255, 220);
            layer
                .rects
                .push(rect(top.bounds(), window, fill, 1.0, edge, 0));
        }

        if let Some(hit) = self.top_where(pointer, |_| true)
            && let Some(node) = placed.iter().find(|placed| placed.id == hit)
        {
            let edge = Color::rgba(255, 60, 200, 255);
            let clear = Color::TRANSPARENT;
            layer
                .rects
                .push(rect(node.bounds(), window, clear, 2.0, edge, 0));
        }

        let report = self.summary(pointer);
        self.label(&mut layer, pointer, window, report);
        layer
    }

    /// A text panel near the pointer, kept inside the window.
    fn label(&mut self, layer: &mut Layer, pointer: Vec2, window: Bounds, report: String) {
        let Some(gpu) = &mut self.gpu else { return };
        let style = Style {
            font: Font::Monospace,
            ..Style::new(LABEL_SIZE, Color::rgba(235, 235, 235, 255))
        };
        let lines = report.lines().count() as f32;
        let width = report
            .lines()
            .map(|line| gpu.measure_text(line, LABEL_SIZE, Font::Monospace))
            .fold(0.0, f32::max);
        let size = Vec2::new(width + 2.0, lines * style.line_px()) + Vec2::splat(LABEL_PAD * 2.0);
        let room = window.end() - size;
        let mut pos = pointer + Vec2::splat(16.0);
        if pos.x() > room.x() {
            pos = Vec2::new((pointer.x() - 16.0 - size.x()).max(0.0), pos.y());
        }
        if pos.y() > room.y() {
            pos = Vec2::new(pos.x(), room.y().max(0.0));
        }
        let back = Bounds::new(pos, pos + size);
        let dark = Color::rgba(10, 10, 14, 225);
        let edge = Color::rgba(255, 60, 200, 255);
        layer.rects.push(rect(back, window, dark, 1.0, edge, 0));
        let inner = pos + Vec2::splat(LABEL_PAD);
        layer.texts.push(TextItem {
            text: Arc::new(report),
            pos: inner.get(),
            size: (size - Vec2::splat(LABEL_PAD * 2.0)).get(),
            style,
            spans: None,
            clip: window,
            align: TextAlign::Left,
            transform: 0,
        });
    }
}
