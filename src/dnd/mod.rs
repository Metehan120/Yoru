//! Turns what a drag carries into paths.

use std::path::PathBuf;

/// The files of a `text/uri-list`. Anything that is not a local file is left out.
pub(crate) fn paths(uris: &[String]) -> Vec<PathBuf> {
    uris.iter().filter_map(|uri| path(uri)).collect()
}

fn path(uri: &str) -> Option<PathBuf> {
    let rest = uri.trim().strip_prefix("file://")?;
    // a host, which is empty or `localhost` for a local file, comes before the first slash
    let rest = &rest[rest.find('/')?..];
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
    String::from_utf8(out).ok().map(PathBuf::from)
}

#[cfg(test)]
mod test;
