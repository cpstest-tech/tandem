fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p < 0.5) {
        let t = p * 2.0;
        let a = src(uv);
        return mix(a, vec4<f32>(vec3<f32>(1.0), 1.0), t);
    }
    let t = (p - 0.5) * 2.0;
    let b = dst(uv);
    return mix(vec4<f32>(vec3<f32>(1.0), 1.0), b, t);
}
