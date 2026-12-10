# Text

`gpu/text_pipeline/`. cosmic-text shapes, wraps and rasterizes. Drawing is Yoru's own.

## Shaping

Shaping is the expensive step, so a shaped text is kept while it is on screen and forgotten when it is not. The key is the string, font, size, style, box and alignment. The string is compared by address, which is cheap, and safe because the cache keeps it alive. Color is not part of the key, so recoloring does not shape again.

A selected text uses the same shaped buffer for its highlight rects.

## The glyph atlas

Glyphs are rasterized once, into one of two atlases: coverage masks, and colored glyphs such as emoji. When there is no room, the least recently used glyph is evicted, but never one used in the current frame. If everything is in use, the atlas doubles, up to what the GPU allows.

## Drawing

Each glyph is one quad. Upright text sits on whole physical pixels and reads the atlas texel for texel, and is clipped on the CPU. Rotated text is built upright and turned by the vertex shader, with its own filtering.

## Carets and selection

A `TextLayout` records, for each line, where every grapheme and caret position is, including right-to-left runs and ligatures that hold several graphemes. Text selection and the text inputs are built on it.
