fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = fx_progress() * 6.2831853;
    let s = 1.06 + 0.025 * sin(t);
    let off = vec2<f32>(sin(t) * 0.015, cos(t * 2.0) * 0.01);
    let q = (uv - 0.5) / s + 0.5 + off;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
