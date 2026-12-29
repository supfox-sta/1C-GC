// xy = pixel scale, zw = upper-left origin in normalized device coordinates.
@group(0) @binding(0) var<uniform> viewport: vec4<f32>;

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vertex(@location(0) pixel: vec2<f32>, @location(1) color: vec4<f32>) -> VertexOutput {
    let ndc = pixel * viewport.xy + viewport.zw;
    return VertexOutput(vec4<f32>(ndc, 0.0, 1.0), color);
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}
