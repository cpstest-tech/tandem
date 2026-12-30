fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let t = fx_time();
    let c = straight(src(uv));
    let x = uv.x + sin(t * 0.8 + uv.y * 2.5) * 0.15;
    let mask = (1.0 - smoothstep(0.0, 0.35, abs(x - 0.12))) + (1.0 - smoothstep(0.0, 0.35, abs(x - 0.92)));
    let prism = 0.5 + 0.5 * cos(6.28318 * (uv.y * 1.4 + t * 0.25 + vec3<f32>(0.0, 0.33, 0.67)));
    let rgb = clamp(c.rgb + prism * mask * k * 0.42, vec3<f32>(0.0), vec3<f32>(1.0));
    return premul(vec4<f32>(rgb, c.a));
}
