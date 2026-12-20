// Exposure punch, keyed by the beat pulses: 0 leaves the clip untouched.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = src(uv);
    let k = max(param(0u), 0.0);
    let exposed = c.rgb * exp2(k * 1.5);
    let lit = mix(exposed, vec3<f32>(c.a), clamp(k * param(1u), 0.0, 1.0));
    return vec4<f32>(min(lit, vec3<f32>(c.a)), c.a);
}
