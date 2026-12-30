fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let off = 0.0025 * k;
    let r = straight(src(uv + vec2<f32>(off, 0.0))).r;
    let c = straight(src(uv));
    let b = straight(src(uv - vec2<f32>(off, 0.0))).b;
    var rgb = vec3<f32>(r, c.g, b) * 0.92 + vec3<f32>(0.05, 0.04, 0.06);
    let scan = 1.0 - 0.06 * k * (0.5 + 0.5 * sin(uv.y * fx_size().y * 1.6));
    rgb *= scan;
    let l = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(l), rgb, 0.85);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
