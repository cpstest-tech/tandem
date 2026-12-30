fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let f = fract(uv.x * floor(param(0u)));
    let m = smoothstep(p - 0.04, p + 0.04, 1.0 - f);
    return mix(src(uv), dst(uv), m);
}
