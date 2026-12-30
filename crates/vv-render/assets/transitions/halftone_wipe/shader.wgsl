fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let cells = param(0u);
    let sz = fx_size();
    let grid = vec2<f32>(cells, cells * sz.y / max(sz.x, 1.0));
    let cell = fract(uv * grid) - 0.5;
    let d = length(cell);
    let thresh = clamp(p * 1.45 - uv.x * 0.45, 0.0, 1.0);
    let m = select(0.0, 1.0, d < thresh * 0.72);
    return mix(src(uv), dst(uv), m);
}
