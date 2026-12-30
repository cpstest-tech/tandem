fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = 1.0 - pow(1.0 - p, 3.0);
    let q = uv - vec2<f32>((1.0 - e) * 0.9, 0.0);
    if (q.x < 0.0 || q.x > 1.0) { return vec4<f32>(0.0); }
    return src(q);
}
