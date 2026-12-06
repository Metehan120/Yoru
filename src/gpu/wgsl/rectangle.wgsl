@group(0) @binding(0) var<uniform> screen: vec4f;

struct Rect {
    @location(0) pos: vec2f,
    @location(1) size: vec2f,
    @location(2) color: vec4f,
    @location(3) radius: f32,
    @location(4) bounds: vec4f,
    @location(5) border: f32,
    @location(6) border_color: vec4f,
    @location(7) color2: vec4f,
    @location(8) grad_dir: vec2f,
}

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) radius: f32,
    @location(4) @interpolate(flat) border: f32,
    @location(5) @interpolate(flat) border_color: vec4f,
    @location(6) @interpolate(flat) color2: vec4f,
    @location(7) grad_t: f32,
}

fn srgb_to_linear(c: vec3f) -> vec3f {
    return select(
        pow((c + 0.055) / 1.055, vec3f(2.4)),
        c / 12.92,
        c <= vec3f(0.04045),
    );
}

@vertex
fn vs(@builtin(vertex_index) i: u32, r: Rect) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
        vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));

    // shrink the quad to the clip rect instead of discarding fragments;
    // a fully clipped rect collapses to zero area and rasterizes nothing
    let lo = max(r.pos, r.bounds.xy);
    let hi = max(min(r.pos + r.size, r.bounds.zw), lo);
    let world = mix(lo, hi, corners[i]);

    // gradient position is affine in the quad, so the vertex stage can do it
    let span = abs(r.size.x * r.grad_dir.x) + abs(r.size.y * r.grad_dir.y);
    var grad_t = 0.0;
    if span > 0.0 {
        grad_t = clamp(0.5 + dot(world - r.pos - r.size * 0.5, r.grad_dir) / span, 0.0, 1.0);
    }

    let ndc = world / screen.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return Out(
        vec4f(ndc, 0.0, 1.0),
        world - r.pos,
        r.size,
        vec4f(srgb_to_linear(r.color.rgb), r.color.a),
        r.radius,
        r.border,
        vec4f(srgb_to_linear(r.border_color.rgb), r.border_color.a),
        vec4f(srgb_to_linear(r.color2.rgb), r.color2.a),
        grad_t,
    );
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let half = in.size * 0.5;
    let q = abs(in.local - half) - half + in.radius;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;

    var t = 0.0;
    if in.border > 0.0 {
        t = clamp(0.5 + d + in.border, 0.0, 1.0);
    }

    let base = mix(in.color, in.color2, in.grad_t);
    let c = mix(base, in.border_color, t);
    return vec4f(c.rgb, c.a * clamp(0.5 - d, 0.0, 1.0));
}
