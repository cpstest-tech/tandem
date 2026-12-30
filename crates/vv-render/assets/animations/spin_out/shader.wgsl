fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = p * p;
    let a = e * 2.2;
    let s = mix(1.0, 0.4, e);
    let d = (uv - 0.5) / s;
    let ca = cos(a);
    let sa = sin(a);
    let q = vec2<f32>(d.x * ca - d.y * sa, d.x * sa + d.y * ca) + 0.5;
    if (any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) { return vec4<f32>(0.0); }
    return src(q) * (1.0 - e);
}
