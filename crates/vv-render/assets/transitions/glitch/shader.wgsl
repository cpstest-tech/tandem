fn gl_hash(n: f32) -> f32 { return fract(sin(n * 127.1) * 43758.5453); }

fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    let strength = sin(p * 3.1415927) * param(0u);
    let step_t = floor(p * 18.0);
    let band = floor(uv.y * 20.0);
    let shift = (gl_hash(band + step_t * 13.0) - 0.5) * 0.25 * strength;
    let split = 0.03 * strength;
    let block = floor(uv * vec2<f32>(12.0, 8.0));
    let pick_b = gl_hash(block.x * 7.0 + block.y * 31.0 + step_t * 0.37) < p;
    let q = vec2<f32>(uv.x + shift, uv.y);
    var r: vec4<f32>;
    var g: vec4<f32>;
    var b: vec4<f32>;
    if (pick_b) {
        r = dst(q + vec2<f32>(split, 0.0));
        g = dst(q);
        b = dst(q - vec2<f32>(split, 0.0));
    } else {
        r = src(q + vec2<f32>(split, 0.0));
        g = src(q);
        b = src(q - vec2<f32>(split, 0.0));
    }
    return vec4<f32>(r.r, g.g, b.b, max(r.a, max(g.a, b.a)));
}
