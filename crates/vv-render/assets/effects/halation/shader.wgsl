fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let px = 4.0 / fx_size();
    var h = vec3<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let a = f32(i) * 0.785398;
        let s = straight(src(uv + vec2<f32>(cos(a), sin(a)) * px)).rgb;
        let l = dot(s, vec3<f32>(0.2126, 0.7152, 0.0722));
        h += s * smoothstep(0.65, 1.0, l);
    }
    h /= 8.0;
    let red_glow = h * vec3<f32>(1.0, 0.28, 0.08) * param(0u) * 0.9;
    return premul(vec4<f32>(clamp(c.rgb + red_glow, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
