fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let rgb = c.rgb * 0.78 + vec3<f32>(0.11, 0.105, 0.115);
    let l = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let toned = mix(vec3<f32>(l), rgb, 0.86);
    return premul(vec4<f32>(clamp(mix(c.rgb, toned, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
