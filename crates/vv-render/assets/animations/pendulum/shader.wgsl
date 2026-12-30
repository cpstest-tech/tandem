fn effect(uv: vec2<f32>) -> vec4<f32> {
    let a = sin(fx_progress() * 6.2831853) * 0.06;
    let d = uv - vec2<f32>(0.5, 0.0);
    let ca = cos(a);
    let sa = sin(a);
    let q = vec2<f32>(d.x * ca - d.y * sa, d.x * sa + d.y * ca) / 1.08 + vec2<f32>(0.5, 0.0);
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
