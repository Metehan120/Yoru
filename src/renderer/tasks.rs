//! Timed work on the UI thread. Nothing here sleeps or spawns: the event loop is told when the
//! nearest task is due (`ControlFlow::WaitUntil` in `app`) and calls `run_tasks` once it wakes.

use std::time::{Duration, Instant};

use crate::{
    elements::{NodeId, UpdateHandler},
    renderer::render_tree::RenderTree,
    ui::Ui,
};

/// The shortest period of a repeating task. A zero period would keep the event loop from sleeping.
const MIN_PERIOD: Duration = Duration::from_millis(1);

/// Names a scheduled task, to cancel it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TaskId(u64);

pub struct Task {
    /// The node the task belongs to. The task is dropped together with it.
    owner: NodeId,
    /// When it runs next.
    at: Instant,
    /// `Some` for a repeating task.
    period: Option<Duration>,
    /// Taken out while it runs, so the handler can borrow the whole tree.
    f: Option<UpdateHandler>,
}

impl RenderTree {
    /// Schedules `f` to run after `delay`, and then every `period` if there is one.
    /// For a node that does not exist nothing is scheduled and the id is already dead.
    pub fn schedule(
        &mut self,
        owner: NodeId,
        delay: Duration,
        period: Option<Duration>,
        f: UpdateHandler,
    ) -> TaskId {
        let id = TaskId(self.next_task);
        self.next_task += 1;

        if self.dynamic_tree.contains_key(&owner) {
            self.tasks.insert(
                id,
                Task {
                    owner,
                    at: Instant::now() + delay,
                    period: period.map(|p| p.max(MIN_PERIOD)),
                    f: Some(f),
                },
            );
        }
        id
    }

    /// Removes a task. Returns false if it already ran or was removed.
    pub fn cancel(&mut self, id: TaskId) -> bool {
        self.tasks.remove(&id).is_some()
    }

    /// Drops the tasks of nodes that are gone.
    pub fn drop_orphan_tasks(&mut self) {
        self.tasks
            .retain(|_, task| self.dynamic_tree.contains_key(&task.owner));
    }

    /// When the event loop has to wake up next, if at all.
    pub fn next_deadline(&self) -> Option<Instant> {
        self.tasks.values().map(|task| task.at).min()
    }

    /// Runs everything that is due and returns true if anything ran. A task stays in the map while
    /// it runs, so cancelling itself works like cancelling any other. A repeating task is timed
    /// from now, so after a stall it runs once instead of catching up.
    pub fn run_tasks(&mut self, now: Instant) -> bool {
        // collected first: tasks added by a running task wait for the next pass
        let due: Vec<TaskId> = self
            .tasks
            .iter()
            .filter(|(_, task)| task.at <= now)
            .map(|(&id, _)| id)
            .collect();
        let mut ran = false;

        for id in due {
            let Some(task) = self.tasks.get_mut(&id) else {
                continue;
            };
            let owner = task.owner;
            let Some(mut f) = task.f.take() else {
                continue;
            };

            f(
                &mut Ui {
                    tree: &mut *self,
                    parent: None,
                },
                owner,
            );
            ran = true;

            let Some(task) = self.tasks.get_mut(&id) else {
                continue;
            };
            match task.period {
                Some(period) => {
                    task.at = Instant::now() + period;
                    task.f = Some(f);
                }
                None => {
                    self.tasks.remove(&id);
                }
            }
        }
        ran
    }
}
