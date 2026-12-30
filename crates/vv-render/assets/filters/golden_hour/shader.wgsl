fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    var rgb = c.rgb * vec3<f32>(1.14, 1.03, 0.80);
    rgb += vec3<f32>(0.08, 0.04, -0.04) * smoothstep(0.25, 0.95, l);
    rgb = mix(vec3<f32>(l), rgb, 1.12);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
