fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = 1.0 - pow(1.0 - p, 3.0);
    let s = mix(1.35, 1.0, e);
    let q = (uv - 0.5) / s + 0.5;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0))) * e;
}
