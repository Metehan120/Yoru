//! Timed work on the UI thread. Nothing here sleeps or spawns: the event loop is told when the
//! nearest task is due (`ControlFlow::WaitUntil` in `app`) and calls `run_tasks` once it wakes.

use std::time::{Duration, Instant};

use hashlink::LinkedHashMap;

use crate::{
    elements::{NodeId, UpdateHandler},
    renderer::{nodes::Nodes, render_tree::RenderTree},
};

/// The shortest period of a repeating task. A zero period would keep the event loop from sleeping.
const MIN_PERIOD: Duration = Duration::from_millis(1);

/// Names a scheduled task, to cancel it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TaskId(u64);

struct Task {
    /// The node the task belongs to. The task is dropped together with it.
    owner: NodeId,
    /// When it runs next.
    at: Instant,
    /// `Some` for a repeating task.
    period: Option<Duration>,
    /// Taken out while it runs, so the handler can borrow the whole tree.
    f: Option<UpdateHandler>,
}

#[derive(Default)]
pub(crate) struct Scheduler {
    tasks: LinkedHashMap<TaskId, Task>,
    next: u64,
}

impl Scheduler {
    /// Runs `f` after `delay`, and then every `period` if there is one. For a node that does not
    /// exist nothing is scheduled and the id is already dead.
    pub fn schedule(
        &mut self,
        nodes: &Nodes,
        owner: NodeId,
        delay: Duration,
        period: Option<Duration>,
        f: UpdateHandler,
    ) -> TaskId {
        let id = TaskId(self.next);
        self.next += 1;
        if nodes.contains(owner) {
            let task = Task {
                owner,
                at: Instant::now() + delay,
                period: period.map(|p| p.max(MIN_PERIOD)),
                f: Some(f),
            };
            self.tasks.insert(id, task);
        }
        id
    }

    /// Returns false if the task already ran or was removed.
    pub fn cancel(&mut self, id: TaskId) -> bool {
        self.tasks.remove(&id).is_some()
    }

    pub fn drop_orphans(&mut self, nodes: &Nodes) {
        self.tasks.retain(|_, task| nodes.contains(task.owner));
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.tasks.values().map(|task| task.at).min()
    }
}

impl RenderTree {
    /// Runs everything that is due and returns true if anything ran. A task stays scheduled while
    /// it runs, so it can cancel itself. A repeating task is timed from now, so after a stall it
    /// runs once instead of catching up.
    pub fn run_tasks(&mut self, now: Instant) -> bool {
        // collected first: tasks added by a running task wait for the next pass
        let due: Vec<TaskId> = self
            .tasks
            .tasks
            .iter()
            .filter(|(_, task)| task.at <= now)
            .map(|(&id, _)| id)
            .collect();
        let mut ran = false;

        for id in due {
            let Some(task) = self.tasks.tasks.get_mut(&id) else {
                continue;
            };
            let owner = task.owner;
            let Some(mut f) = task.f.take() else {
                continue;
            };

            f(&mut self.ui(), owner);
            ran = true;

            let Some(task) = self.tasks.tasks.get_mut(&id) else {
                continue;
            };
            match task.period {
                Some(period) => {
                    task.at = Instant::now() + period;
                    task.f = Some(f);
                }
                None => {
                    self.tasks.cancel(id);
                }
            }
        }
        ran
    }
}
