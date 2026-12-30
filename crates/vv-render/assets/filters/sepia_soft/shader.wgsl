fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let sep = vec3<f32>(
        dot(c.rgb, vec3<f32>(0.393, 0.769, 0.189)),
        dot(c.rgb, vec3<f32>(0.349, 0.686, 0.168)),
        dot(c.rgb, vec3<f32>(0.272, 0.534, 0.131))
    );
    let rgb = mix(c.rgb, sep * 0.95 + 0.03, k);
    return premul(vec4<f32>(clamp(rgb, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
