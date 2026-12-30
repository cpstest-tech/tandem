fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.25, 0.65, 0.10));
    let s = smoothstep(0.04, 0.96, l);
    let tint = vec3<f32>(s * 0.98, s * 0.99, s * 1.02);
    return premul(vec4<f32>(clamp(mix(c.rgb, tint, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
