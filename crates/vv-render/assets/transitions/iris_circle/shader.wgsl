fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let sz = fx_size();
    let asp = sz.x / max(sz.y, 1.0);
    let d = length((uv - 0.5) * vec2<f32>(asp, 1.0));
    let max_r = length(vec2<f32>(0.5 * asp, 0.5));
    let soft = param(0u);
    let r = p * (max_r + soft * 2.0) - soft;
    let m = 1.0 - smoothstep(r - soft, r + soft, d);
    return mix(src(uv), dst(uv), m);
}
