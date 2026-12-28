// Plant tissue lit by the shared terrain light map. Vertex colours give the
// inherited hue; UVs select a tissue and a position on it. Meshes without UVs
// keep their plain vertex colours.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

// World width, world height, self-illumination, unused.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var light_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var light_sampler: sampler;

// Tissue ids match Tissue in plants.rs.
// Returns reflectance and, in alpha, the share that glows in ferns and crystals.
fn tissue(id: u32, t: f32, s: f32, fine: f32, base: vec3<f32>) -> vec4<f32> {
    let a = abs(s);
    let dome = sqrt(max(1.0 - s * s, 0.0));
    switch id {
        case 1u: {
            // Kelp blade: raised midrib, slanted veins, thin bright margin.
            let rib = 1.0 - smoothstep(0.05, 0.13, a);
            let groove = smoothstep(0.10, 0.17, a) * (1.0 - smoothstep(0.17, 0.34, a));
            let vein = 0.5 + 0.5 * cos((t * 13.0 - a * 1.5) * 6.2832);
            let corrugation = (vein * vein - 0.35) * 0.34 * smoothstep(0.1, 0.3, a) * (1.0 - fine);
            var c = base * (0.70 + 0.26 * s + 0.26 * dome + corrugation - 0.20 * groove);
            c += base * vec3(0.9, 0.85, 0.5) * rib * (0.62 - 0.4 * t);
            c = mix(c, base * vec3(1.55, 1.40, 0.75), smoothstep(0.80, 0.96, a) * 0.6);
            // Darker, denser tissue near the stem.
            return vec4(c * (0.58 + 0.52 * smoothstep(0.0, 0.4, t)), 0.0);
        }
        case 2u: {
            // Fern frond: luminous rachis and rows of light organs.
            let rib = 1.0 - smoothstep(0.03, 0.20, a);
            let leaflet = 0.5 + 0.5 * cos((t * 8.0 - a * 0.9) * 6.2832);
            var c = base * (0.36 + 0.26 * dome + 0.24 * leaflet * (1.0 - fine) + 0.10 * s);
            let q = vec2(fract(t * 6.0) - 0.5, (a - 0.56) * 1.5);
            let spot = 1.0 - smoothstep(0.10, 0.30, length(q));
            let pulse = 0.78 + 0.22 * sin(globals.time * 1.4 - t * 5.0);
            let light = (rib * 0.55 + spot * 0.95 * (1.0 - fine)) * pulse + 0.40 * t * t;
            c += (base + vec3(0.05, 0.16, 0.18)) * light;
            return vec4(c, clamp(0.25 + light, 0.0, 1.0));
        }
        case 3u: {
            // Mineral tube with growth collars.
            let step_ = fract(t * 4.0);
            let collar = smoothstep(0.72, 0.95, step_);
            var c = base * (0.34 + 0.72 * dome + 0.24 * s);
            c *= 0.86 + 0.30 * collar - 0.34 * (1.0 - smoothstep(0.0, 0.12, step_));
            c += vec3(0.10) * (1.0 - smoothstep(0.0, 0.16, abs(s - 0.38)));
            return vec4(c, 0.0);
        }
        case 4u: {
            // Gill plume: fine barbs either side of a pale vessel.
            let barb = 0.5 + 0.5 * cos((t * 17.0 - a * 1.7) * 6.2832);
            let vessel = 1.0 - smoothstep(0.08, 0.30, a);
            var c = base * (0.60 + 0.42 * dome + 0.18 * s);
            c *= 1.0 - 0.42 * barb * smoothstep(0.15, 0.6, a) * (1.0 - fine);
            c += (base * 0.7 + vec3(0.10, 0.03, 0.03)) * vessel * (0.35 + 0.5 * t);
            return vec4(c * (0.55 + 0.6 * smoothstep(0.0, 0.5, t)), 0.0);
        }
        case 5u: {
            // Crystal: three flat faces and bright arrises.
            var face = 0.62;
            if (s > -0.22) { face = 1.08; }
            if (s > 0.42) { face = 0.80; }
            if (t > 0.68) { face *= 1.18; }
            let arris = max(1.0 - smoothstep(0.0, 0.07, abs(s + 0.22)), 1.0 - smoothstep(0.0, 0.07, abs(s - 0.42)));
            let core = (1.0 - a) * t;
            let c = base * face + (base + 0.12) * (0.55 * arris + 0.45 * core);
            // Light held inside the crystal shows at its heart and edges.
            let held = 0.10 + 0.42 * core + 0.22 * arris;
            return vec4(mix(c, base * 1.6 + 0.08, smoothstep(0.86, 0.97, a) * 0.6), held);
        }
        case 6u: {
            // Fibrous round stem.
            let fibre = 0.5 + 0.5 * sin(s * 9.0 + sin(t * 9.0) * 0.8);
            var c = base * (0.42 + 0.66 * dome + 0.20 * s);
            c *= 0.90 + 0.18 * fibre * (1.0 - fine);
            return vec4(c, 0.15 * dome);
        }
        case 7u: {
            // Holdfast, lit from above.
            return vec4(base * (0.55 + 0.75 * t), 0.0);
        }
        case 8u: {
            // Fruit and floats: glossy sphere.
            let v = t * 2.0 - 1.0;
            let r2 = min(s * s + v * v, 1.0);
            var c = base * (0.62 + 0.62 * (1.0 - r2) + 0.22 * (v - s));
            c += base * 0.55 * smoothstep(0.72, 0.95, r2);
            let shine = 1.0 - smoothstep(0.04, 0.22, length(vec2(s + 0.30, v - 0.34)));
            return vec4(c + vec3(0.62) * shine, 0.35);
        }
        case 9u: {
            // Root: a dull cord that pales towards its tip.
            var c = base * (0.40 + 0.55 * dome + 0.18 * s);
            c *= 0.90 + 0.16 * sin(t * 31.0 + s * 2.0) * (1.0 - fine);
            return vec4(c * (0.75 + 0.5 * t), 0.0);
        }
        default: { return vec4(base, 1.0); }
    }
}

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
    var surface = vec4(base.rgb, 1.0);
#ifdef VERTEX_UVS
    let id = u32(floor(in.uv.x * 0.5 + 0.001));
    // Drop fine detail before it aliases.
    let fine = smoothstep(0.25, 0.75, fwidth(in.uv.y));
    surface = tissue(id, clamp(in.uv.x - f32(id) * 2.0, 0.0, 1.0), in.uv.y, fine, base.rgb);
#endif
    let glow = clamp(info.z * surface.a * 1.7, 0.0, 1.0);
    return vec4(surface.rgb * mix(tint, vec3(1.0 + 0.5 * glow), glow), base.a);
}
