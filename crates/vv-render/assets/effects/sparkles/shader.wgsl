// Twinkling stars on a hashed grid, drifting up; added over the clip.
fn spark_hash(p: vec2<f32>) -> vec3<f32> {
    let q = vec3<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)), dot(p, vec2<f32>(419.2, 371.9)));
    return fract(sin(q) * 43758.5453);
}

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let base = src(uv);
    let aspect = fx_size().x / max(fx_size().y, 1.0);
    let t = fx_time() * param(2u);
    var light = 0.0;
    for (var layer = 0; layer < 3; layer = layer + 1) {
        let cells = 18.0 + f32(layer) * 14.0;
        let p = vec2<f32>(uv.x * aspect, uv.y + t * param(3u) * (0.6 + 0.3 * f32(layer))) * cells;
        let cell = floor(p);
        let h = spark_hash(cell + f32(layer) * 17.0);
        if (h.z < param(0u)) {
            let star = vec2<f32>(0.2, 0.2) + h.xy * 0.6;
            let d = length(fract(p) - star);
            let twinkle = 0.5 + 0.5 * sin(t * (3.0 + h.x * 5.0) + h.y * 6.2831);
            let r = 0.04 * param(1u);
            let core = 1.0 - smoothstep(0.0, r * 2.5, d);
            let ray_x = 1.0 - smoothstep(0.0, r * 0.6, abs(fract(p).x - star.x));
            let ray_y = 1.0 - smoothstep(0.0, r * 8.0, abs(fract(p).y - star.y));
            light = light + twinkle * (core + 0.6 * ray_x * ray_y);
        }
    }
    let rgb = base.rgb + vec3<f32>(light);
    let a = max(base.a, min(light, 1.0));
    return vec4<f32>(min(rgb, vec3<f32>(a)), a);
}
