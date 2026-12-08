pub(crate) mod animation;
pub(crate) mod arena;
pub(crate) mod draw;
pub(crate) mod input;
pub(crate) mod layout;
pub(crate) mod nodes;
pub(crate) mod paint;
pub(crate) mod render_tree;
pub(crate) mod tasks;

#[cfg(test)]
mod test;

/// For ids that must not repeat between windows.
pub(crate) fn next_id() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}
