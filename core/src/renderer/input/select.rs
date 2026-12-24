//! Selecting text with the mouse and keyboard.

use std::sync::Arc;

use winit::keyboard::Key;

use crate::{
    raw_elements::{Element, NodeId, events::Interest, text::RawText},
    renderer::{input::Dragging, render_tree::RenderTree},
    utils::{TextLayout, Vec2, block_at, extend_words, word_at},
};

impl RenderTree {
    /// The selectable text a press at the cursor should select in. A clickable node on a higher
    /// layer covers the text, so it gets the press alone.
    pub(super) fn selectable_at(&self, cursor: Vec2) -> Option<NodeId> {
        let found = self.top(cursor, Interest::Select)?;
        let layer = self.scene.target(found)?.layer;
        let covered = self
            .top(cursor, Interest::Click)
            .and_then(|id| self.scene.target(id))
            .is_some_and(|t| t.layer > layer);
        (!covered).then_some(found)
    }

    fn excluded(&self, id: NodeId) -> bool {
        self.text_of(id).is_some_and(|l| l.exclude_from_global)
    }

    fn text_of(&self, id: NodeId) -> Option<&RawText> {
        match &self.nodes.get(id)?.element {
            Element::Text(l) => Some(l),
            _ => None,
        }
    }

    fn set_selection(&mut self, id: NodeId, selection: Option<(usize, usize)>) -> bool {
        let Some(node) = self.nodes.get_mut(id) else {
            return false;
        };
        let Element::Text(l) = &mut node.element else {
            return false;
        };
        if l.selection == selection {
            return false;
        }
        l.selection = selection;
        self.nodes.repaint(id);
        true
    }

    /// A text's layout, and the cursor relative to its box.
    fn layout_under(&mut self, id: NodeId, cursor: Vec2) -> Option<(TextLayout, Vec2)> {
        let cursor = self.scene.local(id, cursor);
        let Element::Text(l) = &self.nodes.get(id)?.element else {
            return None;
        };
        // the same shaping as drawing, which also keeps it for the next call
        let layout = self.gpu.as_mut()?.drawn_text_layout(&l.to_item());
        Some((layout, cursor - l.geometry.pos))
    }

    /// The link of the span under the cursor, if the text has links.
    pub(super) fn link_under(&mut self, id: NodeId, cursor: Vec2) -> Option<Arc<str>> {
        if !self.text_of(id)?.has_links() {
            return None;
        }
        let (layout, at) = self.layout_under(id, cursor)?;
        let index = layout.grapheme_at(at.x(), at.y())?;
        self.text_of(id)?.link_at(index)
    }

    /// The byte index in a text closest to the cursor.
    fn index_under(&mut self, id: NodeId, cursor: Vec2) -> Option<usize> {
        let (layout, at) = self.layout_under(id, cursor)?;
        Some(layout.index_at(at.x(), at.y()))
    }

    /// Whether the cursor is on a text's glyphs.
    pub(super) fn on_text(&mut self, id: NodeId, cursor: Vec2) -> bool {
        self.layout_under(id, cursor)
            .is_some_and(|(layout, at)| layout.covers(at.x(), at.y()))
    }

    /// Starts selecting under the cursor: a caret position, the word on a double click, or the
    /// block between blank lines on a triple click.
    pub(super) fn start_selection(&mut self, id: NodeId, cursor: Vec2) -> bool {
        let Some(at) = self.index_under(id, cursor) else {
            return false;
        };
        let Some(text) = self.text_of(id).map(|l| l.text.clone()) else {
            return false;
        };
        let range = match self.input.clicks {
            2 => word_at(&text, at),
            3 => block_at(&text, at),
            _ => (at, at),
        };
        self.input.selection = vec![id];
        self.input.dragging = Some(Dragging::Select { id, word: range });
        self.set_selection(id, Some(range))
    }

    /// Moves the end of the selection to the cursor, the start stays where the press was. After a
    /// double click it grows by words, and after a triple click by blocks. Over another text the
    /// selection runs on through every text in between, in tree order.
    pub(super) fn extend_selection(
        &mut self,
        id: NodeId,
        word: (usize, usize),
        cursor: Vec2,
    ) -> bool {
        let Some((anchor, _)) = self.text_of(id).and_then(|l| l.selection) else {
            return false;
        };
        let global = self.input.global_select && !self.excluded(id);
        match self
            .selectable_at(cursor)
            .filter(|&over| !self.excluded(over))
        {
            Some(over) if over != id && global => {
                return self.extend_across(id, anchor, word, over, cursor);
            }
            // over what is left out, the selection stays as it was
            None if self.input.selection.len() > 1 => return false,
            _ => {}
        }

        let Some(at) = self.index_under(id, cursor) else {
            return false;
        };
        let selection = match self.input.clicks {
            2 | 3 => {
                let Some(text) = self.text_of(id).map(|l| l.text.clone()) else {
                    return false;
                };
                let around = if self.input.clicks == 2 {
                    word_at
                } else {
                    block_at
                };
                extend_words(word, around(&text, at))
            }
            _ => (anchor, at),
        };

        let mut changed = self.forget_all_but(id);
        changed |= self.set_selection(id, Some(selection));
        changed
    }

    /// The texts from `from` to `to` in tree order, both included, and whether `to` comes after
    /// `from`. This starts at the lowest node holding both, so what costs is the selection, not
    /// the tree. `None` for nodes of different trees.
    pub(crate) fn texts_between(&self, from: NodeId, to: NodeId) -> Option<(Vec<NodeId>, bool)> {
        let path = |mut id: NodeId| {
            let mut path = vec![id];
            while let Some(parent) = self.nodes.get(id)?.parent {
                path.push(parent);
                id = parent;
            }
            path.reverse();
            Some(path)
        };

        let (a, b) = (path(from)?, path(to)?);
        let shared = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        if shared == 0 || shared == a.len() || shared == b.len() {
            return None;
        }
        // which of the shared parent's children each end is in
        let children = &self.nodes.get(a[shared - 1])?.children;
        let at = |id| children.iter().position(|&c| c == id);
        let (ia, ib) = (at(a[shared])?, at(b[shared])?);
        let forward = ia < ib;
        let (first, last) = if forward { (from, to) } else { (to, from) };

        // a walk over those children and what is between them
        let mut stack: Vec<NodeId> = children[ia.min(ib)..=ia.max(ib)]
            .iter()
            .rev()
            .copied()
            .collect();
        let (mut found, mut started) = (Vec::new(), false);
        while let Some(id) = stack.pop() {
            let node = self.nodes.get(id)?;
            started |= id == first;
            if started
                && matches!(&node.element, Element::Text(l) if l.selectable && !l.exclude_from_global)
            {
                found.push(id);
            }
            if id == last {
                break;
            }
            stack.extend(node.children.iter().rev());
        }
        Some((found, forward))
    }

    /// Selects from `anchor` in the text `id` to the cursor in the text `over`, and everything
    /// between them. Texts that cannot be selected are left out.
    fn extend_across(
        &mut self,
        id: NodeId,
        anchor: usize,
        word: (usize, usize),
        over: NodeId,
        cursor: Vec2,
    ) -> bool {
        let Some((covered, forward)) = self.texts_between(id, over) else {
            return false;
        };
        let Some(at) = self.index_under(over, cursor) else {
            return false;
        };
        // after a double or triple click both ends are whole words or blocks
        let (anchor, at) = match self.input.clicks {
            clicks @ (2 | 3) => {
                let around = if clicks == 2 { word_at } else { block_at };
                let Some(text) = self.text_of(over).map(|l| l.text.clone()) else {
                    return false;
                };
                let edge = around(&text, at);
                match forward {
                    true => (word.0, edge.1),
                    false => (word.1, edge.0),
                }
            }
            _ => (anchor, at),
        };

        // what the selection no longer reaches
        let mut changed = false;
        let kept: std::collections::HashSet<NodeId> = covered.iter().copied().collect();
        for node in std::mem::take(&mut self.input.selection) {
            if !kept.contains(&node) {
                changed |= self.set_selection(node, None);
            }
        }

        // the first and last in part, all between them whole
        for &node in &covered {
            let len = self.text_of(node).map_or(0, |l| l.text.len());
            let range = if node == id {
                (anchor, if forward { len } else { 0 })
            } else if node == over {
                if forward { (0, at) } else { (at, len) }
            } else {
                (0, len)
            };
            changed |= self.set_selection(node, Some(range));
        }
        self.input.selection = covered;
        changed
    }

    /// Takes the selection off every text but `keep`.
    fn forget_all_but(&mut self, keep: NodeId) -> bool {
        let mut changed = false;
        for node in std::mem::take(&mut self.input.selection) {
            if node != keep {
                changed |= self.set_selection(node, None);
            }
        }
        self.input.selection = vec![keep];
        changed
    }

    pub fn clear_selection(&mut self) -> bool {
        let mut changed = false;
        for id in std::mem::take(&mut self.input.selection) {
            changed |= self.set_selection(id, None);
        }
        changed
    }

    /// The selected text, the pieces of several texts on lines of their own.
    pub fn selected_text(&self) -> Option<String> {
        let pieces: Vec<&str> = self
            .input
            .selection
            .iter()
            .filter_map(|&id| {
                let l = self.text_of(id)?;
                let (from, to) = l.selected_range()?;
                // the text can have been replaced since, so the range is not trusted
                l.text.get(from..to)
            })
            .collect();
        (!pieces.is_empty()).then(|| pieces.join("\n"))
    }

    /// Copy, select all and Escape for selected text. Returns true if the key was used.
    pub(super) fn selection_key(&mut self, key: &Key) -> bool {
        let Some(&id) = self.input.selection.first() else {
            return false;
        };
        let Key::Character(c) = key else {
            return false;
        };
        if !self.input.shortcut() {
            return false;
        }
        match c.to_lowercase().as_str() {
            "c" => {
                let Some(text) = self.selected_text() else {
                    return false;
                };
                crate::clipboard::set(&text);
                true
            }
            "a" => {
                let Some(len) = self.text_of(id).map(|l| l.text.len()) else {
                    return false;
                };
                self.forget_all_but(id);
                self.set_selection(id, Some((0, len)));
                true
            }
            _ => false,
        }
    }
}
