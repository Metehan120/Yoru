pub(crate) mod animation;
pub(crate) mod arena;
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
