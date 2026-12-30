fn effect(uv: vec2<f32>) -> vec4<f32> {
    let k = param(0u);
    let t = fx_time();
    let band = smoothstep(0.92, 1.0, sin(uv.y * 18.0 - t * 5.0));
    let jitter = (fract(sin(floor(uv.y * 160.0) + t * 30.0) * 43758.5453) - 0.5) * 0.015 * k * band;
    let q = vec2<f32>(clamp(uv.x + jitter, 0.0, 1.0), uv.y);
    let r = src(clamp(q + vec2<f32>(0.004 * k, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).r;
    let g = src(q).g;
    let b = src(clamp(q - vec2<f32>(0.004 * k, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).b;
    let a = src(q).a;
    let scan = 1.0 - 0.14 * k * (0.5 + 0.5 * sin(uv.y * fx_size().y * 1.5));
    let noise = (fract(sin(dot(floor(uv * 240.0) + t * 60.0, vec2<f32>(12.9898, 78.233))) * 43758.5453) - 0.5) * 0.09 * k * band;
    let rgb = clamp(vec3<f32>(r, g, b) * scan + noise * a, vec3<f32>(0.0), vec3<f32>(a));
    return vec4<f32>(rgb, a);
}
