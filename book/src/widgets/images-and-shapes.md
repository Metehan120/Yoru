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

Images are copied into one texture on the GPU, 4096 × 4096 to start with, uploaded when they are first on screen. The longest side an image can have there is two pixels short of the atlas side: 4094 at first, up to 8190 once it has grown.

The atlas is a setting of `WgpuConfig`, and costs side × side × 4 bytes (64 MiB at 4096). By default it starts at 4096 and grows to 8192 (256 MiB) when full. `ImageAtlas::Fixed(side)` keeps one size, and `ImageAtlas::Growing { start, max }` begins small and doubles when an image does not fit, up to `max`. Sides are limited by what the GPU takes. It never shrinks while images are in it, but `ui.shrink_memory()` gives the texture back when none is.

```rust,ignore
let config = WgpuConfig::default()
    .with_image_atlas(ImageAtlas::Growing { start: 1024, max: 8192 });
``` An image keeps its space while its element exists, even when scrolled out of view.

You control that space yourself: `ui.unload_texture(id)` frees it, and `ui.load_texture(id, rgba, width, height)` takes it again. When the atlas is full, a new image is simply not shown, so unload what you do not need.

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
