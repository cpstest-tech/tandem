fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = p * p;
    let s = mix(1.0, 0.65, e);
    let q = (uv - 0.5) / s + 0.5;
    if (any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    return src(q) * (1.0 - e);
}
