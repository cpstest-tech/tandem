fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let soft = param(0u);
    let b = dst(uv);
    let l = dot(straight(b).rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let edge = p * (1.0 + soft * 2.0) - soft;
    let m = smoothstep(l - soft, l + soft, edge);
    return mix(src(uv), b, m);
}
