# Drawing with the GPU

Yoru draws with wgpu, and re-exports it as `yoru::wgpu`, so the version always matches. There are three ways to put your own GPU work on screen.

## Canvas

`Canvas` is a box the app draws into with its own wgpu. Your closure gets a texture the size of the box in physical pixels, and records commands on an encoder:

```rust,ignore
let purple = wgpu::Color { r: 0.1, g: 0.0, b: 0.3, a: 1.0 };

let canvas = Canvas::new(Size::Px(320.0), Size::Px(200.0), move |target| {
    // a pass that fills the canvas with one color
    let color = wgpu::RenderPassColorAttachment {
        view: target.view,
        depth_slice: None,
        resolve_target: None,
        ops: wgpu::Operations {
            load: wgpu::LoadOp::Clear(purple),
            store: wgpu::StoreOp::Store,
        },
    };
    let pass = target.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(color)],
        ..Default::default()
    });
    // set your pipeline and draw here
    drop(pass);
})
.radius(12)
.build(ui);

// draw it again when what it shows has changed
Canvas::redraw(ui, canvas);
```

It is drawn on every layout, which is every frame the window draws because something changed. To draw again with nothing else changing, call `Canvas::redraw`, or use `ui.animate` for motion. `ui.gpu()` returns the device and queue if you need to make your own resources.

The result goes into the [image atlas](widgets/images-and-shapes.md), so a canvas is at most 8190 pixels on a side, and shares that space with images.

## A texture you made

`Image::set_gpu_texture(ui, image, texture, width, height)` shows a `wgpu::Texture` from the same device. It is copied into the atlas on the GPU, so the pixels never visit the CPU. The texture needs `COPY_SRC` and the format `Rgba8UnormSrgb` or `Rgba8Unorm`. What is in it at the time of the copy is what is shown.

## A texture drawn in place

`Image::set_gpu_texture_in_place` draws the texture as it is, with no copy and no atlas space, so it can be larger than the atlas and what it holds when drawn is what is shown. Call it again with the same texture each frame to show a texture that is written to every frame, like video. The texture needs `TEXTURE_BINDING` and the format `Rgba8UnormSrgb` or `Rgba8Unorm`.

In-place images are drawn after the other images of their layer.

## Textures from other APIs

Yoru asks wgpu for `VULKAN_EXTERNAL_MEMORY_DMA_BUF` when the adapter has it, so another API's output can be imported without a copy. The [Yoru Media Player](examples.md) is the worked example: mpv decodes with VA-API and renders with OpenGL into a texture that is exported as a dmabuf, imported into Yoru's Vulkan device and shown in place. A frame stays on the GPU from decoder to screen.

The import takes single-plane buffers only, and an app that has its own graphics context has to make it current before using it, since the window's graphics start later and can unbind it.
