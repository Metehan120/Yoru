//! The thread image pages are made on and pixels are uploaded from, with the feature
//! `thread-pool`. One thread takes the jobs in the order they came, so a page is there before the
//! pixels for it, and a space that is used again is written in the order it was asked for.

use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{Sender, SyncSender, channel, sync_channel},
    },
    thread::JoinHandle,
};

use super::image_pipeline::{Lazy, make_page, write};
use crate::app::Waker;

enum Job {
    Make {
        page: Arc<Lazy>,
        size: [u32; 2],
    },
    Upload {
        page: Arc<Lazy>,
        queue: wgpu::Queue,
        at: [u32; 2],
        size: [u32; 2],
        rgba: Arc<Vec<u8>>,
    },
    /// Answered when every job before it is done.
    Fence(SyncSender<()>),
    Waker(Waker),
}

pub struct Worker {
    /// `Some` until it is dropped, which is what ends the thread.
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    /// The jobs that are not done.
    left: Arc<AtomicUsize>,
}

/// The thread holds the device, and letting go of it while the process exits can crash.
impl Drop for Worker {
    fn drop(&mut self) {
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Worker {
    pub fn new(
        device: wgpu::Device,
        layout: wgpu::BindGroupLayout,
        sampler: wgpu::Sampler,
    ) -> Self {
        let (jobs, queue) = channel();
        let left = Arc::new(AtomicUsize::new(0));
        let done_one = left.clone();
        let thread = std::thread::Builder::new()
            .name("yoru-images".into())
            .spawn(move || {
                let mut waker = Waker::default();
                for job in queue {
                    match job {
                        Job::Make { page, size } => {
                            page.set(make_page(&device, &layout, &sampler, size));
                        }
                        Job::Upload {
                            page,
                            queue,
                            at,
                            size,
                            rgba,
                        } => {
                            write(&queue, &page.wait().texture, at, size, &rgba);
                            waker.request_redraw();
                        }
                        Job::Fence(done) => {
                            let _ = done.send(());
                        }
                        Job::Waker(new) => waker = new,
                    }
                    done_one.fetch_sub(1, Ordering::Release);
                }
            })
            .expect("could not start the thread of the images");
        Self {
            jobs: Some(jobs),
            thread: Some(thread),
            left,
        }
    }

    /// False if the thread is gone.
    fn send(&self, job: Job) -> bool {
        self.left.fetch_add(1, Ordering::Relaxed);
        self.jobs
            .as_ref()
            .is_some_and(|jobs| jobs.send(job).is_ok())
    }

    pub fn make(&self, page: Arc<Lazy>, size: [u32; 2]) {
        self.send(Job::Make { page, size });
    }

    pub fn upload(
        &self,
        page: Arc<Lazy>,
        queue: wgpu::Queue,
        at: [u32; 2],
        size: [u32; 2],
        rgba: Arc<Vec<u8>>,
    ) {
        self.send(Job::Upload {
            page,
            queue,
            at,
            size,
            rgba,
        });
    }

    pub fn set_waker(&self, waker: Waker) {
        self.send(Job::Waker(waker));
    }

    /// Whether everything sent so far is done. Only the thread that sends can rely on it.
    pub fn is_idle(&self) -> bool {
        self.left.load(Ordering::Acquire) == 0
    }

    /// Waits until everything sent so far is done.
    pub fn idle(&self) {
        // a canvas asks on every redraw, which should not cost a trip to the thread
        if self.is_idle() {
            return;
        }
        let (done, wait) = sync_channel(1);
        if self.send(Job::Fence(done)) {
            let _ = wait.recv();
        }
    }
}
