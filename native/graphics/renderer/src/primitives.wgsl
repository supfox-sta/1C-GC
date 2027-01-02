// xy = pixel scale, zw = upper-left origin in normalized device coordinates.
struct Projection {
    viewport: vec4<f32>,
    view_projection: mat4x4<f32>,
}
@group(0) @binding(0) var<uniform> projection: Projection;

@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var filtering: sampler;
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vertex(@location(0) pixel: vec2<f32>, @location(1) color: vec4<f32>, @location(2) world: u32, @location(3) uv: vec2<f32>) -> VertexOutput {
    if world != 0u {
        return VertexOutput(projection.view_projection * vec4<f32>(pixel,0.,1.), color, uv);
    }
    let ndc = pixel * projection.viewport.xy + projection.viewport.zw;
    return VertexOutput(vec4<f32>(ndc, 0.0, 1.0), color, uv);
}

@fragment
fn fragment(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color * textureSample(tex, filtering, input.uv);
}
