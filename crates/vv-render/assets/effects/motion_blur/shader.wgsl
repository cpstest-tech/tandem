// Each pixel is averaged along the path its point of the layer travels
// while the shutter is open: translation, turn and zoom around the pivot.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let scale = vec2<f32>(max(param(6u), 0.001), 1.0);
    let q = (uv - vec2<f32>(param(0u), param(1u))) * scale;
    let a = param(4u);
    let z = exp(param(5u));
    let turned = vec2<f32>(cos(a) * q.x - sin(a) * q.y, sin(a) * q.x + cos(a) * q.y) * z;
    let moved = turned + vec2<f32>(param(2u), param(3u)) * scale;
    let d = (moved - q) / scale;
    let n = clamp(i32(param(7u)), 2, 32);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < n; i = i + 1) {
        let k = f32(i) / f32(n - 1) - 0.5;
        sum = sum + src(uv + d * k);
    }
    return sum / f32(n);
}
