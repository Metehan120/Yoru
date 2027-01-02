# The GPU renderer

`gpu/`. One render pass per frame (more with [backdrops](#backdrops)), with three pipelines: rects, images and text. For each layer in order, each pipeline draws its instances, and state that is already bound is not bound again.

What all of them read, the screen size, the transforms and the gradient stops, is one bind group (`gpu/pipeline.rs`), bound once a pass. Their shaders start with `wgsl/common.wgsl`, which has those bindings, the rounded clips and the color conversion.

All positions come in as logical pixels and become physical ones here.

## Instance buffers

`gpu/instances.rs`. Each pipeline has one buffer holding every layer's instances back to back, plus where each layer ends. Each populated instance buffer is updated with one queue write. Images and glyphs are already packed; separate rect layers are copied directly into WGPU staging memory. Buffers grow to the next power of two only when needed. Drawing a layer is a range of that buffer.

## Rects

`gpu/frame_pipeline.rs`, `wgsl/frame.wgsl`. Every box and shape is one instanced quad. Corner radii (each its own), borders, shadows, gradients and shapes (ellipse, triangle, polygon, star, ring, pie slice) are signed distance fields in the fragment shader, so edges are antialiased at any scale and a shape is one instance, not a mesh.

A shadow is a second instance of the same shape with a soft edge. Gradients with more than two colors read their stops from a storage buffer.

## Backdrops

`gpu/backdrop.rs`, `wgsl/backdrop.wgsl`. A `Backdrop` is one more rect instance, between the frame's shadow and its color. A layer that has one is drawn by a second rect pipeline that knows glass too, so all its rects are still one draw.

Glass reads a texture of what is below its layer. To make it, the render pass ends, and what is drawn so far is shrunk by halves as far as the widest blur needs, only in the box around the layer's glass that it can sample. Levels that no blur reads are skipped two at a time. Glass that is sharp or blurred less than 4 pixels reads the full size while it is drawn into, so for that the box is copied first. The layer then goes on in a new pass.

**The texture is kept.** Each layer with glass has its own, and a copy of the layers it was made from. While those are the same, and the glass stays inside the box, nothing is copied or shrunk and the pass does not end. So a button that lights up over a still background costs no more passes than without glass. It is made again every frame when something below moves, when an image below is drawn in place or still being uploaded, or when there are more than 1024 items below. Each texture takes about 11 MB at 1920 × 1080.

Reading what is drawn is not allowed for every window's texture. Where it is, the frame is drawn straight into the window. Elsewhere a frame that has to look is drawn into a texture of ours, which is drawn to the window at the end.

The pipelines are made for the first backdrop, and the textures are freed in the first frame without one that can be seen.

## Rotation and clipping

`gpu/transform.rs`. Nodes keep their unrotated positions. Rotations are composed on the CPU into a list, and each instance carries only an index into it. The vertex shader turns the finished quad.

Clipping shrinks the quad itself where it can, so clipped pixels are never shaded. The upright clip around a rotated node is checked per pixel.

A **rounded clip** (`round_clip`) is an entry in the same list: its middle, size, corner radii and angle, and the index of the next rounded clip around it. What is inside points to that entry, and the fragment shaders of all three pipelines work out how far a pixel is from the rounded edge, so the edge is antialiased and there is no mask, texture or extra pass. The entry also has a box that no corner reaches into. A pixel in it skips the test, which is nearly all of them, and so does everything that is in no rounded clip.

## Images

`gpu/image_pipeline.rs`, `wgsl/image.wgsl`. Images share atlas pages, 4096 × 4096 textures packed with `etagere`. A page is made when no page has room for an image, and freed after its last image has been gone for `ImageMemory::keep` (5 seconds) (`Ui::shrink_memory` frees empty ones at once). An image too big for a page, up to 8190 pixels, gets a page of its own size. Nothing is copied or repacked when pages are added, so images never move. With the `thread-pool` feature a page's texture is made, and pixels are written, by `gpu/image_worker.rs`: one thread takes jobs in order, so a page exists before the pixels for it and a reused space is written in the order it was asked for. The UI thread reserves the space at once (the allocator stays on it), a page that is not made yet is skipped when drawing, and the worker wakes the app when pixels are in. The GPU-copy path waits for the worker first. A layer draws one batch per page it uses, after which come the in-place images. Each image has a pixel of space around it. The shader keeps samples half a texel inside the shown part, so filtering never reaches a neighbor, and an image at its own size lands exactly on its texels.

Space is freed when the node holding an image is removed or its pixels are replaced or unloaded: dropping the handle queues the id, and the next load reclaims it. When to unload one that is still in the tree is up to your app.

A texture's pixels come from one of four places:

| Source | How it gets on screen |
|---|---|
| RGBA bytes | Uploaded once with `write_texture` |
| A `wgpu::Texture` | Copied into the atlas on the GPU |
| A texture in place | Bound as it is, with its own draw call |
| A `Canvas` | Your commands, then a copy into the atlas |

A canvas is drawn once per layout, even when the layout takes several passes.

## Presenting

The surface prefers an sRGB format, and the shaders blend in linear color. The requested present mode is used if the surface has it, and otherwise the closest automatic one.
