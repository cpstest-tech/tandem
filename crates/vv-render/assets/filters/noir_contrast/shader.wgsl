fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.299, 0.587, 0.114));
    let cr = clamp((l - 0.5) * 1.65 + 0.5, 0.0, 1.0);
    let d = length(uv - 0.5);
    let v = cr * (1.0 - 0.35 * smoothstep(0.3, 0.8, d));
    return premul(vec4<f32>(clamp(mix(c.rgb, vec3<f32>(v), k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
