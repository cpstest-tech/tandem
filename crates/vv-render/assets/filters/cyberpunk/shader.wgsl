fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let shadow_c = vec3<f32>(0.02, 0.12, 0.24);
    let high_c = vec3<f32>(0.24, -0.04, 0.22);
    var rgb = c.rgb + mix(shadow_c, high_c, smoothstep(0.2, 0.8, l));
    rgb = (rgb - 0.5) * 1.18 + 0.5;
    rgb = mix(vec3<f32>(l), rgb, 1.28);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
