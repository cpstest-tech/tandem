fn effect(uv: vec2<f32>) -> vec4<f32> {
    let a = radians(param(1u));
    let aspect = fx_size().y / max(fx_size().x, 1.0);
    let d = vec2<f32>(cos(a) * aspect, sin(a)) * param(0u);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 24; i = i + 1) {
        sum = sum + src(uv + d * (f32(i) / 23.0 - 0.5));
    }
    return sum / 24.0;
}
