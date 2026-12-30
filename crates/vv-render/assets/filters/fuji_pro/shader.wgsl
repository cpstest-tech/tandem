fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let cool_s = vec3<f32>(-0.02, 0.035, 0.04);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = c.rgb * vec3<f32>(0.97, 1.03, 1.02) + cool_s * (1.0 - l);
    rgb = rgb * 0.94 + vec3<f32>(0.025, 0.03, 0.03);
    rgb = mix(vec3<f32>(l), rgb, 0.94);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
