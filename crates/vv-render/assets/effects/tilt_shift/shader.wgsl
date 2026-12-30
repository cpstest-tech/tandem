fn effect(uv: vec2<f32>) -> vec4<f32> {
    let dist = smoothstep(0.08, 0.42, abs(uv.y - param(0u))) * param(1u);
    let px = dist * 8.0 / fx_size();
    var acc = vec4<f32>(0.0);
    acc += src(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv + vec2<f32>(px.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv - vec2<f32>(px.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv + vec2<f32>(0.0, px.y), vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv - vec2<f32>(0.0, px.y), vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv + px, vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv - px, vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv + vec2<f32>(px.x, -px.y), vec2<f32>(0.0), vec2<f32>(1.0)));
    acc += src(clamp(uv + vec2<f32>(-px.x, px.y), vec2<f32>(0.0), vec2<f32>(1.0)));
    return acc / 9.0;
}
