fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let lv = floor(param(0u));
    let q = floor(c.rgb * lv) / max(lv - 1.0, 1.0);
    return premul(vec4<f32>(clamp(q, vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
