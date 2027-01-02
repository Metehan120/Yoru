//! What is dragged in from other apps, and out to them.

use std::path::{Path, PathBuf};

use winit::{
    data_transfer::{
        DataTransferId, DataTransferSend, DataTransferSendBuilder, SendData, TypeHint,
    },
    icon::{Icon, RgbaIcon},
};

use crate::{Ui, renderer::render_tree::RenderTree};

/// Told whether the drag ended in a drop.
pub(crate) type DragEnd = Box<dyn FnOnce(&mut Ui, bool)>;

enum Carried {
    Text(String),
    Files(Vec<String>),
}

/// What `Ui::start_drag` drags to another app.
pub struct DragOut {
    carried: Carried,
    pub(crate) icon: Option<Icon>,
    pub(crate) on_end: Option<DragEnd>,
}

impl DragOut {
    pub fn text(text: impl Into<String>) -> Self {
        Self::new(Carried::Text(text.into()))
    }

    /// Relative paths are taken from the current directory. The target gets a copy of them.
    pub fn files<I>(paths: I) -> Self
    where
        I: IntoIterator,
        I::Item: AsRef<Path>,
    {
        let uris = paths
            .into_iter()
            .filter_map(|path| std::path::absolute(path).ok())
            .map(|path| encode(path.as_os_str().as_encoded_bytes(), cfg!(windows)))
            .collect();
        Self::new(Carried::Files(uris))
    }

    fn new(carried: Carried) -> Self {
        Self {
            carried,
            icon: None,
            on_end: None,
        }
    }

    /// `width` by `height` RGBA pixels shown at the cursor. Ignored if `rgba` does not hold that
    /// many.
    pub fn icon(mut self, rgba: Vec<u8>, width: u32, height: u32) -> Self {
        self.icon = RgbaIcon::new(rgba, width, height).ok().map(Icon::from);
        self
    }

    /// Called once the drag is over, with whether something took it. Also called, with false,
    /// when the desktop would not start it.
    pub fn on_end<F: FnOnce(&mut Ui, bool) + 'static>(mut self, f: F) -> Self {
        self.on_end = Some(Box::new(f));
        self
    }

    /// The form winit sends.
    pub(crate) fn send_data(self) -> Box<dyn DataTransferSend> {
        match self.carried {
            Carried::Text(text) => DataTransferSendBuilder::new(text)
                .with_type(TypeHint::Plaintext, |text, _| Some(text.clone()))
                .build(),
            Carried::Files(uris) => DataTransferSendBuilder::new(uris)
                .with_type(TypeHint::UriList, |uris, _| {
                    Some(SendData::Uris(uris.clone()))
                })
                .build(),
        }
    }
}

/// The `file:` URI of an absolute path, what `decode` takes apart.
fn encode(path: &[u8], windows: bool) -> String {
    use std::fmt::Write;
    let path: Vec<u8> = path
        .iter()
        .map(|&b| if windows && b == b'\\' { b'/' } else { b })
        .collect();
    // a network share brings its host, and a drive goes after an empty one
    let (mut uri, path) = match path.strip_prefix(b"//") {
        Some(share) if windows => (String::from("file://"), share),
        _ if windows => (String::from("file:///"), &path[..]),
        _ => (String::from("file://"), &path[..]),
    };
    for &byte in path {
        if byte.is_ascii_alphanumeric() || b"-._~/:".contains(&byte) {
            uri.push(byte.into());
        } else {
            // writing to a string does not fail
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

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

impl RenderTree {
    /// Tells whoever started the drag `id` how it ended. True if that changed anything.
    pub(crate) fn drag_ended(&mut self, id: DataTransferId, dropped: bool) -> bool {
        let Some((_, f)) = self.outgoing.take_if(|(ours, _)| *ours == id) else {
            return false;
        };
        f(&mut self.ui(), dropped);
        self.nodes.is_dirty()
    }
}

#[cfg(test)]
mod test;
