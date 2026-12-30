fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let r = smoothstep(0.05, 0.92, c.r) * 1.06;
    let g = pow(max(c.g, 0.0001), 0.92) * 1.02;
    let b = c.b * 0.85 + 0.12 * (1.0 - c.b);
    let rgb = mix(c.rgb, vec3<f32>(r, g, b), k);
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
