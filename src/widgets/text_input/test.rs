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
