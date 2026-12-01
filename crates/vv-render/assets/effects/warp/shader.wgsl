fn warp_hash(p: vec2<f32>) -> f32 { return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453); }

fn warp_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = warp_hash(i);
    let b = warp_hash(i + vec2<f32>(1.0, 0.0));
    let c = warp_hash(i + vec2<f32>(0.0, 1.0));
    let d = warp_hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y) * 2.0 - 1.0;
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = fx_time() * param(2u);
    let p = uv * param(1u);
    let offset = vec2<f32>(
        warp_noise(p + vec2<f32>(t, 3.7)) + 0.5 * warp_noise(p * 2.0 - vec2<f32>(t, 0.0)),
        warp_noise(p + vec2<f32>(9.2, -t)) + 0.5 * warp_noise(p * 2.0 + vec2<f32>(0.0, t)),
    );
    return src(clamp(uv + offset * param(0u), vec2<f32>(0.0), vec2<f32>(1.0)));
}
