fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let d = abs(uv.x - 0.5) * 2.0;
    let m = 1.0 - smoothstep(p - 0.02, p + 0.02, d);
    return mix(src(uv), dst(uv), m);
}
