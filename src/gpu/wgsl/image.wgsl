// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) radius: f32,
    @location(3) uv: vec2f,
}

@vertex
fn vs(
    @builtin(vertex_index) i: u32,
    @location(0) pos: vec2f,
    @location(1) size: vec2f,
    @location(2) radius: f32,
    @location(3) uv_pos: vec2f,
    @location(4) uv_size: vec2f,
    @location(5) bounds: vec4f,
) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
        vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));

    // shrink the quad to the clip rect instead of discarding fragments
    let lo = max(pos, bounds.xy);
    let hi = max(min(pos + size, bounds.zw), lo);
    let world = mix(lo, hi, corners[i]);
    let local = world - pos;
    let t = local / max(size, vec2f(1e-6));

    let ndc = world / screen.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return Out(vec4f(ndc, 0.0, 1.0), local, size, radius, uv_pos + t * uv_size);
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let half = in.size * 0.5;
    let q = abs(in.local - half) - half + in.radius;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;
    let color = textureSample(atlas, samp, in.uv);
    return vec4f(color.rgb, color.a * clamp(0.5 - d * screen.z, 0.0, 1.0));
}
