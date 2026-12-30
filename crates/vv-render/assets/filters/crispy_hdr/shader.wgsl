fn effect(uv: vec2<f32>) -> vec4<f32> {
    let px = 1.0 / fx_size();
    let c = straight(src(uv));
    let blur = (straight(src(uv + vec2<f32>(px.x, 0.0))).rgb
        + straight(src(uv - vec2<f32>(px.x, 0.0))).rgb
        + straight(src(uv + vec2<f32>(0.0, px.y))).rgb
        + straight(src(uv - vec2<f32>(0.0, px.y))).rgb) * 0.25;
    let k = param(0u);
    var rgb = c.rgb + (c.rgb - blur) * 1.1;
    let l = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    rgb = mix(vec3<f32>(l), rgb, 1.18);
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
