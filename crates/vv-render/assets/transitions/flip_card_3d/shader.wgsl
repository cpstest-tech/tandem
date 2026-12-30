fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let c = abs(cos(p * 3.14159265));
    let w = max(c, 0.001);
    let qx = (uv.x - 0.5) / w + 0.5;
    if (qx < 0.0 || qx > 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    let persp = 1.0 + (uv.y - 0.5) * 0.12 * (1.0 - c);
    let qy = clamp((uv.y - 0.5) * persp + 0.5, 0.0, 1.0);
    let quv = vec2<f32>(qx, qy);
    let out_c = select(dst(quv), src(quv), p < 0.5);
    return vec4<f32>(out_c.rgb * (0.45 + 0.55 * c), out_c.a);
}
