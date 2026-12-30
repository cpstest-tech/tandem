fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let s = sin(p * 3.14159265) * param(0u);
    let d = (uv - 0.5) * s;
    var acc = vec4<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let t = (f32(i) / 7.0) * 0.6;
        let q = clamp(uv - d * t, vec2<f32>(0.0), vec2<f32>(1.0));
        acc += mix(src(q), dst(q), p);
    }
    return acc / 8.0;
}
