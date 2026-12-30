fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = mix(vec3<f32>(l), c.rgb, 0.65);
    rgb = pow(max(rgb, vec3<f32>(0.0001)), vec3<f32>(1.28));
    rgb *= vec3<f32>(0.94, 0.96, 1.0);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
