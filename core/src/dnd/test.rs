use std::path::PathBuf;

use super::paths;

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
