fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let env = sin(p * 3.14159265);
    let base = select(dst(uv), src(uv), p < 0.5);
    let bar = smoothstep(0.0, 0.52, env);
    let closed = abs(uv.y - 0.5) * 2.0 > (1.0 - bar);
    let flash = pow(env, 4.0) * 0.55;
    if (closed) { return vec4<f32>(vec3<f32>(0.02), 1.0); }
    return clamp(base + vec4<f32>(vec3<f32>(flash), 0.0), vec4<f32>(0.0), vec4<f32>(1.0));
}
