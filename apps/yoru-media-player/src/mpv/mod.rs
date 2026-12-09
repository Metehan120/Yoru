//! libmpv through the `libmpv2` crate, rendering with OpenGL into textures that wgpu shares, see
//! `egl`. Decoding is on the GPU where it can be, and the frames stay there.

mod egl;

use std::{
    cell::{Cell, RefCell},
    ffi::{c_char, c_int, c_void},
    fs::File,
    os::fd::AsRawFd,
    ptr,
};

use libmpv2::Mpv;
use libmpv2_sys::{
    MPV_RENDER_API_TYPE_OPENGL, mpv_opengl_drm_params_v2, mpv_opengl_fbo, mpv_opengl_init_params,
    mpv_render_context, mpv_render_context_create, mpv_render_context_free,
    mpv_render_context_render, mpv_render_context_set_update_callback, mpv_render_context_update,
    mpv_render_param, mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
    mpv_render_param_type_MPV_RENDER_PARAM_DRM_DISPLAY_V2,
    mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
    mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
    mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
    mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME,
};
use yoru::wgpu;

use egl::{Egl, Loader, Target};

/// Frames are never larger than the image atlas allows.
const MAX_SIDE: i64 = 4096;

/// VA-API first, which hands its surfaces to OpenGL without copying them. The rest are for what it
/// cannot decode, and mpv falls back to the CPU after them.
const HARDWARE: &str = "vaapi,vaapi-copy,auto-copy";

pub struct Frame {
    pub texture: wgpu::Texture,
    pub width: u32,
    pub height: u32,
}

pub struct Player {
    // the render context is freed in `drop`, before the OpenGL context and mpv
    context: *mut mpv_render_context,
    target: RefCell<Option<Target>>,
    egl: Box<Egl>,
    mpv: Box<Mpv>,
    // VA-API decodes on this node, and mpv holds it until the context is freed
    _node: Option<File>,
    failed: Cell<bool>,
}

/// What mpv asks to resolve GL functions with.
unsafe extern "C" fn lookup(loader: *mut c_void, name: *const c_char) -> *mut c_void {
    // SAFETY: `loader` is the `Loader` kept in the boxed `Egl`, which outlives the context
    unsafe { (*(loader as *const Loader))(name) }
}

unsafe extern "C" fn wake(data: *mut c_void) {
    // SAFETY: `data` is the boxed callback leaked in `Player::new`
    let callback = unsafe { &*(data as *const Box<dyn Fn() + Send + Sync>) };
    callback();
}

/// The GPU's render node, which decoding goes through.
fn render_node() -> Option<File> {
    let mut nodes: Vec<_> = std::fs::read_dir("/dev/dri")
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("renderD"))
        })
        .collect();
    nodes.sort();
    nodes.into_iter().find_map(|path| File::open(path).ok())
}

impl Player {
    /// `on_frame` is called from an mpv thread whenever a new frame is ready.
    pub fn new(on_frame: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let egl = Box::new(Egl::new()?);
        let mpv = Box::new(
            Mpv::with_initializer(|init| {
                init.set_option("vo", "libmpv")?;
                init.set_option("idle", "yes")?;
                init.set_option("keep-open", "yes")?;
                init.set_option("hwdec", HARDWARE)?;
                // the texture is shown as it is, so no transparency in it, if this mpv knows how
                init.set_option("alpha", "no").ok();
                Ok(())
            })
            .map_err(|e| format!("could not start mpv: {e}"))?,
        );

        let node = render_node();
        let mut drm = mpv_opengl_drm_params_v2 {
            fd: -1,
            crtc_id: -1,
            connector_id: -1,
            atomic_request_ptr: ptr::null_mut(),
            render_fd: node.as_ref().map_or(-1, |n| n.as_raw_fd()),
        };
        let mut init = mpv_opengl_init_params {
            get_proc_address: Some(lookup),
            get_proc_address_ctx: &egl.loader as *const Loader as *mut c_void,
        };
        let mut params = [
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_API_TYPE,
                data: MPV_RENDER_API_TYPE_OPENGL.as_ptr() as *mut c_void,
            },
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: &mut init as *mut _ as *mut c_void,
            },
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_DRM_DISPLAY_V2,
                data: &mut drm as *mut _ as *mut c_void,
            },
            mpv_render_param {
                type_: 0,
                data: ptr::null_mut(),
            },
        ];
        let mut context = ptr::null_mut();
        // SAFETY: the OpenGL context is current, and the parameters end with an invalid one
        let status = unsafe {
            mpv_render_context_create(&mut context, mpv.ctx.as_ptr(), params.as_mut_ptr())
        };
        if status < 0 {
            return Err(format!("no OpenGL renderer: error {status}"));
        }

        let callback: Box<Box<dyn Fn() + Send + Sync>> = Box::new(Box::new(on_frame));
        // SAFETY: the callback is leaked, so it outlives the context
        unsafe {
            mpv_render_context_set_update_callback(
                context,
                Some(wake),
                Box::into_raw(callback) as *mut c_void,
            );
        }
        Ok(Self {
            context,
            target: RefCell::new(None),
            egl,
            mpv,
            _node: node,
            failed: Cell::new(false),
        })
    }

    pub fn load(&self, path: &str) {
        self.mpv.command("loadfile", &[path]).ok();
    }

    pub fn paused(&self) -> bool {
        self.mpv.get_property::<bool>("pause").unwrap_or(false)
    }

    pub fn set_paused(&self, paused: bool) {
        self.mpv.set_property("pause", paused).ok();
    }

    /// Seconds into the file, if one is playing.
    pub fn position(&self) -> Option<f64> {
        self.mpv.get_property("time-pos").ok()
    }

    pub fn duration(&self) -> Option<f64> {
        self.mpv.get_property("duration").ok()
    }

    pub fn seek_to(&self, seconds: f64) {
        self.mpv.set_property("time-pos", seconds).ok();
    }

    /// From 0 to 100.
    pub fn set_volume(&self, volume: f64) {
        self.mpv.set_property("volume", volume).ok();
    }

    /// Whether the GPU is asked to decode. It takes effect from the next file.
    pub fn set_hardware(&self, on: bool) {
        self.mpv
            .set_property("hwdec", if on { HARDWARE } else { "no" })
            .ok();
    }

    /// The decoder in use for the current video, `None` while the CPU decodes.
    pub fn hardware(&self) -> Option<String> {
        self.mpv
            .get_property::<String>("hwdec-current")
            .ok()
            .filter(|name| !name.is_empty() && name != "no")
    }

    /// The next frame if there is a new one, as a texture of `device`, which needs
    /// `VULKAN_EXTERNAL_MEMORY_DMA_BUF`. The texture is reused until the video changes size, so
    /// hand it on before asking again.
    pub fn frame(&self, device: &wgpu::Device) -> Option<Frame> {
        // the window's graphics start after this player and can unbind the context
        self.egl.bind();
        // SAFETY: the context is alive until `drop`
        let flags = unsafe { mpv_render_context_update(self.context) };
        if flags & mpv_render_update_flag_MPV_RENDER_UPDATE_FRAME as u64 == 0 {
            return None;
        }
        let (mut width, mut height) = (
            self.mpv.get_property::<i64>("dwidth").ok()?,
            self.mpv.get_property::<i64>("dheight").ok()?,
        );
        if width <= 0 || height <= 0 {
            return None;
        }
        let over = width.max(height);
        if over > MAX_SIDE {
            (width, height) = (width * MAX_SIDE / over, height * MAX_SIDE / over);
        }
        let (width, height) = (width.max(1) as u32, height.max(1) as u32);

        let mut slot = self.target.borrow_mut();
        if slot
            .as_ref()
            .is_none_or(|t| (t.texture.width(), t.texture.height()) != (width, height))
        {
            if let Some(old) = slot.take() {
                self.egl.destroy(old);
            }
            match self.egl.target(device, width, height) {
                Ok(target) => *slot = Some(target),
                Err(e) => {
                    if !self.failed.replace(true) {
                        eprintln!("video: {e}");
                    }
                    return None;
                }
            }
        }
        let target = slot.as_ref()?;
        let mut fbo = mpv_opengl_fbo {
            fbo: target.fbo as c_int,
            w: width as c_int,
            h: height as c_int,
            internal_format: 0,
        };
        // the texture is read from its first row down, so no flip for OpenGL's bottom-up rows
        let mut flip: c_int = 0;
        let mut params = [
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_OPENGL_FBO,
                data: &mut fbo as *mut _ as *mut c_void,
            },
            mpv_render_param {
                type_: mpv_render_param_type_MPV_RENDER_PARAM_FLIP_Y,
                data: &mut flip as *mut _ as *mut c_void,
            },
            mpv_render_param {
                type_: 0,
                data: ptr::null_mut(),
            },
        ];
        // SAFETY: the OpenGL context is current and `fbo` is the framebuffer of `target`
        if unsafe { mpv_render_context_render(self.context, params.as_mut_ptr()) } < 0 {
            return None;
        }
        self.egl.finish();
        Some(Frame {
            texture: target.texture.clone(),
            width,
            height,
        })
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.egl.bind();
        if let Some(target) = self.target.get_mut().take() {
            self.egl.destroy(target);
        }
        // SAFETY: the context is freed once, while the OpenGL context and mpv are alive
        unsafe { mpv_render_context_free(self.context) };
    }
}
