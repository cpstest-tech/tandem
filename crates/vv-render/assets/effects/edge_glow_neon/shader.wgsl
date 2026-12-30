fn effect(uv: vec2<f32>) -> vec4<f32> {
    let px = 1.5 / fx_size();
    let c = straight(src(uv));
    let l0 = dot(straight(src(uv + vec2<f32>(px.x, 0.0))).rgb, vec3<f32>(0.333));
    let l1 = dot(straight(src(uv - vec2<f32>(px.x, 0.0))).rgb, vec3<f32>(0.333));
    let l2 = dot(straight(src(uv + vec2<f32>(0.0, px.y))).rgb, vec3<f32>(0.333));
    let l3 = dot(straight(src(uv - vec2<f32>(0.0, px.y))).rgb, vec3<f32>(0.333));
    let edge = clamp((abs(l0 - l1) + abs(l2 - l3)) * 5.0, 0.0, 1.0);
    let neon = mix(vec3<f32>(0.0, 0.9, 1.0), vec3<f32>(1.0, 0.15, 0.85), uv.x);
    let rgb = mix(c.rgb, c.rgb * 0.25 + neon * edge, param(0u));
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
