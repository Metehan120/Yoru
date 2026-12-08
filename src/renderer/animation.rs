//! Work that runs once per frame until its time is up. While there is any, `app` keeps asking for
//! frames, so the display paces it.

use std::time::{Duration, Instant};

use hashlink::LinkedHashMap;

use crate::{
    Ui,
    raw_elements::NodeId,
    renderer::{next_id, nodes::Nodes, render_tree::RenderTree, tasks::TaskId},
    utils::Ease,
};

type Step = Box<dyn FnMut(&mut Ui, NodeId, f32)>;

struct Animation {
    owner: NodeId,
    /// Without a window yet it is set by the first frame, so the wait does not count.
    start: Option<Instant>,
    duration: Duration,
    ease: Ease,
    /// Taken out while it runs.
    f: Option<Step>,
}

#[derive(Default)]
pub(crate) struct Animations {
    list: LinkedHashMap<TaskId, Animation>,
}

impl Animations {
    pub fn add(
        &mut self,
        nodes: &Nodes,
        owner: NodeId,
        duration: Duration,
        ease: Ease,
        start: Option<Instant>,
        f: Step,
    ) -> TaskId {
        let id = TaskId(next_id());
        if nodes.contains(owner) {
            let animation = Animation {
                owner,
                start,
                duration,
                ease,
                f: Some(f),
            };
            self.list.insert(id, animation);
        }
        id
    }

    pub fn cancel(&mut self, id: TaskId) -> bool {
        self.list.remove(&id).is_some()
    }

    pub fn drop_orphans(&mut self, nodes: &Nodes) {
        self.list
            .retain(|_, animation| nodes.contains(animation.owner));
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

impl RenderTree {
    pub fn run_animations(&mut self, now: Instant) {
        if self.animations.is_empty() {
            return;
        }
        // collected first: animations added by a running one start on the next frame
        let ids: Vec<TaskId> = self.animations.list.keys().copied().collect();
        for id in ids {
            let Some(animation) = self.animations.list.get_mut(&id) else {
                continue;
            };
            let Some(mut f) = animation.f.take() else {
                continue;
            };
            let passed = now.saturating_duration_since(*animation.start.get_or_insert(now));
            let done = passed >= animation.duration;
            let t = if done {
                1.0
            } else {
                passed.as_secs_f32() / animation.duration.as_secs_f32()
            };
            let (owner, eased) = (animation.owner, animation.ease.apply(t));

            f(&mut self.ui(), owner, eased);

            if done {
                self.animations.cancel(id);
            } else if let Some(animation) = self.animations.list.get_mut(&id) {
                animation.f = Some(f);
            }
        }
    }
}
