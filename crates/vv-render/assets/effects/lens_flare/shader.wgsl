fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let t = fx_time();
    let p = vec2<f32>(0.28 + 0.12 * sin(t * 0.5), 0.26);
    let d = length(uv - p);
    let core = exp(-d * 10.0);
    let streak = exp(-abs(uv.y - p.y) * 28.0) * exp(-abs(uv.x - p.x) * 2.2);
    let ghost = exp(-length(uv - (1.0 - p)) * 14.0) * 0.5;
    let flare = (vec3<f32>(1.0, 0.92, 0.78) * core + vec3<f32>(0.5, 0.78, 1.0) * streak + vec3<f32>(0.9, 0.65, 0.3) * ghost) * param(0u);
    return premul(vec4<f32>(clamp(c.rgb + flare, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
