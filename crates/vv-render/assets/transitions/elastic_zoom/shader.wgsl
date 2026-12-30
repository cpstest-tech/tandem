fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    if (p < 0.5) {
        let t = p * 2.0;
        let s = 1.0 + t * t * 1.4;
        let q = clamp((uv - 0.5) / s + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        return mix(src(q), dst(uv), smoothstep(0.6, 1.0, t) * 0.5);
    }
    let t = (p - 0.5) * 2.0;
    let s = mix(2.2, 1.0, 1.0 - pow(1.0 - t, 3.0));
    let q = clamp((uv - 0.5) / s + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    return mix(src(uv), dst(q), smoothstep(0.0, 0.4, t));
}
