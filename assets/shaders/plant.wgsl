// Vertex-coloured plant parts lit by the shared terrain light map.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput

// World width, world height, self-illumination, unused.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var light_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var light_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
#ifdef VERTEX_COLORS
    let base = in.color;
#else
    let base = vec4(1.0);
#endif
    let uv = vec2(0.5 + in.world_position.x / info.x, 0.5 - in.world_position.y / info.y);
    let encoded = textureSample(light_map, light_sampler, uv).rgb;
    let light = encoded * encoded * 2.0;
    // Keep in step with display_tint in lighting.rs.
    let tint = min(mix(light * 1.2, vec3(1.0), 0.22), vec3(1.35));
    return vec4(base.rgb * mix(tint, vec3(1.0), info.z), base.a);
}
