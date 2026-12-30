fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u) * 0.012;
    let t = fx_time() * 4.5;
    let dx = sin(uv.y * 36.0 - t) * k;
    let dy = cos(uv.x * 24.0 - t * 0.8) * k * 0.6;
    return src(clamp(uv + vec2<f32>(dx, dy), vec2<f32>(0.0), vec2<f32>(1.0)));
}
