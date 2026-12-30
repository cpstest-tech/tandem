fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let s = mix(1.18, 1.0, p);
    let q = (uv - 0.5) / s + 0.5 + vec2<f32>(-0.02 * (p - 0.5), 0.015 * (1.0 - p));
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
