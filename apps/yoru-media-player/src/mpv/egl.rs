//! A windowless OpenGL context for mpv to render with, and the textures it renders into. Each
//! texture is exported as a dmabuf and imported into wgpu's Vulkan device, so a frame never visits
//! the CPU.

use std::{
    ffi::{CString, c_char, c_int, c_void},
    mem::transmute_copy,
    os::fd::{FromRawFd, OwnedFd},
    ptr,
};

use libloading::Library;
use yoru::wgpu;

pub type Loader = unsafe extern "C" fn(*const c_char) -> *mut c_void;

type Pointer = *mut c_void;

const EGL_NONE: c_int = 0x3038;
const EGL_SURFACE_TYPE: c_int = 0x3033;
const EGL_PBUFFER_BIT: c_int = 0x0001;
const EGL_RENDERABLE_TYPE: c_int = 0x3040;
const EGL_OPENGL_BIT: c_int = 0x0008;
const EGL_OPENGL_API: u32 = 0x30A2;
const EGL_PLATFORM_SURFACELESS_MESA: u32 = 0x31DD;
const EGL_GL_TEXTURE_2D: u32 = 0x30B1;
const EGL_GL_TEXTURE_LEVEL: c_int = 0x30BC;

const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_NEAREST: i32 = 0x2600;
const GL_RGBA: u32 = 0x1908;
const GL_RGBA8: i32 = 0x8058;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;

/// `DRM_FORMAT_ABGR8888`, which is `R8G8B8A8` in memory.
const FOURCC_ABGR8888: c_int = 0x3432_4241;

/// The OpenGL side of a `Target`.
struct Raw {
    fbo: u32,
    texture: u32,
    image: Pointer,
}

/// A texture mpv renders into, and the same memory as a wgpu texture.
pub struct Target {
    pub texture: wgpu::Texture,
    pub fbo: u32,
    raw: Raw,
}

pub struct Egl {
    // keeps the entry points alive
    _library: Library,
    pub loader: Loader,
    display: Pointer,
    context: Pointer,
    make_current: unsafe extern "C" fn(Pointer, Pointer, Pointer, Pointer) -> u32,
    destroy_context: unsafe extern "C" fn(Pointer, Pointer) -> u32,
    create_image: unsafe extern "C" fn(Pointer, Pointer, u32, Pointer, *const c_int) -> Pointer,
    destroy_image: unsafe extern "C" fn(Pointer, Pointer) -> u32,
    export_query: unsafe extern "C" fn(Pointer, Pointer, *mut c_int, *mut c_int, *mut u64) -> u32,
    export: unsafe extern "C" fn(Pointer, Pointer, *mut c_int, *mut c_int, *mut c_int) -> u32,
    gen_textures: unsafe extern "C" fn(i32, *mut u32),
    delete_textures: unsafe extern "C" fn(i32, *const u32),
    bind_texture: unsafe extern "C" fn(u32, u32),
    tex_image_2d: unsafe extern "C" fn(u32, i32, i32, i32, i32, i32, u32, u32, *const c_void),
    tex_parameteri: unsafe extern "C" fn(u32, u32, i32),
    gen_framebuffers: unsafe extern "C" fn(i32, *mut u32),
    delete_framebuffers: unsafe extern "C" fn(i32, *const u32),
    bind_framebuffer: unsafe extern "C" fn(u32, u32),
    framebuffer_texture_2d: unsafe extern "C" fn(u32, u32, u32, u32, i32),
    check_framebuffer: unsafe extern "C" fn(u32) -> u32,
    finish: unsafe extern "C" fn(),
}

impl Egl {
    /// Opens the GPU's render node through Mesa's windowless platform and makes a context current on
    /// this thread, which every other call needs to be made from.
    pub fn new() -> Result<Self, String> {
        // SAFETY: the symbols are looked up by name and used with their documented signatures
        unsafe {
            let library = Library::new("libEGL.so.1").map_err(|e| format!("no EGL: {e}"))?;
            let loader: Loader = *library
                .get::<Loader>(b"eglGetProcAddress\0")
                .map_err(|e| e.to_string())?;
            let get = |name: &str| -> Result<Pointer, String> {
                let c = CString::new(name).unwrap();
                match loader(c.as_ptr()) {
                    p if p.is_null() => Err(format!("{name} is missing")),
                    p => Ok(p),
                }
            };

            let get_platform_display: unsafe extern "C" fn(u32, Pointer, *const isize) -> Pointer =
                transmute_copy(&get("eglGetPlatformDisplay")?);
            let initialize: unsafe extern "C" fn(Pointer, *mut c_int, *mut c_int) -> u32 =
                transmute_copy(&get("eglInitialize")?);
            let bind_api: unsafe extern "C" fn(u32) -> u32 = transmute_copy(&get("eglBindAPI")?);
            let choose_config: unsafe extern "C" fn(
                Pointer,
                *const c_int,
                *mut Pointer,
                c_int,
                *mut c_int,
            ) -> u32 = transmute_copy(&get("eglChooseConfig")?);
            let create_context: unsafe extern "C" fn(
                Pointer,
                Pointer,
                Pointer,
                *const c_int,
            ) -> Pointer = transmute_copy(&get("eglCreateContext")?);

            let display =
                get_platform_display(EGL_PLATFORM_SURFACELESS_MESA, ptr::null_mut(), ptr::null());
            if display.is_null() {
                return Err("no windowless EGL display".into());
            }
            let (mut major, mut minor) = (0, 0);
            if initialize(display, &mut major, &mut minor) == 0 {
                return Err("EGL did not initialize".into());
            }
            if bind_api(EGL_OPENGL_API) == 0 {
                return Err("no desktop OpenGL".into());
            }
            let attributes = [
                EGL_SURFACE_TYPE,
                EGL_PBUFFER_BIT,
                EGL_RENDERABLE_TYPE,
                EGL_OPENGL_BIT,
                EGL_NONE,
            ];
            let (mut config, mut count) = (ptr::null_mut(), 0);
            if choose_config(display, attributes.as_ptr(), &mut config, 1, &mut count) == 0
                || count == 0
            {
                return Err("no OpenGL config".into());
            }
            let context = create_context(display, config, ptr::null_mut(), [EGL_NONE].as_ptr());
            if context.is_null() {
                return Err("no OpenGL context".into());
            }

            let egl = Self {
                loader,
                display,
                context,
                make_current: transmute_copy(&get("eglMakeCurrent")?),
                destroy_context: transmute_copy(&get("eglDestroyContext")?),
                create_image: transmute_copy(&get("eglCreateImageKHR")?),
                destroy_image: transmute_copy(&get("eglDestroyImageKHR")?),
                export_query: transmute_copy(&get("eglExportDMABUFImageQueryMESA")?),
                export: transmute_copy(&get("eglExportDMABUFImageMESA")?),
                gen_textures: transmute_copy(&get("glGenTextures")?),
                delete_textures: transmute_copy(&get("glDeleteTextures")?),
                bind_texture: transmute_copy(&get("glBindTexture")?),
                tex_image_2d: transmute_copy(&get("glTexImage2D")?),
                tex_parameteri: transmute_copy(&get("glTexParameteri")?),
                gen_framebuffers: transmute_copy(&get("glGenFramebuffers")?),
                delete_framebuffers: transmute_copy(&get("glDeleteFramebuffers")?),
                bind_framebuffer: transmute_copy(&get("glBindFramebuffer")?),
                framebuffer_texture_2d: transmute_copy(&get("glFramebufferTexture2D")?),
                check_framebuffer: transmute_copy(&get("glCheckFramebufferStatus")?),
                finish: transmute_copy(&get("glFinish")?),
                _library: library,
            };
            if (egl.make_current)(display, ptr::null_mut(), ptr::null_mut(), context) == 0 {
                return Err("the OpenGL context could not be made current".into());
            }
            Ok(egl)
        }
    }

    /// Makes the context current on this thread again. Other graphics code started since, such as
    /// the window's, can have unbound it.
    pub fn bind(&self) {
        // SAFETY: the display and context are the ones made in `new`
        unsafe {
            (self.make_current)(self.display, ptr::null_mut(), ptr::null_mut(), self.context);
        }
    }

    /// Waits for what was drawn, so Vulkan reads the finished frame.
    pub fn finish(&self) {
        unsafe { (self.finish)() };
    }

    /// A texture of `width` by `height` for mpv to render into, and the wgpu texture that shares its
    /// memory. `device` needs the `VULKAN_EXTERNAL_MEMORY_DMA_BUF` feature.
    pub fn target(&self, device: &wgpu::Device, width: u32, height: u32) -> Result<Target, String> {
        // SAFETY: the context is current, and each call is made as its documentation says
        unsafe {
            let mut gl_texture = 0;
            (self.gen_textures)(1, &mut gl_texture);
            (self.bind_texture)(GL_TEXTURE_2D, gl_texture);
            (self.tex_parameteri)(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST);
            (self.tex_image_2d)(
                GL_TEXTURE_2D,
                0,
                GL_RGBA8,
                width as i32,
                height as i32,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                ptr::null(),
            );
            let mut fbo = 0;
            (self.gen_framebuffers)(1, &mut fbo);
            (self.bind_framebuffer)(GL_FRAMEBUFFER, fbo);
            (self.framebuffer_texture_2d)(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                gl_texture,
                0,
            );
            let mut raw = Raw {
                fbo,
                texture: gl_texture,
                image: ptr::null_mut(),
            };
            if (self.check_framebuffer)(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE {
                self.free(&raw);
                return Err("the video texture is not renderable".into());
            }

            let attributes = [EGL_GL_TEXTURE_LEVEL, 0, EGL_NONE];
            let image = (self.create_image)(
                self.display,
                self.context,
                EGL_GL_TEXTURE_2D,
                gl_texture as usize as Pointer,
                attributes.as_ptr(),
            );
            if image.is_null() {
                self.free(&raw);
                return Err("the texture cannot be exported".into());
            }
            raw.image = image;

            let (mut fourcc, mut planes, mut modifiers) = (0, 0, [0u64; 4]);
            if (self.export_query)(
                self.display,
                image,
                &mut fourcc,
                &mut planes,
                modifiers.as_mut_ptr(),
            ) == 0
            {
                self.free(&raw);
                return Err("the texture's layout is unknown".into());
            }
            if fourcc != FOURCC_ABGR8888 || planes != 1 {
                self.free(&raw);
                return Err(format!(
                    "the texture is exported as format {fourcc:#x} in {planes} planes, which is not supported"
                ));
            }
            let (mut fds, mut strides, mut offsets) = ([-1; 4], [0; 4], [0; 4]);
            if (self.export)(
                self.display,
                image,
                fds.as_mut_ptr(),
                strides.as_mut_ptr(),
                offsets.as_mut_ptr(),
            ) == 0
            {
                self.free(&raw);
                return Err("the texture could not be exported".into());
            }

            let fd = OwnedFd::from_raw_fd(fds[0]);
            match import(
                device,
                fd,
                width,
                height,
                modifiers[0],
                strides[0] as u64,
                offsets[0] as u64,
            ) {
                Ok(texture) => Ok(Target { texture, fbo, raw }),
                Err(e) => {
                    self.free(&raw);
                    Err(e)
                }
            }
        }
    }

    /// Frees a target. The wgpu texture is dropped with it.
    pub fn destroy(&self, target: Target) {
        self.free(&target.raw);
    }

    fn free(&self, raw: &Raw) {
        // SAFETY: the context is current, and the ids are the ones made in `target`
        unsafe {
            if !raw.image.is_null() {
                (self.destroy_image)(self.display, raw.image);
            }
            (self.delete_framebuffers)(1, &raw.fbo);
            (self.delete_textures)(1, &raw.texture);
        }
    }
}

impl Drop for Egl {
    fn drop(&mut self) {
        // SAFETY: the context is made by `new` and nothing uses it after this
        unsafe {
            (self.make_current)(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            (self.destroy_context)(self.display, self.context);
        }
    }
}

fn description(width: u32, height: u32) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("video"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    }
}

/// Imports a dmabuf as a wgpu texture. Vulkan takes the file descriptor.
fn import(
    device: &wgpu::Device,
    fd: OwnedFd,
    width: u32,
    height: u32,
    modifier: u64,
    stride: u64,
    offset: u64,
) -> Result<wgpu::Texture, String> {
    // SAFETY: the descriptor matches the exported buffer, which is single-plane RGBA
    unsafe {
        let hal = device
            .as_hal::<wgpu::hal::api::Vulkan>()
            .ok_or("the GPU is not driven through Vulkan")?;
        let descriptor = wgpu::hal::TextureDescriptor {
            label: Some("video"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUses::COPY_SRC,
            memory_flags: wgpu::hal::MemoryFlags::empty(),
            view_formats: Vec::new(),
        };
        let texture = hal
            .texture_from_dmabuf_fd(fd, &descriptor, modifier, stride, offset)
            .map_err(|e| format!("Vulkan refused the video texture: {e:?}"))?;
        Ok(device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(
            texture,
            &description(width, height),
            wgpu::TextureUses::COPY_SRC,
        ))
    }
}
