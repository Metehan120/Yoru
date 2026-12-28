// Shrinks a texture to half its size, and copies one as it is.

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

@fragment
fn fs_copy(@builtin(position) at: vec4f) -> @location(0) vec4f {
    return textureSampleLevel(
        from_texture, from_sampler, at.xy / vec2f(textureDimensions(from_texture)), 0.0);
}
