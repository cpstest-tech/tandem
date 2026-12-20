fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = src(uv);
    let on = step(0.5, fract(fx_time() * param(0u)));
    let k = on * param(1u);
    let dark = c * (1.0 - k);
    let white = mix(c.rgb, vec3<f32>(c.a), k);
    return mix(dark, vec4<f32>(white, c.a), param(2u));
}
