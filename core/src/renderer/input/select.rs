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
        self.input.selection = Some(id);
        self.input.dragging = Some(Dragging::Select { id, word: range });
        self.set_selection(id, Some(range))
    }

    /// Moves the end of the selection to the cursor, the start stays where the press was. After a
    /// double click it grows by words, and after a triple click by blocks.
    pub(super) fn extend_selection(
        &mut self,
        id: NodeId,
        word: (usize, usize),
        cursor: Vec2,
    ) -> bool {
        let Some((anchor, _)) = self.text_of(id).and_then(|l| l.selection) else {
            return false;
        };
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
        self.set_selection(id, Some(selection))
    }

    pub fn clear_selection(&mut self) -> bool {
        match self.input.selection.take() {
            Some(id) => self.set_selection(id, None),
            None => false,
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let l = self.text_of(self.input.selection?)?;
        let (from, to) = l.selected_range()?;
        // the text can have been replaced since, so the range is not trusted
        l.text.get(from..to).map(str::to_string)
    }

    /// Copy, select all and Escape for selected text. Returns true if the key was used.
    pub(super) fn selection_key(&mut self, key: &Key) -> bool {
        let Some(id) = self.input.selection else {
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
                self.set_selection(id, Some((0, len)));
                true
            }
            _ => false,
        }
    }
}
