fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = uv - 0.5;
    let r = length(p);
    let n = floor(param(0u));
    let seg = 6.2831853 / n;
    var a = atan2(p.y, p.x) + fx_time() * 0.25;
    a = abs((a - floor(a / seg) * seg) - seg * 0.5);
    let q = vec2<f32>(cos(a), sin(a)) * r + 0.5;
    return src(clamp(q, vec2<f32>(0.0), vec2<f32>(1.0)));
}
