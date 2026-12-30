fn effect(uv: vec2<f32>) -> vec4<f32> {
    let dvec = uv - 0.5;
    let d = length(dvec);
    let w = sin(d * 32.0 - fx_time() * 6.0) * param(0u) * 0.015;
    let q = uv + normalize(dvec + vec2<f32>(0.0001)) * w;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
