fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let env = 1.0 - p;
    let s = 1.0 + env * env * 0.6;
    let d = (uv - 0.5) * env * 0.08;
    var acc = vec4<f32>(0.0);
    for (var i = 0; i < 6; i++) {
        let t = f32(i) / 5.0;
        let q = clamp((uv - d * t - 0.5) / s + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        acc += src(q);
    }
    return (acc / 6.0) * smoothstep(0.0, 0.4, p);
}
