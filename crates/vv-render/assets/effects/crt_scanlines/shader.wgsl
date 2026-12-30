fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let c = src(uv);
    let line = 0.5 + 0.5 * sin(uv.y * fx_size().y * 3.14159);
    let mask = mix(1.0, 0.72 + 0.28 * line, k);
    let d = length(uv - 0.5);
    let vig = 1.0 - 0.35 * k * smoothstep(0.35, 0.85, d);
    return vec4<f32>(c.rgb * mask * vig, c.a);
}
