fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let top = uv.y < 0.5;
    let shift = select(p, -p, top);
    let q = uv + vec2<f32>(shift, 0.0);
    if (q.x >= 0.0 && q.x <= 1.0) {
        return src(q);
    }
    return dst(uv);
}
