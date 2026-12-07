// xy is the surface size in logical pixels, z the physical pixels per logical one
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
    @location(9) shape: f32,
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
    @location(8) @interpolate(flat) shape: f32,
}

fn srgb_to_linear(c: vec3f) -> vec3f {
    return select(
        pow((c + 0.055) / 1.055, vec3f(2.4)),
        c / 12.92,
        c <= vec3f(0.04045),
    );
}

// signed distance to a triangle: negative inside, in pixels
fn sd_triangle(p: vec2f, a: vec2f, b: vec2f, c: vec2f) -> f32 {
    let e0 = b - a;
    let e1 = c - b;
    let e2 = a - c;
    let v0 = p - a;
    let v1 = p - b;
    let v2 = p - c;
    let pq0 = v0 - e0 * clamp(dot(v0, e0) / dot(e0, e0), 0.0, 1.0);
    let pq1 = v1 - e1 * clamp(dot(v1, e1) / dot(e1, e1), 0.0, 1.0);
    let pq2 = v2 - e2 * clamp(dot(v2, e2) / dot(e2, e2), 0.0, 1.0);
    let s = sign(e0.x * e2.y - e0.y * e2.x);
    let d = min(min(
        vec2f(dot(pq0, pq0), s * (v0.x * e0.y - v0.y * e0.x)),
        vec2f(dot(pq1, pq1), s * (v1.x * e1.y - v1.y * e1.x))),
        vec2f(dot(pq2, pq2), s * (v2.x * e2.y - v2.y * e2.x)));
    return -sqrt(d.x) * sign(d.y);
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
        r.shape,
    );
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let half = in.size * 0.5;
    let q = abs(in.local - half) - half + in.radius;
    var d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - in.radius;

    if in.shape > 0.0 {
        let w = in.size.x;
        let h = in.size.y;
        var a = vec2f(w * 0.5, 0.0); // up
        var b = vec2f(0.0, h);
        var c = vec2f(w, h);
        let k = i32(in.shape);
        if k == 2 { // right
            a = vec2f(w, h * 0.5); b = vec2f(0.0, 0.0); c = vec2f(0.0, h);
        } else if k == 3 { // down
            a = vec2f(w * 0.5, h); b = vec2f(w, 0.0); c = vec2f(0.0, 0.0);
        } else if k == 4 { // left
            a = vec2f(0.0, h * 0.5); b = vec2f(w, h); c = vec2f(w, 0.0);
        }
        d = sd_triangle(in.local, a, b, c);
    }

    var t = 0.0;
    if in.border > 0.0 {
        t = clamp(0.5 + (d + in.border) * screen.z, 0.0, 1.0);
    }

    let base = mix(in.color, in.color2, in.grad_t);
    let c = mix(base, in.border_color, t);
    return vec4f(c.rgb, c.a * clamp(0.5 - d * screen.z, 0.0, 1.0));
}
