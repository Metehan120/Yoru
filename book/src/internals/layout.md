# Layout

`renderer/draw.rs`, `renderer/layout.rs`.

One recursive walk from the roots places every node and, in the same visit, writes its draw items. There is no separate measure pass over the whole tree and no separate paint pass.

## Sizes

`Px` is itself. `Fill` and `Percent` resolve against the parent. `Auto` is measured from the children, or a text from its shaped lines, and cached as described in [Change tracking](changes.md). Children are only measured when something is `Auto`.

## Flow

A node places its children one of three ways:

- **Free**: each at its own offset.
- **Stack**: a row or column with gap, padding, alignment and justification. `Fill` children share what the others leave.
- **Grid**: cells that wrap to the width, from a fixed column count or a minimum cell width.

## Context

Each node passes a `Context { clip, layer, transform }` down. A node that clips or scrolls narrows the clip for its children. A rotated node pushes a transform, which carries its children, their clipping and their hit testing.

## Culling

Before visiting a child, Yoru checks whether any part of it can be seen inside the clip, counting its shadow and rotation. A child that cannot be seen is skipped with its whole subtree, so a long scrolled list pays little for the part out of view.

## Settling

Some results depend on the layout they feed: an `Auto` grid picks its columns from the width it had last time, a text with a `Fill` width and an `Auto` height wraps at the width it had last time, and a scroll position can become invalid when the content shrinks. When that happens the pass runs again, up to three times. If it still has not settled, the tree stays dirty and the next frame continues.
