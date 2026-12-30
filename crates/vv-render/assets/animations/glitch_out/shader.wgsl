fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let strip = floor(uv.y * 20.0);
    let j = (fract(sin(strip * 91.7 + p * 50.0) * 43758.5453) - 0.5) * 0.25 * p;
    let q = clamp(vec2<f32>(uv.x + j, uv.y), vec2<f32>(0.0), vec2<f32>(1.0));
    let off = 0.025 * p;
    let r = src(clamp(q + vec2<f32>(off, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let c = src(q);
    let b = src(clamp(q - vec2<f32>(off, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    return vec4<f32>(r, c.g, b, c.a) * (1.0 - p * p);
}
