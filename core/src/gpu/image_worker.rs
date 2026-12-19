//! The thread image pages are made on and pixels are uploaded from, with the feature
//! `thread-pool`. One thread takes the jobs in the order they came, so a page is there before the
//! pixels for it, and a space that is used again is written in the order it was asked for.

use std::sync::Arc;

use flume::{Sender, unbounded};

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
    Fence(Sender<()>),
    Waker(Waker),
}

pub struct Worker {
    jobs: Sender<Job>,
}

impl Worker {
    pub fn new(
        device: wgpu::Device,
        pipeline: wgpu::RenderPipeline,
        screen: wgpu::Buffer,
        sampler: wgpu::Sampler,
    ) -> Self {
        let (jobs, queue) = unbounded();
        std::thread::Builder::new()
            .name("yoru-images".into())
            .spawn(move || {
                let mut waker = Waker::default();
                for job in queue {
                    match job {
                        Job::Make { page, size } => {
                            page.set(make_page(&device, &pipeline, &screen, &sampler, size));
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
                }
            })
            .expect("could not start the thread of the images");
        Self { jobs }
    }

    pub fn make(&self, page: Arc<Lazy>, size: [u32; 2]) {
        let _ = self.jobs.send(Job::Make { page, size });
    }

    pub fn upload(
        &self,
        page: Arc<Lazy>,
        queue: wgpu::Queue,
        at: [u32; 2],
        size: [u32; 2],
        rgba: Arc<Vec<u8>>,
    ) {
        let _ = self.jobs.send(Job::Upload {
            page,
            queue,
            at,
            size,
            rgba,
        });
    }

    pub fn set_waker(&self, waker: Waker) {
        let _ = self.jobs.send(Job::Waker(waker));
    }

    /// Waits until everything sent so far is done.
    pub fn idle(&self) {
        let (done, wait) = flume::bounded(1);
        if self.jobs.send(Job::Fence(done)).is_ok() {
            let _ = wait.recv();
        }
    }
}
