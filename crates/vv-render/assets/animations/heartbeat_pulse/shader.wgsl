fn effect(uv: vec2<f32>) -> vec4<f32> {
    let t = fract(fx_progress() * 2.0);
    let b1 = exp(-pow((t - 0.2) * 14.0, 2.0));
    let b2 = exp(-pow((t - 0.36) * 16.0, 2.0)) * 0.7;
    let s = 1.0 + (b1 + b2) * 0.09;
    let q = (uv - 0.5) / s + 0.5;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
