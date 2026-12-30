fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = straight(src(uv));
    let k = param(0u);
    let l = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let bw = vec3<f32>(l);
    let low = 2.0 * c.rgb * bw;
    let high = 1.0 - 2.0 * (1.0 - c.rgb) * (1.0 - bw);
    var rgb = select(high, low, bw < vec3<f32>(0.5));
    rgb = mix(bw, rgb, 0.48);
    rgb = (rgb - 0.5) * 1.18 + 0.5;
    return premul(vec4<f32>(clamp(mix(c.rgb, rgb, k), vec3<f32>(0.0), vec3<f32>(1.0)), c.a));
}
