fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let dark = vec3<f32>(0.10, 0.04, 0.28);
    let bright = vec3<f32>(1.0, 0.35, 0.55);
    let dt = mix(dark, bright, smoothstep(0.08, 0.92, l));
    return premul(vec4<f32>(mix(c.rgb, dt, param(0u)), c.a));
}
