fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let e = p * p * (3.0 - 2.0 * p);
    let blur = sin(p * 3.14159265) * 0.045;
    var acc = vec4<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let off = (f32(i) / 7.0 - 0.5) * blur;
        let x = uv.x + e + off;
        if (x < 1.0) {
            acc += src(vec2<f32>(clamp(x, 0.0, 1.0), uv.y));
        } else {
            acc += dst(vec2<f32>(clamp(x - 1.0, 0.0, 1.0), uv.y));
        }
    }
    return acc / 8.0;
}
