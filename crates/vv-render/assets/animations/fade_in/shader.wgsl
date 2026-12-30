fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let e = p * p * (3.0 - 2.0 * p);
    return src(uv) * e;
}
