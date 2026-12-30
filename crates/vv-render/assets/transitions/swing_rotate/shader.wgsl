fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let ang = sin(p * 3.14159265) * 1.35 * select(-1.0, 1.0, p < 0.5);
    let q0 = uv - 0.5;
    let ca = cos(ang);
    let sa = sin(ang);
    let scale = 1.0 + sin(p * 3.14159265) * 0.45;
    let r = vec2<f32>(q0.x * ca - q0.y * sa, q0.x * sa + q0.y * ca) / scale + 0.5;
    let sample_uv = clamp(r, vec2<f32>(0.0), vec2<f32>(1.0));
    return mix(src(sample_uv), dst(sample_uv), smoothstep(0.38, 0.62, p));
}
