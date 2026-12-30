fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = mix(vec3<f32>(l), c.rgb, 0.42);
    rgb = pow(max(rgb, vec3<f32>(0.0001)), vec3<f32>(1.55)) * vec3<f32>(0.55, 0.72, 1.12);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
