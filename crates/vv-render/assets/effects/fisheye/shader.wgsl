fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = uv * 2.0 - 1.0;
    let r = length(p);
    let k = param(0u) * 0.65;
    let nr = r * (1.0 - k * 0.35 + k * r * r * 0.55);
    let q = (normalize(p + vec2<f32>(0.0001)) * nr) * 0.5 + 0.5;
    if (any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return src(q);
}
