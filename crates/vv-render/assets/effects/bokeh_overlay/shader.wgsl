fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let t = fx_time();
    var glow = vec3<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        let fi = f32(i);
        let center = vec2<f32>(
            fract(sin(fi * 12.3) * 437.1 + t * 0.04 * (0.5 + fract(fi * 0.37))),
            fract(cos(fi * 9.7) * 213.7 - t * 0.03)
        );
        let r = 0.05 + 0.04 * fract(fi * 0.61);
        let d = length(uv - center);
        let orb = smoothstep(r, r * 0.35, d) * 0.28;
        let col = mix(vec3<f32>(1.0, 0.85, 0.55), vec3<f32>(0.55, 0.88, 1.0), fract(fi * 0.43));
        glow += col * orb;
    }
    return premul(vec4<f32>(clamp(c.rgb + glow * param(0u), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
