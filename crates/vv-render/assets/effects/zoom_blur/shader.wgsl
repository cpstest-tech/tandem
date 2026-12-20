fn effect(uv: vec2<f32>) -> vec4<f32> {
    let center = vec2<f32>(param(1u), param(2u));
    let reach = max(param(0u), 0.0) * 0.5;
    if (reach <= 0.0001) { return src(uv); }
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 24; i = i + 1) {
        let k = f32(i) / 23.0;
        sum = sum + src(center + (uv - center) * (1.0 - reach * k));
    }
    return sum / 24.0;
}
