fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = p * p * p;
    let q = uv - vec2<f32>(e, 0.0);
    if (q.x < 0.0 || q.x > 1.0) { return vec4<f32>(0.0); }
    return src(q) * (1.0 - e * 0.3);
}
