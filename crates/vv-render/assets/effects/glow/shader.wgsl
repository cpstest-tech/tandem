// Bloom: the bright parts, spread over a golden-angle disk, added back.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let base = src(uv);
    let aspect = fx_size().y / max(fx_size().x, 1.0);
    var bloom = vec3<f32>(0.0);
    for (var i = 0; i < 32; i = i + 1) {
        let r = sqrt((f32(i) + 0.5) / 32.0) * param(2u);
        let a = f32(i) * 2.39996;
        let c = src(uv + vec2<f32>(cos(a) * r * aspect, sin(a) * r));
        bloom = bloom + max(c.rgb - vec3<f32>(param(1u) * c.a), vec3<f32>(0.0));
    }
    bloom = bloom / 32.0 * param(0u) * 2.0;
    let rgb = base.rgb + bloom;
    let a = max(base.a, min(max(bloom.r, max(bloom.g, bloom.b)), 1.0));
    return vec4<f32>(min(rgb, vec3<f32>(a)), a);
}
