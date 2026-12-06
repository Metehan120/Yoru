@group(0) @binding(0) var<uniform> screen: vec4f;

struct Rect {
    @location(0) pos: vec2f,
    @location(1) size: vec2f,
    @location(2) color: vec4f,
    @location(3) radius: f32,
    @location(4) bounds: vec4f,
    @location(5) border: f32,
    @location(6) border_color: vec4f,
}

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) size: vec2f,
    @location(2) color: vec4f,
    @location(3) radius: f32,
    @location(4) @interpolate(flat) bounds: vec4f,
    @location(5) border: f32,
    @location(6) border_color: vec4f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, r: Rect) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
        vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));
    let local = corners[i] * r.size;
    let ndc = (r.pos + local) / screen.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return Out(vec4f(ndc, 0.0, 1.0), local, r.size, r.color, r.radius, r.bounds, r.border, r.border_color);
}

fn srgb_to_linear(c: vec3f) -> vec3f {
    return select(
        pow((c + 0.055) / 1.055, vec3f(2.4)),
        c / 12.92,
        c <= vec3f(0.04045),
    );
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let p = in.clip.xy;
    if p.x < in.bounds.x || p.y < in.bounds.y || p.x > in.bounds.z || p.y > in.bounds.w {
        discard;
    }

    let half = in.size * 0.5;
    let q = abs(in.local - half) - half + in.radius;
    let d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;

    var t = 0.0;
    if in.border > 0.0 {
        t = clamp(0.5 + d + in.border, 0.0, 1.0);
    }

    let rgb = mix(srgb_to_linear(in.color.rgb), srgb_to_linear(in.border_color.rgb), t);
    let a = mix(in.color.a, in.border_color.a, t);
    return vec4f(rgb, a * clamp(0.5 - d, 0.0, 1.0));
}
