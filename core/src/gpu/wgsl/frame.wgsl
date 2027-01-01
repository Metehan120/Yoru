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
    @location(11) stops: u32,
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
    @location(9) @interpolate(flat) whole: vec4f,
    // and the transform
    @location(10) @interpolate(flat) stops: vec2u,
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

@vertex
fn vs(@builtin(vertex_index) i: u32, r: Rect) -> Out {
    // shrink the quad to the clip rect instead of discarding fragments;
    // a fully clipped rect collapses to zero area and rasterizes nothing
    // a rotated edge crosses pixels, so its quad gets a pixel of room to fade out in;
    // a shadow (shape below zero) also needs room for its blur, which is in `border`
    let t = transforms[r.transform];
    let pixel = 1.0 / screen.z;
    let fringe = select(
        select(0.0, pixel, t.rot.y != 0.0 || t.rot.x < 0.0),
        r.border + pixel,
        r.shape < 0.0,
    );
    let lo = max(r.pos - fringe, r.bounds.xy);
    let hi = max(min(r.pos + r.size + fringe, r.bounds.zw), lo);
    let world = mix(lo, hi, corner(i));

    let placed = vec2f(
        t.rot.x * world.x - t.rot.y * world.y,
        t.rot.y * world.x + t.rot.x * world.y,
    ) + t.shift;

    // gradient position is affine in the quad, so the vertex stage can do it
    let span = abs(r.size.x * r.grad_dir.x) + abs(r.size.y * r.grad_dir.y);
    var grad_t = 0.0;
    if span > 0.0 {
        grad_t = clamp(0.5 + dot(world - r.pos - r.size * 0.5, r.grad_dir) / span, 0.0, 1.0);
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
        t.whole,
        vec2u(r.stops, r.transform),
    );
}

// the distance to the edge of a shape at `local`, from its top left corner: negative inside
fn edge_distance(local: vec2f, size: vec2f, settings: vec4f, shape: f32) -> f32 {
    let half = size * 0.5;
    // the radius of the corner in this quadrant, as much of it as fits
    let side = select(settings.xw, settings.yz, local.x > half.x);
    let radius = min(select(side.x, side.y, local.y > half.y), min(half.x, half.y));
    let q = abs(local - half) - half + radius;
    var d = length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;

    if shape > 0.0 && shape < 4.5 {
        let w = size.x;
        let h = size.y;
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
        d = sd_triangle(local, a, b, c);
    }
    // the others carry their settings in `radius`
    let p_mid = local - half;
    let round_r = min(half.x, half.y);
    if shape == 5.0 {
        d = sd_ellipse(p_mid, half);
    } else if shape == 6.0 {
        d = sd_polygon(p_mid, round_r, settings.x);
    } else if shape == 7.0 {
        d = sd_star(p_mid, round_r, settings.x, settings.y);
    } else if shape == 8.0 {
        d = sd_arc(p_mid, round_r, settings.x, settings.y, settings.z);
    }
    return d;
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
    return filled(in);
}

fn filled(in: Out) -> vec4f {
    // a shadow of shape `k` is sent as `-1 - k`
    let shadow = in.shape < 0.0;
    let shape = select(in.shape, -1.0 - in.shape, shadow);
    let d = edge_distance(in.local, in.size, in.radius, shape);

    let p = in.clip.xy / screen.z;
    let inside = inside_clips(in.stops.y, in.whole, p);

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

    var base = mix(in.color, in.color2, in.grad_t);
    // where the first stop is above the lowest 8 bits, which count them
    if in.stops.x != 0u {
        let first = in.stops.x >> 8u;
        var lo = Stop(in.color, 0.0);
        var hi = Stop(in.color2, 1.0);
        for (var i = 0u; i < (in.stops.x & 255u); i++) {
            let stop = gradient_stops[first + i];
            if in.grad_t < stop.at {
                hi = stop;
                break;
            }
            lo = stop;
        }
        let along = (in.grad_t - lo.at) / max(hi.at - lo.at, 1e-6);
        base = mix(lo.color, hi.color, clamp(along, 0.0, 1.0));
    }
    let c = mix(base, in.border_color, t);
    return vec4f(c.rgb, c.a * clamp(0.5 - d * screen.z, 0.0, 1.0) * inside);
}

// What is behind the window's current layer, and smaller versions of it.
@group(1) @binding(0) var behind: texture_2d<f32>;
// The smaller versions, blurred: its first level is half the window.
@group(1) @binding(1) var soft: texture_2d<f32>;
@group(1) @binding(2) var behind_sampler: sampler;

// From this deviation on, `soft` is read. `spread_levels` in `backdrop.rs` has the same numbers.
const SOFT: f32 = 2.4;

// `spread` is the deviation in pixels. A wide one takes four samples of what is blurred already, a
// narrow one is a gaussian of 5 by 5 over a level where each of them is already an average of what
// is between them.
fn blurred(at: vec2f, spread: f32) -> vec4f {
    let texel = 1.0 / vec2f(textureDimensions(behind));
    if spread < 0.25 {
        return textureSampleLevel(behind, behind_sampler, at * texel, 0.0);
    }
    if spread >= SOFT {
        // the levels are 1.2 of their pixels wide
        let lod = min(log2(spread / 1.2), 7.0);
        // half a pixel of the finer level each way, which hides its squares
        let h = exp2(floor(lod)) * 0.5;
        let sum = textureSampleLevel(soft, behind_sampler, (at + vec2f(-h, -h)) * texel, lod - 1.0)
            + textureSampleLevel(soft, behind_sampler, (at + vec2f(h, -h)) * texel, lod - 1.0)
            + textureSampleLevel(soft, behind_sampler, (at + vec2f(-h, h)) * texel, lod - 1.0)
            + textureSampleLevel(soft, behind_sampler, (at + vec2f(h, h)) * texel, lod - 1.0);
        return sum * 0.25;
    }
    // toward the finer of the two levels, whose pixels show less, but never below it: the ones
    // under it are not made
    let octave = log2(max(spread, 1.0));
    let level = max(octave - 0.5, floor(octave));
    var sum = vec4f(0.0);
    var total = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let step = vec2f(f32(x), f32(y));
            let weight = exp(-dot(step, step) * 0.5);
            // turned, so they do not all fall on the same part of the level's pixels, which shows
            // them as squares
            let off = vec2f(step.x * 0.894 - step.y * 0.447, step.x * 0.447 + step.y * 0.894);
            sum += weight * textureSampleLevel(
                behind, behind_sampler, (at + off * spread) * texel, level);
            total += weight;
        }
    }
    return sum / total;
}

// Added to the shape of a backdrop, see `GLASS` in `frame_pipeline.rs`.
const GLASS: f32 = 16.0;

// `fs` for a layer that has glass, so that all of it is one draw.
@fragment
fn fs_glass(in: Out) -> @location(0) vec4f {
    // how the shape's own directions lie in the window, for one that is rotated. Taken for every
    // rect, as a derivative cannot be behind a branch
    let across = dpdx(in.local);
    let down = dpdy(in.local);
    if in.shape < GLASS {
        return filled(in);
    }
    return glass(in, in.shape - GLASS, across, down);
}

// A backdrop is sent as the shape, with the blur in `border`, and the bend and zoom in `stops`.
fn glass(in: Out, shape: f32, across: vec2f, down: vec2f) -> vec4f {
    let half = in.size * 0.5;
    let bend = f32(in.stops.x >> 16u) / 65535.0;
    let zoom = max(f32(in.stops.x & 65535u) / 1024.0, 0.01);
    let d = edge_distance(in.local, in.size, in.radius, shape);

    var moved = (half - in.local) * (1.0 - 1.0 / zoom);
    if bend > 0.0 {
        let e = vec2f(0.5, 0.0);
        let slope = vec2f(
            edge_distance(in.local + e.xy, in.size, in.radius, shape)
                - edge_distance(in.local - e.xy, in.size, in.radius, shape),
            edge_distance(in.local + e.yx, in.size, in.radius, shape)
                - edge_distance(in.local - e.yx, in.size, in.radius, shape));
        // the glass is flat in the middle and curves down to its edge like a quarter of a circle,
        // which shows what is further in the closer it gets
        let thick = min(half.x, half.y);
        let curved = max(min(thick * 0.85, 42.0), 0.001);
        let k = 1.0 - clamp(-d / curved, 0.0, 1.0);
        let most = min(min(curved * 1.5, thick * 0.86), 44.0);
        moved -= slope / max(length(slope), 0.0001)
            * bend * most * (1.0 - sqrt(max(1.0 - k * k, 0.0)));
    }
    let shift = vec2f(dot(moved, across), dot(moved, down)) * screen.z * screen.z;
    let seen = blurred(in.clip.xy + shift, in.border * 0.5 * screen.z);

    let p = in.clip.xy / screen.z;
    let inside = inside_clips(in.stops.y, in.whole, p);
    // in a see-through window what is behind comes multiplied by its alpha, and where nothing is
    // drawn there is nothing to show
    let color = seen.rgb / max(seen.a, 0.0001);
    return vec4f(color, clamp(0.5 - d * screen.z, 0.0, 1.0) * inside * seen.a);
}
