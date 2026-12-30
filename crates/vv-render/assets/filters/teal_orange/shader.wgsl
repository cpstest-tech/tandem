fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let shadow_tint = vec3<f32>(-0.08, 0.06, 0.14);
    let high_tint = vec3<f32>(0.16, 0.05, -0.10);
    var rgb = c.rgb + mix(shadow_tint, high_tint, smoothstep(0.18, 0.82, l)) * k;
    let sat = mix(1.0, 1.18, k);
    rgb = mix(vec3<f32>(l), rgb, sat);
    rgb = mix(c.rgb, (rgb - 0.5) * 1.12 + 0.5, k);
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
