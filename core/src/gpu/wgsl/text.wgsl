@group(1) @binding(0) var masks: texture_2d<f32>;
@group(1) @binding(1) var colors: texture_2d<f32>;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    // those of the instance, 4 if rotated and 8 in a rounded clip, and the transform
    @location(2) @interpolate(flat) flags: vec2u,
    // the glyph's texels, and what `inside_clips` takes
    @location(3) @interpolate(flat) texels: vec4f,
    @location(4) @interpolate(flat) whole: vec4f,
}

@vertex
fn vs(
    @builtin(vertex_index) i: u32,
    @location(0) pos: vec2i,
    @location(1) size: vec2u,
    @location(2) uv: vec2u,
    @location(3) color: vec4f,
    // the transform index above two bits: the glyph is colored, or the quad is one solid color
    @location(4) flags: u32,
) -> Out {
    let t = transforms[flags >> 2u];
    let rotated = t.rot.y != 0.0 || t.rot.x < 0.0;
    // a rotated edge crosses pixels, so its quad gets a pixel of room to fade out in
    let room = select(0.0, 1.0, rotated);
    let offset = corner(i) * (vec2f(size) + 2.0 * room) - room;
    var world = vec2f(pos) + offset;

    if rotated {
        let p = world / screen.z;
        world = (vec2f(
            t.rot.x * p.x - t.rot.y * p.y,
            t.rot.y * p.x + t.rot.x * p.y,
        ) + t.shift) * screen.z;
    }

    let ndc = world / (screen.xy * screen.z) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return Out(
        vec4f(ndc, 0.0, 1.0),
        vec2f(uv) + offset,
        vec4f(srgb_to_linear(color.rgb), color.a),
        vec2u((flags & 3u) | (u32(rotated) << 2u) | (u32(any(t.whole != t.clip)) << 3u), flags >> 2u),
        vec4f(vec2f(uv), vec2f(uv + size)),
        t.whole,
    );
}

// a texel of the glyph, with nothing around it, as its neighbors in the atlas are other glyphs
fn texel(at: vec2f, texels: vec4f, colored: bool) -> vec4f {
    if any(at < texels.xy) || any(at >= texels.zw) {
        return vec4f(0.0);
    }
    if colored {
        // weighted by alpha, so transparent texels do not darken the edges
        let c = textureLoad(colors, vec2i(at), 0);
        return vec4f(c.rgb * c.a, c.a);
    }
    return vec4f(textureLoad(masks, vec2i(at), 0).r);
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let colored = (in.flags.x & 1u) != 0u;
    let rotated = (in.flags.x & 4u) != 0u;
    // upright quads are already cut to their upright clip
    var inside = 1.0;
    if in.flags.x > 3u {
        inside = inside_clips(in.flags.y, in.whole, in.clip.xy / screen.z);
    }
    if (in.flags.x & 2u) != 0u {
        // a rotated quad has a pixel of room around it, which a rectangle does not fill
        let own = all(in.uv >= in.texels.xy) && all(in.uv < in.texels.zw);
        return vec4f(in.color.rgb, in.color.a * f32(!rotated || own) * inside);
    }
    // upright glyphs sit on whole pixels, so `uv` lands on texel centers
    if !rotated {
        if colored {
            // its own colors, as see-through as the text
            let c = textureLoad(colors, vec2i(in.uv), 0);
            return vec4f(c.rgb, c.a * in.color.a * inside);
        }
        return vec4f(in.color.rgb, in.color.a * textureLoad(masks, vec2i(in.uv), 0).r * inside);
    }

    let p = in.uv - 0.5;
    let at = floor(p);
    let f = p - at;
    let sample = mix(
        mix(
            texel(at, in.texels, colored),
            texel(at + vec2f(1.0, 0.0), in.texels, colored),
            f.x,
        ),
        mix(
            texel(at + vec2f(0.0, 1.0), in.texels, colored),
            texel(at + vec2f(1.0, 1.0), in.texels, colored),
            f.x,
        ),
        f.y,
    );
    if colored {
        return vec4f(sample.rgb / max(sample.a, 1e-5), sample.a * in.color.a * inside);
    }
    return vec4f(in.color.rgb, in.color.a * sample.a * inside);
}
