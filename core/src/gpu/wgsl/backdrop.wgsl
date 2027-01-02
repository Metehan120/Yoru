// Shrinks a texture to half or a quarter of its size, and copies one as it is.

@group(0) @binding(0) var from_texture: texture_2d<f32>;
@group(0) @binding(1) var from_sampler: sampler;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    // one triangle over everything
    let at = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4f(at * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_shrink(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(from_texture));
    // half of an odd size is rounded down, so this has to be a share of what is drawn into
    let half = max(floor(vec2f(textureDimensions(from_texture)) * 0.5), vec2f(1.0));
    let middle = at.xy / half;
    // each is an average of four, so what moves by a pixel does not flicker
    return 0.25 * (
        textureSampleLevel(from_texture, from_sampler, middle + texel * vec2f(-1.0, -1.0), 0.0)
        + textureSampleLevel(from_texture, from_sampler, middle + texel * vec2f(1.0, -1.0), 0.0)
        + textureSampleLevel(from_texture, from_sampler, middle + texel * vec2f(-1.0, 1.0), 0.0)
        + textureSampleLevel(from_texture, from_sampler, middle + texel * vec2f(1.0, 1.0), 0.0));
}

// Two of `fs_shrink` in one pass. Together they weigh ten texels each way as 1 1 2 2 2 2 2 2 1 1,
// which five samples between pairs of them give.
@fragment
fn fs_quarter(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(from_texture));
    let quarter = max(floor(vec2f(textureDimensions(from_texture)) * 0.25), vec2f(1.0));
    let middle = at.xy / quarter;
    var weights = array<f32, 5>(1.0, 2.0, 2.0, 2.0, 1.0);
    var sum = vec4f(0.0);
    for (var y = 0; y < 5; y++) {
        for (var x = 0; x < 5; x++) {
            let step = vec2f(f32(x - 2), f32(y - 2)) * 2.0;
            sum += weights[x] * weights[y] * textureSampleLevel(
                from_texture, from_sampler, middle + texel * step, 0.0);
        }
    }
    return sum / 64.0;
}

@fragment
fn fs_copy(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureSampleLevel(
        from_texture, from_sampler, at.xy / vec2f(textureDimensions(from_texture)), 0.0);
}

// A gaussian one texel wide, over a level as big as what is drawn into: nine samples between pairs
// of the five by five texels. The glass then needs only a few samples of what this made.
@fragment
fn fs_blur(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let texel = 1.0 / vec2f(textureDimensions(from_texture));
    var weights = array<f32, 3>(0.29868, 0.40264, 0.29868);
    var offsets = array<f32, 3>(-1.18243, 0.0, 1.18243);
    var sum = vec4f(0.0);
    for (var y = 0; y < 3; y++) {
        for (var x = 0; x < 3; x++) {
            let step = vec2f(offsets[x], offsets[y]);
            sum += weights[x] * weights[y] * textureSampleLevel(
                from_texture, from_sampler, (at.xy + step) * texel, 0.0);
        }
    }
    return sum;
}
