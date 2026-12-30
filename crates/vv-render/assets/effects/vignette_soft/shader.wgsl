fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = src(uv);
    let d = length(uv - 0.5);
    let v = 1.0 - param(0u) * smoothstep(param(1u), 0.95, d);
    return vec4<f32>(c.rgb * max(v, 0.0), c.a);
}
