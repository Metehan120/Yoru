use winit::keyboard::Key;

use crate::{
    elements::{Element, Hit, NodeId, text::Label},
    renderer::{input::Dragging, render_tree::RenderTree},
    utils::{TextLayout, block_at, extend_words, word_at},
};

impl RenderTree {
    /// The selectable label a press at the cursor should select in. A clickable node on a higher
    /// layer covers the label, so it gets the press alone.
    pub(super) fn selectable_at(&self, cursor: [f32; 2]) -> Option<NodeId> {
        let label = self.top(cursor, Hit::Select)?;
        let layer = self.targets.get(&label)?.layer;
        let covered = self
            .top(cursor, Hit::Click)
            .and_then(|id| self.targets.get(&id))
            .is_some_and(|t| t.layer > layer);
        (!covered).then_some(label)
    }

    fn label(&self, id: NodeId) -> Option<&Label> {
        match &self.dynamic_tree.get(&id)?.element {
            Element::Label(l) => Some(l),
            _ => None,
        }
    }

    fn set_selection(&mut self, id: NodeId, selection: Option<(usize, usize)>) -> bool {
        let Some(node) = self.dynamic_tree.get_mut(&id) else {
            return false;
        };
        let Element::Label(l) = &mut node.element else {
            return false;
        };
        if l.selection == selection {
            return false;
        }
        l.selection = selection;
        self.touch(id);
        true
    }

    /// A label's text layout, and the cursor relative to the label.
    fn layout_under(&mut self, id: NodeId, cursor: [f32; 2]) -> Option<(TextLayout, f32, f32)> {
        let l = self.label(id)?;
        let (text, style, align) = (l.text.clone(), l.style, l.align);
        let (pos, width) = (l.geometry.pos, l.geometry.size.x());
        let layout =
            self.gpu
                .as_mut()?
                .text_layout(&text, style.font_size, width, align, style.font);
        Some((layout, cursor[0] - pos.x(), cursor[1] - pos.y()))
    }

    /// The byte index in a label's text closest to the cursor.
    fn index_under(&mut self, id: NodeId, cursor: [f32; 2]) -> Option<usize> {
        let (layout, x, y) = self.layout_under(id, cursor)?;
        Some(layout.index_at(x, y))
    }

    /// Whether the cursor is on a label's text.
    pub(super) fn on_text(&mut self, id: NodeId, cursor: [f32; 2]) -> bool {
        self.layout_under(id, cursor)
            .is_some_and(|(layout, x, y)| layout.covers(x, y))
    }

    /// Starts selecting under the cursor: a caret position, the word on a double click, or the
    /// block between blank lines on a triple click.
    pub(super) fn start_selection(&mut self, id: NodeId, cursor: [f32; 2]) -> bool {
        let Some(at) = self.index_under(id, cursor) else {
            return false;
        };
        let Some(text) = self.label(id).map(|l| l.text.clone()) else {
            return false;
        };
        let range = match self.clicks {
            2 => word_at(&text, at),
            3 => block_at(&text, at),
            _ => (at, at),
        };
        self.selection = Some(id);
        self.dragging = Some(Dragging::Select { id, word: range });
        self.set_selection(id, Some(range))
    }

    /// Moves the end of the selection to the cursor, the start stays where the press was. After a
    /// double click it grows by words, and after a triple click by blocks.
    pub(super) fn extend_selection(
        &mut self,
        id: NodeId,
        word: (usize, usize),
        cursor: [f32; 2],
    ) -> bool {
        let Some((anchor, _)) = self.label(id).and_then(|l| l.selection) else {
            return false;
        };
        let Some(at) = self.index_under(id, cursor) else {
            return false;
        };
        let selection = match self.clicks {
            2 | 3 => {
                let Some(text) = self.label(id).map(|l| l.text.clone()) else {
                    return false;
                };
                let around = if self.clicks == 2 { word_at } else { block_at };
                extend_words(word, around(&text, at))
            }
            _ => (anchor, at),
        };
        self.set_selection(id, Some(selection))
    }

    pub fn clear_selection(&mut self) -> bool {
        match self.selection.take() {
            Some(id) => self.set_selection(id, None),
            None => false,
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let l = self.label(self.selection?)?;
        let (from, to) = l.selected_range()?;
        // the text can have been replaced since, so the range is not trusted
        l.text.get(from..to).map(str::to_string)
    }

    /// Copy, select all and Escape for selected label text. Returns true if the key was used.
    pub(super) fn selection_key(&mut self, key: &Key) -> bool {
        let Some(id) = self.selection else {
            return false;
        };
        let Key::Character(c) = key else {
            return false;
        };
        if !self.shortcut() {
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
                let Some(len) = self.label(id).map(|l| l.text.len()) else {
                    return false;
                };
                self.set_selection(id, Some((0, len)));
                true
            }
            _ => false,
        }
    }
}
