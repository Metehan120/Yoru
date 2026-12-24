//! Turns what a drag carries into paths.

use std::path::PathBuf;

/// The files of a `text/uri-list`. Anything that is not a local file is left out.
pub(crate) fn paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter()
        .filter_map(|uri| decode(uri, cfg!(windows)))
        .map(PathBuf::from)
        .collect()
}

/// On Windows a drive follows the first slash, `file:///C:/a`, and a host is a network share,
/// `file://server/share/a`.
fn decode(uri: &str, windows: bool) -> Option<String> {
    let rest = uri.trim().strip_prefix("file://")?;
    // a host, which is empty or `localhost` for a local file, comes before the first slash
    let (host, mut rest) = rest.split_at(rest.find('/')?);
    let share = windows && !host.is_empty() && host != "localhost";
    if windows && rest.as_bytes().get(2) == Some(&b':') {
        rest = &rest[1..];
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if bytes.len() >= i + 3 => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    let path = String::from_utf8(out).ok()?;
    Some(if share {
        format!("//{host}{path}")
    } else {
        path
    })
}

#[cfg(test)]
mod test;
