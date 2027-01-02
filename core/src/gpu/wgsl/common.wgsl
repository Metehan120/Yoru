// Before every shader that draws items: what all of them read, which is bound once a pass, and use.

// xy is the surface size in logical pixels, z the physical pixels per logical one
@group(0) @binding(0) var<uniform> screen: vec4f;

struct Transform {
    rot: vec2f,
    shift: vec2f,
    clip: vec4f,
    whole: vec4f,
    round: vec4f,
    radius: vec4f,
    round_rot: vec2f,
    around: u32,
}

@group(0) @binding(1) var<storage, read> transforms: array<Transform>;

// the colors between the ends of gradients, already linear
struct Stop {
    color: vec4f,
    at: f32,
}

@group(0) @binding(2) var<storage, read> gradient_stops: array<Stop>;

// where a corner of an instance's quad is in it, from 0 to 1. A strip: top left, top right, bottom
// left, bottom right
fn corner(i: u32) -> vec2f {
    return vec2f(vec2u(i & 1u, i >> 1u));
}

fn srgb_to_linear(c: vec3f) -> vec3f {
    return select(
        pow((c + 0.055) / 1.055, vec3f(2.4)),
        c / 12.92,
        c <= vec3f(0.04045),
    );
}

// how much of the pixel at `p` is inside the clips of a transform. Most are in its `whole` and need
// nothing else
fn inside_clips(transform: u32, whole: vec4f, p: vec2f) -> f32 {
    if all(p >= whole.xy) && all(p < whole.zw) {
        return 1.0;
    }
    let outer = transforms[transform].clip;
    if any(p < outer.xy) || any(p >= outer.zw) {
        return 0.0;
    }
    // this rounded clip and the ones around it
    var cover = 1.0;
    var next = transform;
    loop {
        let t = transforms[next];
        let q = p - t.round.xy;
        let at = vec2f(dot(t.round_rot, q), t.round_rot.x * q.y - t.round_rot.y * q.x);
        let side = select(t.radius.xw, t.radius.yz, at.x > 0.0);
        let radius = select(side.x, side.y, at.y > 0.0);
        let c = abs(at) - t.round.zw + radius;
        let d = length(max(c, vec2f(0.0))) + min(max(c.x, c.y), 0.0) - radius;
        cover = min(cover, clamp(0.5 - d * screen.z, 0.0, 1.0));
        next = t.around;
        if next == 0u {
            break;
        }
    }
    return cover;
}
