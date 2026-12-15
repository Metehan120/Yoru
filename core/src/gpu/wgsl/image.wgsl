// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct Transform {
    rot: vec2f,
    shift: vec2f,
    clip: vec4f,
}

@group(1) @binding(0) var<storage, read> transforms: array<Transform>;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) radius: vec4f,
    // where the source is in the texture, as a position and size
    @location(3) @interpolate(flat) source: vec4f,
    @location(4) @interpolate(flat) outer: vec4f,
    @location(5) @interpolate(flat) tint: vec4f,
    @location(6) @interpolate(flat) pixelated: u32,
}

@vertex
fn vs(
    @builtin(vertex_index) i: u32,
    @location(0) pos: vec2f,
    @location(1) size: vec2f,
    @location(2) radius: vec4f,
    @location(3) uv_pos: vec2f,
    @location(4) uv_size: vec2f,
    @location(5) bounds: vec4f,
    @location(6) tint: vec4f,
    @location(7) transform: u32,
    @location(8) pixelated: u32,
) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
        vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));

    // shrink the quad to the clip rect instead of discarding fragments
    let fringe = select(0.0, 1.0 / screen.z, transform != 0u);
    let lo = max(pos - fringe, bounds.xy);
    let hi = max(min(pos + size + fringe, bounds.zw), lo);
    let world = mix(lo, hi, corners[i]);
    let local = world - pos;

    let tr = transforms[transform];
    let placed = vec2f(
        tr.rot.x * world.x - tr.rot.y * world.y,
        tr.rot.y * world.x + tr.rot.x * world.y,
    ) + tr.shift;

    let ndc = placed / screen.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    let linear = select(
        pow((tint.rgb + 0.055) / 1.055, vec3f(2.4)),
        tint.rgb / 12.92,
        tint.rgb <= vec3f(0.04045),
    );
    return Out(
        vec4f(ndc, 0.0, 1.0),
        local,
        size,
        radius,
        vec4f(uv_pos, uv_size),
        tr.clip,
        vec4f(linear, tint.a),
        pixelated,
    );
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let half = in.size * 0.5;
    // the radius of the corner in this quadrant, as much of it as fits
    let side = select(in.radius.xw, in.radius.yz, in.local.x > half.x);
    let radius = min(select(side.x, side.y, in.local.y > half.y), min(half.x, half.y));
    let q = abs(in.local - half) - half + radius;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
    let texels = vec2f(textureDimensions(atlas));
    // the box shows the whole source, so at its own size every pixel lands on a texel. Samples
    // stay half a texel inside, so filtering does not pick up what is around it
    let across = clamp(in.local / max(in.size, vec2f(1e-6)), vec2f(0.0), vec2f(1.0));
    let half_texel = 0.5 / texels;
    let end = in.source.xy + in.source.zw - half_texel;
    let at = max(min(in.source.xy + across * in.source.zw, end), in.source.xy + half_texel);
    // landing on a texel's center gives that texel alone, even with a linear sampler
    let uv = select(at, (floor(at * texels) + 0.5) / texels, (in.pixelated & 1u) != 0u);
    var color = textureSample(atlas, samp, uv);
    // a texture of its own that holds sRGB values in a plain format is decoded here
    if (in.pixelated & 2u) != 0u {
        let c = color.rgb;
        color = vec4f(select(pow((c + 0.055) / 1.055, vec3f(2.4)), c / 12.92, c <= vec3f(0.04045)), color.a);
    }
    color = color * in.tint;
    let p = in.clip.xy / screen.z;
    let inside = f32(all(p >= in.outer.xy) && all(p < in.outer.zw));
    return vec4f(color.rgb, color.a * clamp(0.5 - d * screen.z, 0.0, 1.0) * inside);
}
