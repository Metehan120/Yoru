use std::path::PathBuf;

use super::{decode, paths};

fn one(uri: &str) -> Vec<PathBuf> {
    paths(&[uri.to_string()])
}

#[test]
fn local_files_become_paths() {
    assert_eq!(
        one("file:///home/a/video.mkv"),
        [PathBuf::from("/home/a/video.mkv")]
    );
    assert_eq!(one("file://localhost/tmp/x"), [PathBuf::from("/tmp/x")]);
}

#[test]
fn escapes_are_decoded() {
    assert_eq!(
        one("file:///home/a/my%20movie%20%28final%29.mp4"),
        [PathBuf::from("/home/a/my movie (final).mp4")]
    );
    // two bytes of one character
    assert_eq!(one("file:///t/%C3%A7"), [PathBuf::from("/t/ç")]);
}

#[test]
fn what_is_not_a_local_file_is_left_out() {
    let uris = [
        "https://example.com/a.mp4",
        "file:///ok",
        "file://",
        "file:///bad%zz",
    ];
    let uris: Vec<String> = uris.iter().map(|u| u.to_string()).collect();
    assert_eq!(paths(&uris), [PathBuf::from("/ok")]);
}

#[test]
fn windows_drives_and_shares_become_paths() {
    let windows = |uri| decode(uri, true);
    assert_eq!(
        windows("file:///C:/my%20dir/a.txt").as_deref(),
        Some("C:/my dir/a.txt")
    );
    assert_eq!(windows("file://localhost/C:/a").as_deref(), Some("C:/a"));
    assert_eq!(
        windows("file://nas/films/a%20b.mkv").as_deref(),
        Some("//nas/films/a b.mkv")
    );
    // elsewhere that is a file like any other
    assert_eq!(decode("file:///C:/a", false).as_deref(), Some("/C:/a"));
}

#[test]
fn a_dragged_path_comes_back_as_it_was() {
    for (path, windows) in [
        ("/home/a b/c#d%.txt", false),
        ("/tmp/\u{e9}", false),
        ("C:/a b/c", true),
        ("//server/share/a", true),
    ] {
        let uri = super::encode(path.as_bytes(), windows);
        assert!(!uri.contains(' ') && !uri.contains('#'), "{uri}");
        assert_eq!(super::decode(&uri, windows).as_deref(), Some(path));
    }
    assert_eq!(super::encode(b"C:\\a", true), "file:///C:/a");
}
