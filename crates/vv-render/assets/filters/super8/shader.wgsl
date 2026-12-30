fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    var rgb = c.rgb * vec3<f32>(1.08, 1.0, 0.82) + vec3<f32>(0.06, 0.045, 0.02);
    rgb = (rgb - 0.5) * 1.08 + 0.5;
    let d = length(uv - 0.5);
    rgb *= 1.0 - 0.35 * smoothstep(0.32, 0.78, d);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
