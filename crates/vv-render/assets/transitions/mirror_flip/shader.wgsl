fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let t = sin(p * 3.14159265);
    let mx = abs(uv.x - 0.5) * 2.0;
    let q = mix(uv, vec2<f32>(0.5 - mx * 0.5, uv.y), t * 0.55);
    return mix(src(q), dst(q), smoothstep(0.25, 0.75, p));
}
