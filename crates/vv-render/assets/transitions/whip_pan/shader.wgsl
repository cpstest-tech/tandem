// A fast pan with heavy motion blur: the incoming clip enters from the side.
fn whip_dir() -> vec2<f32> {
    let d = i32(round(param(0u)));
    if (d == 1) { return vec2<f32>(-1.0, 0.0); }
    if (d == 2) { return vec2<f32>(0.0, 1.0); }
    if (d == 3) { return vec2<f32>(0.0, -1.0); }
    return vec2<f32>(1.0, 0.0);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let dir = whip_dir();
    let e = p * p * (3.0 - 2.0 * p);
    let blur = sin(p * 3.1415927) * 0.35;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 24; i = i + 1) {
        let q = uv + dir * (e + blur * (f32(i) / 23.0 - 0.5));
        let w = fract(q);
        let side = floor(q.x * abs(dir.x) + q.y * abs(dir.y));
        let crossed = (dir.x + dir.y > 0.0 && side >= 1.0) || (dir.x + dir.y < 0.0 && side < 0.0);
        if (crossed) { sum = sum + dst(w); } else { sum = sum + src(w); }
    }
    return sum / 24.0;
}
