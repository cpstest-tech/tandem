fn effect(uv: vec2<f32>) -> vec4<f32> {
    let p = fx_progress();
    if (p <= 0.0) { return src(uv); }
    if (p >= 1.0) { return dst(uv); }
    let off = sin(p * 3.14159265) * 0.05;
    let edge = p * 1.12 - 0.06;
    let mr = smoothstep(edge - 0.03, edge + 0.03, uv.x - off);
    let mg = smoothstep(edge - 0.03, edge + 0.03, uv.x);
    let mb = smoothstep(edge - 0.03, edge + 0.03, uv.x + off);
    let a = src(uv);
    let b = dst(uv);
    return vec4<f32>(
        mix(b.r, a.r, mr),
        mix(b.g, a.g, mg),
        mix(b.b, a.b, mb),
        mix(b.a, a.a, mg)
    );
}
