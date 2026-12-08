// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct Transform {
    rot: vec2f,
    shift: vec2f,
    clip: vec4f,
    round: vec4f,
    radius: vec4f,
    space: vec4f,
}

@group(1) @binding(0) var<storage, read> transforms: array<Transform>;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) radius: vec4f,
    @location(3) uv: vec2f,
    @location(4) @interpolate(flat) outer: vec4f,
    @location(5) @interpolate(flat) tint: vec4f,
    @location(6) @interpolate(flat) pixelated: u32,
    @location(7) @interpolate(flat) round: vec4f,
    @location(8) @interpolate(flat) round_radius: vec4f,
    @location(9) @interpolate(flat) space: vec4f,
}

// how much of the pixel at `p` is inside the rounded clip
fn rounded(p: vec2f, round: vec4f, radius: vec4f, space: vec4f) -> f32 {
    if all(radius == vec4f(0.0)) {
        return 1.0;
    }
    let v = p - space.zw;
    let local = vec2f(space.x * v.x + space.y * v.y, space.x * v.y - space.y * v.x);
    let half = (round.zw - round.xy) * 0.5;
    let at = local - round.xy - half;
    let side = select(radius.xw, radius.yz, at.x > 0.0);
    let corner = min(select(side.x, side.y, at.y > 0.0), min(half.x, half.y));
    let q = abs(at) - half + corner;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - corner;
    return clamp(0.5 - d * screen.z, 0.0, 1.0);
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
    let t = clamp(local / max(size, vec2f(1e-6)), vec2f(0.0), vec2f(1.0));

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
        uv_pos + t * uv_size,
        tr.clip,
        vec4f(linear, tint.a),
        pixelated,
        tr.round,
        tr.radius,
        tr.space,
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
    // landing on a texel's center gives that texel alone, even with a linear sampler
    let texels = vec2f(textureDimensions(atlas));
    let uv = select(in.uv, (floor(in.uv * texels) + 0.5) / texels, in.pixelated != 0u);
    let color = textureSample(atlas, samp, uv) * in.tint;
    let p = in.clip.xy / screen.z;
    var inside = f32(all(p >= in.outer.xy) && all(p < in.outer.zw));
    inside *= rounded(p, in.round, in.round_radius, in.space);
    return vec4f(color.rgb, color.a * clamp(0.5 - d * screen.z, 0.0, 1.0) * inside);
}
