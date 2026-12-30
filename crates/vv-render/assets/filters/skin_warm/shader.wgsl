fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let skin = clamp((c.r - c.b) * 2.2, 0.0, 1.0) * smoothstep(0.15, 0.8, c.r);
    var rgb = c.rgb + vec3<f32>(0.055, 0.028, 0.005) * skin;
    rgb = rgb * 0.96 + 0.03;
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
