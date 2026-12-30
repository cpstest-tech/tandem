fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let dir = uv - 0.5;
    let d = length(dir);
    let amp = sin(p * 3.14159265) * 0.04;
    let w = sin(d * param(0u) - p * 12.0) * amp;
    let q = clamp(uv + normalize(dir + vec2<f32>(0.0001)) * w, vec2<f32>(0.0), vec2<f32>(1.0));
    return mix(src(q), dst(q), p);
}
