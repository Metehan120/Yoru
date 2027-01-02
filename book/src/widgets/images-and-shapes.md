# Images and shapes

## Images

An `Image` takes RGBA pixels, four bytes for each. Decoding files is up to you, for example with the `image` crate.

```rust,ignore
// four bytes a pixel, here a white square
let pixels = Arc::new(vec![255u8; 64 * 64 * 4]);

Image::new(pixels, 64, 64)
    .size(Size::Px(128.0), Size::Px(128.0))
    .fit(Fit::Cover)
    .radius(64) // a circle
    .build(ui);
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
    .with_pages(2) // 128 MiB, from the start
    .with_keep(Duration::from_secs(30)) // other pages go 30 seconds after they empty
    .with_limit(1 << 30); // 1 GiB of images at most

let config = WgpuConfig::default().with_image_memory(memory);
let app = App::new().with_wgpu_config(config);
```

With the `thread-pool` feature, making pages and writing pixels run on a thread of their own, so a 64 MiB page or a big image never stalls a frame. The image takes its space at once and shows in the frame after its pixels are in, which asks for that frame by itself. Pages and uploads run on that one thread in the order they were asked for, so a space that is used again is never written out of order.

```toml
yoru = { version = "0.2", features = ["thread-pool"] }
```

An image keeps its space while its element exists, even when scrolled out of view.

You control that space yourself: `ui.unload_texture(id)` frees it, and `ui.load_texture(id, rgba, width, height)` takes it again. An image is not shown if the GPU has no room for it, so unload what you do not need.

```rust,ignore
// drop the pixels while it is not needed
let _ = ui.unload_texture(photo);

// and give them back later
ui.load_texture(photo, vec![255u8; 4], 1, 1)?;
```

For textures made on the GPU, including ones larger than the atlas, see [Drawing with the GPU](../gpu-drawing.md).

## SVG

With the `svg` feature, `Svg` draws a vector picture, such as an icon:

```rust,ignore
Svg::new(include_bytes!("save.svg"))
    .size(20.0, 20.0)
    .tint(Color::WHITE)
    .build(ui);
```

It is turned into pixels as it is built, at the scale factor of the window, and one moved to a screen with another scale keeps those pixels. `tint` paints all of it in one color. Text inside an SVG is not drawn.

## Shapes

```rust,ignore
let color = Color::hex(0xFFB454);

Rect::new(Size::Px(80.0), Size::Px(40.0), color).radius(8).build(ui);
Circle::new(40.0, color).build(ui);
Ellipse::new(Size::Px(80.0), Size::Px(40.0), color).build(ui);
Triangle::new(Size::Px(40.0), Size::Px(40.0), Direction::Up, color).build(ui);
Polygon::new(40.0, 6, color).build(ui); // 6 sides
Star::new(40.0, 5, color).inner(0.5).build(ui); // 5 points

// an arc of three quarters, then of one
let ring = Ring::new(40.0, 6.0, color).sweep(0.0, 270.0).build(ui);
Ring::set_sweep(ui, ring, 0.0, 90.0);
```

Shapes are drawn mathematically, not from images, so they stay sharp at any size. All of them, and panels too, take borders, gradients and shadows:

```rust,ignore
let amber = Color::hex(0xFFB454);
let red = Color::hex(0xE5484D);
let yellow = Color::hex(0xFFD43B);
let shade = Color::rgba(0, 0, 0, 120);

Rect::new(Size::Px(200.0), Size::Px(80.0), amber)
    .radius(12)
    .gradient(yellow, 90.0) // from amber to yellow
    .gradient_stop(0.5, red) // through red in the middle
    .shadow(Vec2::new(0.0, 8.0), 24.0, shade)
    .build(ui);
```

## Backdrops

A `Backdrop` shows what is behind an element through it, like glass. Panels, images, canvases, shapes and scroll areas take one:

```rust,ignore
// see-through, so the glass shows
let tint = Color::rgba(20, 20, 30, 90);

Panel::new(Size::Px(320.0), Size::Px(64.0), tint)
    .radius(32)
    .layer(5) // above what it should show
    .backdrop(Backdrop::blur(16.0).bend(1.0))
    .build(ui, |ui| {
        Text::new("on the glass").build(ui);
    });
```

- `blur` smears it by that many pixels.
- `bend` pulls in what is behind the edge, like thick glass, from 0 to 1.
- `zoom` magnifies it around the middle. Start from `Backdrop::CLEAR` for no blur.

The element's own color goes over it, so make that see-through.

It sees everything in **lower layers**. Give it a `.layer(..)` above what it should show, since a sibling in the same layer is not seen.

Widgets with a surface take one too: `Button`, `TextInput`, `PasswordInput`, `NumberInput`, `Toggle`, `Slider`, `ProgressBar`, `Dropdown`, `ComboBox`, `DatePicker`, `Menu`, `Tabs`, `Tooltip`, `Toast`, `HoverArea`, `Collapsible`, `Modal`, `Popover`, `VirtualList` and `Table`. The colors come from the style:

```rust,ignore
let style = MenuStyle {
    background: Color::rgba(20, 20, 30, 120),
    ..MenuStyle::default()
};

Menu::new(160.0)
    .item("Cut")
    .item("Copy")
    .style(style)
    .backdrop(Backdrop::blur(20.0))
    .build();
```

What opens over the window, such as a menu or a modal, is above the rest already. Others are one layer above the frame they are in, so to put a glass button over an image next to it, put the button in a `Panel` with a `.layer(..)`.

Each layer that has a backdrop costs a copy of the window, plus smaller copies if it blurs. Many in one layer share that copy, and a window without any pays nothing.
