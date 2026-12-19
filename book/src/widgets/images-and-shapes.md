# Images and shapes

## Images

An `Image` takes RGBA pixels, four bytes for each. Decoding files is up to you, for example with the `image` crate.

```rust,ignore
let pixels = Arc::new(vec![255u8; 64 * 64 * 4]);

let avatar = Image::new(pixels.clone(), 64, 64)
    .size(Size::Px(128.0), Size::Px(128.0))
    .fit(Fit::Cover)
    .radius(64)
    .build(ui);

Image::set_pixels(ui, avatar, pixels, 64, 64);
```

| Option | Does |
|---|---|
| `.fit(..)` | `Stretch` to the box, `Cover` it keeping proportions, or `Contain` the whole image |
| `.source(x, y, w, h)` | Shows a part, for sprite sheets |
| `.tint(color)` | Multiplied with the image, so its alpha is the opacity |
| `.pixelated(true)` | Keeps hard pixel edges when scaled |

## The image atlas

Images are copied into textures on the GPU called pages, uploaded when they are first on screen. A page is 4096 × 4096 (64 MiB). When no page has room for an image, a new one is made, and a page that has been empty for a few seconds is freed, so the memory follows the images with nothing to set up. An image longer than a page, up to 8190 pixels on a side, gets a page of its own size. `ui.shrink_memory()` frees the empty pages at once.

Every part of this can be set with `ImageMemory`: the side of a page, the largest image, how long an empty page is kept before it is freed, pages made at launch that are never freed, and a limit on the bytes of all pages together. An image that would need a page past the limit is not loaded, like on a GPU that is full.

```rust,ignore
let memory = ImageMemory::DEFAULT
    .with_pages(2)                         // 128 MiB, from the start
    .with_keep(Duration::from_secs(30))    // other pages go 30 seconds after they empty
    .with_limit(1 << 30);                  // 1 GiB of images at most
let config = WgpuConfig::default().with_image_memory(memory);
```

With the `thread-pool` feature, making pages and writing pixels run on a thread of their own, so a 64 MiB page or a big image never stalls a frame. The image takes its space at once and shows in the frame after its pixels are in, which asks for that frame by itself. Pages and uploads run on that one thread in the order they were asked for, so a space that is used again is never written out of order.

```toml
yoru = { git = "https://github.com/metehan120/yoru", features = ["thread-pool"] }
```

An image keeps its space while its element exists, even when scrolled out of view.

You control that space yourself: `ui.unload_texture(id)` frees it, and `ui.load_texture(id, rgba, width, height)` takes it again. An image is not shown if the GPU has no room for it, so unload what you do not need.

```rust,ignore
let photo = Image::new(Arc::new(vec![0u8; 4]), 1, 1).build(ui);
ui.unload_texture(photo);
ui.load_texture(photo, vec![255u8; 4], 1, 1);
```

For textures made on the GPU, including ones larger than the atlas, see [Drawing with the GPU](../gpu-drawing.md).

## Shapes

```rust,ignore
let color = Color::hex(0xFFB454);
Rect::new(Size::Px(80.0), Size::Px(40.0), color).radius(8).build(ui);
Circle::new(40.0, color).build(ui);
Ellipse::new(Size::Px(80.0), Size::Px(40.0), color).build(ui);
Triangle::new(Size::Px(40.0), Size::Px(40.0), Direction::Up, color).build(ui);
Polygon::new(40.0, 6, color).build(ui);
Star::new(40.0, 5, color).inner(0.5).build(ui);
let ring = Ring::new(40.0, 6.0, color).sweep(0.0, 270.0).build(ui);
Ring::set_sweep(ui, ring, 0.0, 90.0);
```

Shapes are drawn mathematically, not from images, so they stay sharp at any size. All of them, and panels too, take borders, gradients and shadows:

```rust,ignore
Rect::new(Size::Px(200.0), Size::Px(80.0), Color::hex(0xFFB454))
    .radius(12)
    .gradient(Color::hex(0xFFD43B), 90.0)
    .gradient_stop(0.5, Color::hex(0xE5484D))
    .shadow(Vec2::new(0.0, 8.0), 24.0, Color::rgba(0, 0, 0, 120))
    .build(ui);
```
