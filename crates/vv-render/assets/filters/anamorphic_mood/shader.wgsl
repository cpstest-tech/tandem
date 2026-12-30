fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = c.rgb * vec3<f32>(0.96, 1.0, 1.05) + mix(vec3<f32>(0.0, 0.03, 0.07), vec3<f32>(0.09, 0.06, -0.02), l);
    rgb = rgb * 0.90 + 0.035;
    let d = length((uv - 0.5) * vec2<f32>(1.15, 1.0));
    rgb *= 1.0 - 0.28 * smoothstep(0.35, 0.85, d);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
