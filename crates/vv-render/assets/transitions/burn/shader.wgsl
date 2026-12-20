// The incoming clip eats through the outgoing one along a glowing edge.
fn burn_hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

fn burn_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(burn_hash(i), burn_hash(i + vec2<f32>(1.0, 0.0)), u.x),
               mix(burn_hash(i + vec2<f32>(0.0, 1.0)), burn_hash(i + vec2<f32>(1.0, 1.0)), u.x), u.y);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let n = min(0.6 * burn_noise(uv * 5.0) + 0.4 * burn_noise(uv * 13.0 + 4.0), 0.999);
    let a = src(uv);
    let b = dst(uv);
    if (n < p) { return b; }
    let edge = (1.0 - smoothstep(0.0, max(param(0u), 0.0001), n - p)) * sin(p * 3.1415927);
    let fire = vec3<f32>(1.0, 0.55, 0.15) * edge * 1.5;
    return vec4<f32>(min(a.rgb + fire * a.a, vec3<f32>(a.a)), a.a);
}
