use super::editor::Editor;

fn typed(text: &str) -> Editor {
    let mut editor = Editor::new(false, false);
    editor.insert(text);
    editor
}

#[test]
fn single_lines_drop_control_characters() {
    assert_eq!(typed("a\r\nb\tc").text, "abc");
    let mut editor = Editor::new(true, false);
    editor.insert("a\r\nb\tc");
    assert_eq!(editor.text, "a\nbc");
}

#[test]
fn typing_replaces_the_selection() {
    let mut editor = typed("hello world");
    editor.move_to(6, false);
    editor.move_to(11, true);
    assert_eq!(editor.selection(), Some((6, 11)));
    editor.insert("there");
    assert_eq!((editor.text.as_str(), editor.caret), ("hello there", 11));
}

#[test]
fn deleting_takes_graphemes_or_words() {
    let mut editor = typed("one two e\u{301}");
    assert!(editor.backspace(false));
    assert_eq!(editor.text, "one two ");
    assert!(editor.backspace(true));
    assert_eq!(editor.text, "one ");
    editor.move_to(0, false);
    assert!(!editor.backspace(false));
    assert!(editor.delete(true));
    assert_eq!(editor.text, " ");
}

#[test]
fn secret_fields_hide_text_and_words() {
    let mut editor = Editor::new(false, true);
    editor.insert("ab cd");
    assert_eq!(editor.masked(&editor.text).chars().count(), 5);
    assert_eq!(editor.before(true), 0);
    let view = editor.to_view(&editor.text, 2);
    assert_eq!(view, 2 * '\u{2022}'.len_utf8());
    assert_eq!(editor.from_view(&editor.text, view), 2);
    assert_eq!(editor.select_at(1, 2, true), 3);
    assert_eq!(editor.selection(), Some((0, 5)));
}

fn type_each(editor: &mut Editor, text: &str) {
    for c in text.chars() {
        editor.insert(&c.to_string());
    }
}

#[test]
fn undo_takes_back_words_and_redo_brings_them_back() {
    let mut editor = Editor::new(false, false);
    type_each(&mut editor, "one two");
    assert!(editor.undo());
    assert_eq!((editor.text.as_str(), editor.caret), ("one ", 4));
    assert!(editor.undo());
    assert!(!editor.undo());
    assert_eq!(editor.text, "");

    assert!(editor.redo());
    assert!(editor.redo());
    assert!(!editor.redo());
    assert_eq!((editor.text.as_str(), editor.caret), ("one two", 7));

    // a new edit drops what could be done again
    editor.undo();
    editor.insert("x");
    assert!(!editor.redo());
    assert_eq!(editor.text, "one x");
}

#[test]
fn undo_restores_a_replaced_selection() {
    let mut editor = typed("hello world");
    editor.move_to(6, false);
    editor.move_to(11, true);
    type_each(&mut editor, "you");
    assert_eq!(editor.text, "hello you");
    editor.undo();
    assert_eq!(editor.text, "hello world");
    assert_eq!(editor.selection(), Some((6, 11)));
}

#[test]
fn deleting_in_a_row_is_one_step_until_the_caret_moves() {
    let mut editor = typed("abcd e\u{301}f");
    editor.backspace(false);
    editor.backspace(false);
    assert_eq!(editor.text, "abcd ");
    editor.move_to(0, false);
    editor.delete(false);
    editor.delete(false);
    assert_eq!(editor.text, "cd ");
    editor.undo();
    assert_eq!((editor.text.as_str(), editor.caret), ("abcd ", 0));
    editor.undo();
    assert_eq!(editor.text, "abcd e\u{301}f");
}

#[test]
fn a_secret_is_undone_whole_and_a_new_text_starts_over() {
    let mut editor = Editor::new(false, true);
    type_each(&mut editor, "ab cd");
    editor.undo();
    assert_eq!(editor.text, "");

    editor.insert("ab");
    editor.set_text("ab");
    assert!(editor.undo());
    editor.set_text("other");
    assert!(!editor.undo() && !editor.redo());
    editor.take();
    assert!(!editor.undo());
}

#[test]
fn the_shortcuts_undo_and_redo() {
    let mut editor = typed("a");
    assert!(super::shortcut(&mut editor, "z", false));
    assert!(super::shortcut(&mut editor, "z", true));
    assert!(super::shortcut(&mut editor, "z", false));
    assert!(super::shortcut(&mut editor, "y", false));
    assert_eq!(editor.text, "a");
}

#[test]
fn command_and_an_arrow_go_to_the_ends_on_a_mac() {
    use super::field::mac_key;
    use crate::input::{Key, NamedKey};
    let named = |key| Key::Named(key);
    for (key, becomes) in [
        (NamedKey::ArrowLeft, (NamedKey::Home, false)),
        (NamedKey::ArrowRight, (NamedKey::End, false)),
        (NamedKey::ArrowUp, (NamedKey::Home, true)),
        (NamedKey::ArrowDown, (NamedKey::End, true)),
    ] {
        assert_eq!(mac_key(&named(key), true), (named(becomes.0), becomes.1));
        assert_eq!(mac_key(&named(key), false), (named(key), false));
    }
}
