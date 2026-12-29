# Text

`gpu/text_pipeline/`. cosmic-text shapes, wraps and rasterizes. Drawing is Yoru's own.

## Shaping

Shaping is the expensive step, so a shaped text is kept while it is on screen and forgotten when it is not. The key is the string, spans, box, alignment and everything in the text's style but its color. The string is compared by address, which is cheap, and safe because the cache keeps it alive. Color is not part of the key, so recoloring does not shape again.

A text whose string changed takes over the buffer of one that left the screen with the same font, size, style, box and alignment, usually its own old version. Lines that are the same at the start and at the end keep their shaping, so typing into a long text shapes one line, not all of them. Texts with spans are shaped from scratch.

The regular and bold faces of the default font are loaded when a window's pipeline is made, since loading a face takes a few milliseconds and would otherwise land on the first frame that uses it.

`max_lines` and `ellipsis` are Yoru's own, in `cut`. The text is laid out as usual, and if it goes on after the last line shown, the end of that line is replaced with "…" in the style of the letter before it. Paragraphs after it are dropped from the buffer. Each span's index is kept on its glyphs, which is how drawing finds a span's background.

A selected text uses the same shaped buffer for its highlight rects, and so does finding the link under the cursor.

## The glyph atlas

Glyphs are rasterized once, into one of two atlases: coverage masks, and colored glyphs such as emoji. When there is no room, the least recently used glyph is evicted, but never one used in the current frame. If everything is in use, the atlas doubles, up to what the GPU allows.

## Drawing

Each glyph is one quad. Upright text sits on whole physical pixels and reads the atlas texel for texel, and is clipped on the CPU. Rotated text is built upright and turned by the vertex shader, with its own filtering.

Span backgrounds, underlines and strikethroughs are quads of one color in the same instance buffer, flagged so the shader skips the atlas. A text's backgrounds go before its glyphs and its lines after them. Underlines and strikethroughs take their place and thickness from the font.

### Taking quads over

The quads of every text are kept from the last build. A text that is equal to the one at the same place in the list (same text, style, box, clip and transform, at the same window size and scale) copies its quads instead of building them, which skips the glyph loop and the atlas lookups. The run of equal texts at the start of the list is copied in one go, and only once something after it differs. If every text is taken over, nothing is copied, and the instance buffer is not uploaded either. Loading a font or changing the default font drops what was kept. A glyph evicted while a taken-over quad points at it makes the frame be built again without taking anything over.

## Carets and selection

A `TextLayout` records, for each line, where every grapheme and caret position is, including right-to-left runs and ligatures that hold several graphemes. Text selection and the text inputs are built on it.
