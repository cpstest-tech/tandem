fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let t = fx_time();
    let c = straight(src(uv));
    let p1 = vec2<f32>(0.15 + 0.18 * sin(t * 0.7), 0.35 + 0.2 * cos(t * 0.5));
    let p2 = vec2<f32>(0.88 - 0.15 * cos(t * 0.6), 0.65 + 0.15 * sin(t * 0.8));
    let g1 = exp(-dot(uv - p1, uv - p1) * 4.5);
    let g2 = exp(-dot(uv - p2, uv - p2) * 5.2);
    let leak = vec3<f32>(1.0, 0.42, 0.12) * g1 + vec3<f32>(1.0, 0.75, 0.25) * g2 * 0.7;
    let rgb = 1.0 - (1.0 - c.rgb) * (1.0 - clamp(leak * k * 0.75, vec3<f32>(0.0), vec3<f32>(0.95)));
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
