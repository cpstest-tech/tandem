fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = fx_progress() * 6.2831853;
    let a = sin(t * 2.0) * 0.022 + cos(t * 3.0) * 0.012;
    let off = vec2<f32>(sin(t * 3.0) * 0.01, cos(t * 2.0) * 0.01);
    let d = (uv - 0.5) / 1.08;
    let ca = cos(a);
    let sa = sin(a);
    let q = vec2<f32>(d.x * ca - d.y * sa, d.x * sa + d.y * ca) + 0.5 + off;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
