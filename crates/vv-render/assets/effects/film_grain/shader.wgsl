fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = src(uv);
    let p = floor(uv * fx_size() / param(1u));
    let n = fract(sin(dot(p + fract(fx_time() * 24.0) * 91.7, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5;
    let rgb = clamp(c.rgb + vec3<f32>(n * param(0u) * c.a), vec3<f32>(0.0), vec3<f32>(c.a));
    return vec4<f32>(rgb, c.a);
}
