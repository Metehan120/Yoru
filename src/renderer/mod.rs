//! The tree of elements behind each window, and what is done with it each frame. Nothing here is
//! public, so this is for people working on Yoru itself.
//!
//! - `render_tree`: one window's state, with its nodes, input, tasks and the GPU once it exists.
//! - `nodes` and `arena`: the tree. Ids are a slot and a generation, so a lookup is an array index
//!   and the id of a removed node finds nothing.
//! - `layout` and `draw`: measuring, and the pass that places every node and fills the `Scene`. It
//!   runs again, up to three times, when a result depends on the layout it feeds.
//! - `paint`: turns elements into draw items, layers and hit targets.
//! - `input`: finds what an event goes to, using the hit targets from the last layout.
//! - `tasks` and `animation`: timed work, run on the UI thread when the event loop wakes.
//! - `debug`: the debug overlay and the reports behind it.
//!
//! A change marks the tree dirty, `relayout` when a size may have changed and `repaint` when not,
//! and the next frame lays out and uploads only if it is marked. Otherwise the frame is drawn from
//! what the GPU already holds.

pub(crate) mod animation;
pub(crate) mod arena;
pub(crate) mod debug;
pub(crate) mod draw;
pub(crate) mod input;
pub(crate) mod layout;
pub(crate) mod nodes;
pub(crate) mod paint;
#[cfg(feature = "profile")]
pub(crate) mod profile;
pub(crate) mod render_tree;
pub(crate) mod tasks;

#[cfg(test)]
mod test;

/// Times the rest of the block as a `profile::Stage`, or until `end` of the given name. Nothing
/// without the `profile` feature.
macro_rules! timed {
    ($stage:ident) => {
        timed!(_time = $stage);
    };
    ($name:ident = $stage:ident) => {
        #[cfg(feature = "profile")]
        let $name = crate::renderer::profile::scope(crate::renderer::profile::Stage::$stage);
    };
    (end $name:ident) => {
        #[cfg(feature = "profile")]
        drop($name);
    };
}
pub(crate) use timed;

/// For ids that must not repeat between windows.
pub(crate) fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
