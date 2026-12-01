// Punches into the outgoing clip with a radial blur, out of the incoming one.
fn zb_sample(uv: vec2<f32>, zoom: f32, blur: f32, incoming: bool) -> vec4<f32> {
    let c = vec2<f32>(0.5);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 20; i = i + 1) {
        let k = 1.0 + zoom + blur * f32(i) / 19.0;
        let q = clamp((uv - c) / k + c, vec2<f32>(0.0), vec2<f32>(1.0));
        if (incoming) { sum = sum + dst(q); } else { sum = sum + src(q); }
    }
    return sum / 20.0;
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let amount = param(0u);
    let blur = sin(p * 3.1415927) * amount;
    let a = zb_sample(uv, p * amount * 2.0, blur, false);
    let b = zb_sample(uv, (1.0 - p) * amount * 2.0, blur, true);
    return mix(a, b, smoothstep(0.45, 0.55, p));
}
