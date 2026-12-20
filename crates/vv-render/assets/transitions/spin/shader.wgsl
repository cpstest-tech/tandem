// The outgoing clip spins away blurred, the incoming one spins in.
fn spin_mirror(p: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(1.0) - abs(vec2<f32>(1.0) - fract(p * 0.5) * 2.0);
}

fn spin_sample(uv: vec2<f32>, angle: f32, blur: f32, incoming: bool) -> vec4<f32> {
    let aspect = fx_size().x / max(fx_size().y, 1.0);
    let q = (uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 16; i = i + 1) {
        let a = angle + blur * (f32(i) / 15.0 - 0.5);
        let r = vec2<f32>(cos(a) * q.x - sin(a) * q.y, sin(a) * q.x + cos(a) * q.y);
        let p = spin_mirror(r / vec2<f32>(aspect, 1.0) + vec2<f32>(0.5));
        if (incoming) { sum = sum + dst(p); } else { sum = sum + src(p); }
    }
    return sum / 16.0;
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let turn = param(0u) * 6.2831853;
    let e = p * p * (3.0 - 2.0 * p);
    let blur = sin(p * 3.1415927) * turn * 0.25;
    let a = spin_sample(uv, e * turn, blur, false);
    let b = spin_sample(uv, (e - 1.0) * turn, blur, true);
    return mix(a, b, smoothstep(0.4, 0.6, p));
}
