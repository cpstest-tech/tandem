fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let q = uv - 0.5;
    let ang = fract((atan2(q.x, -q.y) / 6.2831853) + 1.0);
    let soft = param(0u);
    let edge = p * (1.0 + soft * 2.0) - soft;
    let m = 1.0 - smoothstep(edge - soft, edge + soft, ang);
    return mix(src(uv), dst(uv), m);
}
