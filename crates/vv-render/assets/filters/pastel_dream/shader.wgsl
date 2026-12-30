fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    var rgb = c.rgb * 0.80 + vec3<f32>(0.16, 0.14, 0.18);
    rgb *= vec3<f32>(1.04, 0.99, 1.06);
    let l = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(l), rgb, 0.78);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
