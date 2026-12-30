fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = c.rgb * vec3<f32>(0.84, 0.94, 1.18) + vec3<f32>(-0.02, 0.01, 0.08) * (1.0 - l);
    rgb = (rgb - 0.5) * 1.08 + 0.48;
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
