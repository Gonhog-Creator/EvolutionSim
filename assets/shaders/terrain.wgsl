// Terrain material shader for EvolutionSim.
// Multiplies the texture by vertex color (which carries AO and depth gradient)
// and a uniform tint color. The texture alpha is ignored — opacity is
// controlled solely by the material tint (so solid tiles are fully opaque
// even though the source PNGs carry a non-1.0 alpha for legacy reasons).

#import bevy_sprite::mesh2d_vertex_output::VertexOutput

struct TerrainMaterial {
    color: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> material: TerrainMaterial;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var color_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var color_sampler: sampler;

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(color_texture, color_sampler, in.uv);

    // Apply vertex-color AO (darker at boundaries and deep inside solid masses).
    var shaded = tex.rgb;
#ifdef VERTEX_COLORS
    shaded = shaded * in.color.rgb;
#endif

    // Apply material tint. Alpha comes from the material only, not the texture,
    // so solid tiles (material alpha = 1.0) are fully opaque.
    return vec4(shaded * material.color.rgb, material.color.a);
}
