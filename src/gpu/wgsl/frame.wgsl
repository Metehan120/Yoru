// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;

struct Transform {
    rot: vec2f,
    shift: vec2f,
    clip: vec4f,
    round: vec4f,
    radius: vec4f,
    space: vec4f,
}

@group(1) @binding(0) var<storage, read> transforms: array<Transform>;

struct Rect {
    @location(0) pos: vec2f,
    @location(1) size: vec2f,
    @location(2) color: vec4f,
    @location(3) radius: vec4f,
    @location(4) bounds: vec4f,
    @location(5) border: f32,
    @location(6) border_color: vec4f,
    @location(7) color2: vec4f,
    @location(8) grad_dir: vec2f,
    @location(9) shape: f32,
    @location(10) transform: u32,
    @location(11) grad_range: vec2f,
}

struct Out {
    @builtin(position) clip: vec4f,
    @location(0) local: vec2f,
    @location(1) @interpolate(flat) size: vec2f,
    @location(2) @interpolate(flat) color: vec4f,
    @location(3) @interpolate(flat) radius: vec4f,
    @location(4) @interpolate(flat) border: f32,
    @location(5) @interpolate(flat) border_color: vec4f,
    @location(6) @interpolate(flat) color2: vec4f,
    @location(7) grad_t: f32,
    @location(8) @interpolate(flat) shape: f32,
    @location(9) @interpolate(flat) outer: vec4f,
    @location(10) @interpolate(flat) grad_range: vec2f,
    @location(11) @interpolate(flat) round: vec4f,
    @location(12) @interpolate(flat) round_radius: vec4f,
    @location(13) @interpolate(flat) space: vec4f,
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

// the shapes below take `p` from the middle of the box, with y pointing down

fn sd_ellipse(p: vec2f, half: vec2f) -> f32 {
    let k0 = length(p / half);
    let k1 = length(p / (half * half));
    if k1 < 1e-6 {
        return -min(half.x, half.y);
    }
    return k0 * (k0 - 1.0) / k1;
}

// a regular polygon inside the circle of radius `r`, with a corner at the top
fn sd_polygon(p: vec2f, r: f32, sides: f32) -> f32 {
    let sector = 6.2831853 / sides;
    var a = atan2(p.x, -p.y);
    a = a - sector * floor(a / sector) - sector * 0.5;
    let q = length(p) * vec2f(cos(a), abs(sin(a)));
    let edge = r * vec2f(cos(sector * 0.5), sin(sector * 0.5));
    return length(q - vec2f(edge.x, clamp(q.y, 0.0, edge.y))) * sign(q.x - edge.x);
}

fn sd_star(p: vec2f, r: f32, points: f32, inner: f32) -> f32 {
    let sector = 6.2831853 / points;
    var a = atan2(p.x, -p.y);
    a = abs(a - sector * round(a / sector));
    let q = length(p) * vec2f(cos(a), sin(a));
    let tip = vec2f(r, 0.0);
    let edge = r * inner * vec2f(cos(sector * 0.5), sin(sector * 0.5)) - tip;
    let off = q - tip;
    let along = clamp(dot(off, edge) / dot(edge, edge), 0.0, 1.0);
    let side = edge.x * off.y - edge.y * off.x;
    return length(off - edge * along) * select(1.0, -1.0, side > 0.0);
}

// a ring cut down to `half` radians to each side of `middle`, clockwise from the top
fn sd_arc(p: vec2f, r: f32, middle: f32, half: f32, thickness: f32) -> f32 {
    if half <= 0.0 {
        return 1e6;
    }
    let width = min(thickness, r);
    // a pie has no inner edge, which would show as a dot in the middle
    var ring = length(p) - r;
    if width < r {
        ring = abs(length(p) - (r - width * 0.5)) - width * 0.5;
    }
    if half >= 3.14159 {
        return ring;
    }
    let up = vec2f(sin(middle), -cos(middle));
    let right = vec2f(cos(middle), sin(middle));
    let q = vec2f(abs(dot(p, right)), dot(p, up));
    let c = vec2f(sin(half), cos(half));
    let wedge = length(q - c * max(dot(q, c), 0.0)) * sign(c.y * q.x - c.x * q.y);
    return max(ring, wedge);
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
fn vs(@builtin(vertex_index) i: u32, r: Rect) -> Out {
    var corners = array<vec2f, 6>(
        vec2f(0.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 0.0),
        vec2f(1.0, 0.0), vec2f(0.0, 1.0), vec2f(1.0, 1.0));

    // shrink the quad to the clip rect instead of discarding fragments;
    // a fully clipped rect collapses to zero area and rasterizes nothing
    // a rotated edge crosses pixels, so its quad gets a pixel of room to fade out in;
    // a shadow (shape below zero) also needs room for its blur, which is in `border`
    let pixel = 1.0 / screen.z;
    let fringe = select(
        select(0.0, pixel, r.transform != 0u),
        r.border + pixel,
        r.shape < 0.0,
    );
    let lo = max(r.pos - fringe, r.bounds.xy);
    let hi = max(min(r.pos + r.size + fringe, r.bounds.zw), lo);
    let world = mix(lo, hi, corners[i]);

    let t = transforms[r.transform];
    let placed = vec2f(
        t.rot.x * world.x - t.rot.y * world.y,
        t.rot.y * world.x + t.rot.x * world.y,
    ) + t.shift;

    // gradient position is affine in the quad, so the vertex stage can do it
    let span = abs(r.size.x * r.grad_dir.x) + abs(r.size.y * r.grad_dir.y);
    var grad_t = 0.0;
    if span > 0.0 {
        grad_t = 0.5 + dot(world - r.pos - r.size * 0.5, r.grad_dir) / span;
    }

    let ndc = placed / screen.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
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
        t.clip,
        r.grad_range,
        t.round,
        t.radius,
        t.space,
    );
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    let half = in.size * 0.5;
    // the radius of the corner in this quadrant, as much of it as fits
    let side = select(in.radius.xw, in.radius.yz, in.local.x > half.x);
    let radius = min(select(side.x, side.y, in.local.y > half.y), min(half.x, half.y));
    let q = abs(in.local - half) - half + radius;
    var d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;

    // a shadow of shape `k` is sent as `-1 - k`
    let shadow = in.shape < 0.0;
    let shape = select(in.shape, -1.0 - in.shape, shadow);
    if shape > 0.0 && shape < 4.5 {
        let w = in.size.x;
        let h = in.size.y;
        var a = vec2f(w * 0.5, 0.0); // up
        var b = vec2f(0.0, h);
        var c = vec2f(w, h);
        let k = i32(shape);
        if k == 2 { // right
            a = vec2f(w, h * 0.5); b = vec2f(0.0, 0.0); c = vec2f(0.0, h);
        } else if k == 3 { // down
            a = vec2f(w * 0.5, h); b = vec2f(w, 0.0); c = vec2f(0.0, 0.0);
        } else if k == 4 { // left
            a = vec2f(0.0, h * 0.5); b = vec2f(w, h); c = vec2f(w, 0.0);
        }
        d = sd_triangle(in.local, a, b, c);
    }
    // the others carry their settings in `radius`
    let p_mid = in.local - half;
    let round_r = min(half.x, half.y);
    if shape == 5.0 {
        d = sd_ellipse(p_mid, half);
    } else if shape == 6.0 {
        d = sd_polygon(p_mid, round_r, in.radius.x);
    } else if shape == 7.0 {
        d = sd_star(p_mid, round_r, in.radius.x, in.radius.y);
    } else if shape == 8.0 {
        d = sd_arc(p_mid, round_r, in.radius.x, in.radius.y, in.radius.z);
    }

    let p = in.clip.xy / screen.z;
    var inside = f32(all(p >= in.outer.xy) && all(p < in.outer.zw));
    inside *= rounded(p, in.round, in.round_radius, in.space);

    if shadow {
        // never narrower than a pixel, so a sharp shadow is still antialiased
        let reach = max(in.border, 0.5 / screen.z);
        let fade = 1.0 - smoothstep(-reach, reach, d);
        return vec4f(in.color.rgb, in.color.a * fade * inside);
    }

    var t = 0.0;
    if in.border > 0.0 {
        t = clamp(0.5 + (d + in.border) * screen.z, 0.0, 1.0);
    }

    // a gradient with several stops is one instance per pair, each drawing its own stretch
    let lo = in.grad_range.x;
    let hi = in.grad_range.y;
    if (lo > 0.0 && in.grad_t < lo) || (hi < 1.0 && in.grad_t >= hi) {
        inside = 0.0;
    }
    let along = clamp((in.grad_t - lo) / (hi - lo), 0.0, 1.0);
    let base = mix(in.color, in.color2, along);
    let c = mix(base, in.border_color, t);
    return vec4f(c.rgb, c.a * clamp(0.5 - d * screen.z, 0.0, 1.0) * inside);
}
