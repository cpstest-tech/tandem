fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = src(uv);
    let sz = fx_size();
    let asp = sz.x / max(sz.y, 1.0);
    let d = length((uv - 0.5) * vec2<f32>(asp, 1.0));
    let r = param(0u);
    let m = 1.0 - param(1u) * smoothstep(r * 0.55, r * 1.25, d);
    return vec4<f32>(c.rgb * m, c.a);
}
