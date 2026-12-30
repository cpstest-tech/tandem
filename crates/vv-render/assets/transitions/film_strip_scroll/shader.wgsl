fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let y = uv.y + p * 1.12;
    if (y < 1.0) { return src(vec2<f32>(uv.x, y)); }
    if (y < 1.12) { return vec4<f32>(0.02, 0.02, 0.02, 1.0); }
    return dst(vec2<f32>(uv.x, y - 1.12));
}
