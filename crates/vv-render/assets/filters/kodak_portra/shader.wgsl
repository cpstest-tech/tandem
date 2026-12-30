fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let lifted = c.rgb * 0.90 + vec3<f32>(0.05, 0.045, 0.04);
    let warm = lifted * vec3<f32>(1.05, 1.01, 0.94);
    let l = dot(warm, vec3<f32>(0.2126, 0.7152, 0.0722));
    let toned = mix(vec3<f32>(l), warm, 0.88);
    let rgb = mix(c.rgb, toned, k);
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
