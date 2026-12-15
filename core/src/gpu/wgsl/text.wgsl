// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;
@group(0) @binding(1) var masks: texture_2d<f32>;
@group(0) @binding(2) var colors: texture_2d<f32>;

struct Transform {
    rot: vec2f,
    shift: vec2f,
    clip: vec4f,
}

@group(1) @binding(0) var<storage, read> transforms: array<Transform>;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) color: vec4f,
    @location(2) @interpolate(flat) flags: u32,
    // the glyph's texels, and the upright clip in physical pixels, only used when rotated
    @location(3) @interpolate(flat) texels: vec4f,
    @location(4) @interpolate(flat) outer: vec4f,
}

fn srgb_to_linear(c: vec3f) -> vec3f {
    return select(
        pow((c + 0.055) / 1.055, vec3f(2.4)),
        c / 12.92,
        c <= vec3f(0.04045),
    );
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
    let index = flags >> 2u;
    // a rotated edge crosses pixels, so its quad gets a pixel of room to fade out in
    let room = select(0.0, 1.0, index != 0u);
    // a strip: top left, top right, bottom left, bottom right
    let corner = vec2f(vec2u(i & 1u, i >> 1u));
    let offset = corner * (vec2f(size) + 2.0 * room) - room;
    var world = vec2f(pos) + offset;

    let t = transforms[index];
    if index != 0u {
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
        flags,
        vec4f(vec2f(uv), vec2f(uv + size)),
        t.clip * screen.z,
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
    let colored = (in.flags & 1u) != 0u;
    let rotated = in.flags >> 2u != 0u;
    if (in.flags & 2u) != 0u {
        // a rotated quad has a pixel of room around it, which a rectangle does not fill
        let own = all(in.uv >= in.texels.xy) && all(in.uv < in.texels.zw);
        let clipped = all(in.clip.xy >= in.outer.xy) && all(in.clip.xy < in.outer.zw);
        return vec4f(in.color.rgb, in.color.a * f32(!rotated || (own && clipped)));
    }
    // upright glyphs sit on whole pixels, so `uv` lands on texel centers
    if !rotated {
        if colored {
            // its own colors, as see-through as the text
            let c = textureLoad(colors, vec2i(in.uv), 0);
            return vec4f(c.rgb, c.a * in.color.a);
        }
        return vec4f(in.color.rgb, in.color.a * textureLoad(masks, vec2i(in.uv), 0).r);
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
    let inside = f32(all(in.clip.xy >= in.outer.xy) && all(in.clip.xy < in.outer.zw));
    if colored {
        return vec4f(sample.rgb / max(sample.a, 1e-5), sample.a * in.color.a * inside);
    }
    return vec4f(in.color.rgb, in.color.a * sample.a * inside);
}
