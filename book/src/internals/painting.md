# Painting

`renderer/scene.rs`, `renderer/paint.rs`. A layout fills a `Scene`, which is all the GPU and the input code need:

```rust,noplayground
struct Scene {
    layers: Vec<Layer>,         // Layer { rects, images, texts }
    transforms: Vec<Transform>, // rotations and rounded clips, referenced by index
    stops: Vec<GradientStop>,   // for gradients with more than two colors
    targets: Vec<Target>,       // hit targets, in paint order
    cells: Vec<Vec<u32>>,       // a grid over the window, for finding targets near a point
    fresh: bool,                // the GPU has not seen this layout yet
}
```

## Layers

A layer is one stacking level. Within it, rects draw first, then images, then text, and the next layer goes over all three.

In `Scene`, each level takes two entries: its content, then the scrollbar thumbs drawn over it. A thumb goes over the **highest layer anything inside the scrolling node reaches**, so the node's own content cannot cover it, while higher layers, such as a popup's, do.

## What an element produces

- A **frame** pushes a rect, a shadow rect before it if it has a shadow, a backdrop rect between the two if it has a backdrop, and an image if it has a texture.
- A **text** pushes a text item, and rects for its selection.
- Stacks and grids draw nothing.

A texture is uploaded to the atlas the first time its frame is painted on screen.

## Hit targets

While painting, every node on screen that takes input or scrolls is recorded with its layer, clip, transform and box. Input reads this list and never walks the tree.

Each target is also filed in a grid of 64-pixel squares over the window, in every square its box touches. A pointer event reads one square, so the cost depends on how many targets are near the cursor, not on how many there are. With no window size, or a window of more than 65,536 squares, the grid is skipped and every target is checked.

## Reuse

A scene is cleared, not rebuilt, so its lists keep their capacity and a steady layout allocates very little. `fresh` is set by a layout and cleared once the GPU has the new data. It is the only thing that decides whether a frame uploads.
