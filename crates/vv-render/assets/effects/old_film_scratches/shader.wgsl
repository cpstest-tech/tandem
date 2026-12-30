fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let c = src(uv);
    let frame = floor(fx_time() * 16.0);
    let rx = fract(sin(frame * 19.19) * 43758.5453);
    let s1 = (1.0 - smoothstep(0.0, 0.003, abs(uv.x - rx))) * 0.45;
    let flick = 1.0 + (fract(sin(frame * 7.3) * 14231.7) - 0.5) * 0.1 * k;
    let rgb = clamp(c.rgb * flick + vec3<f32>(s1 * k * c.a), vec3<f32>(0.0), vec3<f32>(c.a));
    return vec4<f32>(rgb, c.a);
}
