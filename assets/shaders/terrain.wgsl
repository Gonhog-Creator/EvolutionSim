// Terrain drawn from shared world maps. UVs are tile coordinates. Each mesh
// covers its tiles plus a one-tile margin and trims itself to a smooth contour.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::{globals, view}

struct TerrainMaterial {
    color: vec4<f32>,
    // kind id (0 = water), relief style, self-illumination, unused
    info: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> material: TerrainMaterial;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var color_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var color_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(3) var tile_map: texture_2d<u32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(4) var tint_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(5) var map_sampler: sampler;
@group(#{MATERIAL_BIND_GROUP}) @binding(6) var light_map: texture_2d<f32>;

const WATER: u32 = 0u;
const AIR: u32 = 255u;
// Slightly favour solids so that isolated tiles stay visible.
const SHORE: f32 = 0.46;

fn jitter(p: vec2<f32>) -> vec2<f32> {
    var v = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    v += vec3(dot(v, v.yzx + vec3(33.33)));
    return fract((v.xx + v.yz) * v.zy);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(jitter(i).x, jitter(i + vec2(1.0, 0.0)).x, u.x),
               mix(jitter(i + vec2(0.0, 1.0)).x, jitter(i + vec2(1.0, 1.0)).x, u.x), u.y);
}

// Squared distances to the two nearest mineral nuclei and offset to the first.
fn mineral(p: vec2<f32>) -> vec4<f32> {
    var result = vec4(5.0);
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let n = vec2<f32>(f32(x), f32(y));
            let d = fract(p) - n - (0.16 + 0.68 * jitter(floor(p) + n));
            let r = dot(d,d);
            if (r < result.x) {
                result = vec4(r, result.x, d);
            } else {
                result.y = min(result.y, r);
            }
        }
    }
    return result;
}

struct Contour {
    // Smoothed coverage of all solids and magma, and its gradient.
    solid: f32,
    slope: vec2<f32>,
    air: f32,
    // Coverage of this material minus the strongest competing material.
    margin: f32,
};

// Quadratic B-spline over the 3x3 neighbourhood. Straight edges stay on the
// tile boundary; steps and corners become curves.
fn contour(p: vec2<f32>, own: u32) -> Contour {
    let size = vec2<i32>(textureDimensions(tile_map));
    let cell = vec2<i32>(floor(p));
    let f = fract(p) - 0.5;
    let wx = vec3(0.5*(0.5-f.x)*(0.5-f.x), 0.75-f.x*f.x, 0.5*(0.5+f.x)*(0.5+f.x));
    let wy = vec3(0.5*(0.5-f.y)*(0.5-f.y), 0.75-f.y*f.y, 0.5*(0.5+f.y)*(0.5+f.y));
    let dx = vec3(f.x-0.5, -2.0*f.x, f.x+0.5);
    let dy = vec3(f.y-0.5, -2.0*f.y, f.y+0.5);
    var ids: array<u32, 9>;
    var weights: array<f32, 9>;
    var out = Contour(0.0, vec2(0.0), 0.0, 0.0);
    var mine = 0.0;
    for (var i = 0; i < 9; i++) {
        let o = vec2(i % 3, i / 3);
        let id = textureLoad(tile_map, clamp(cell + o - 1, vec2(0), size - 1), 0).r;
        let weight = wx[o.x] * wy[o.y];
        ids[i] = id;
        weights[i] = weight;
        if (id == AIR) {
            out.air += weight;
        } else if (id != WATER) {
            out.solid += weight;
            out.slope += vec2(dx[o.x] * wy[o.y], wx[o.x] * dy[o.y]);
        }
        if (id == own) { mine += weight; }
    }
    var rival = 0.0;
    for (var i = 0; i < 9; i++) {
        if (ids[i] == own || ids[i] == WATER || ids[i] == AIR) { continue; }
        var total = 0.0;
        for (var j = 0; j < 9; j++) {
            if (ids[j] == ids[i]) { total += weights[j]; }
        }
        rival = max(rival, total);
    }
    out.margin = mine - rival;
    return out;
}

// Moving light network, used on sunlit ledges.
fn caustic(p: vec2<f32>, t: f32) -> f32 {
    let q = p + 0.35 * vec2(sin(p.y * 1.7 + t * 0.6), cos(p.x * 1.5 - t * 0.5));
    let c = mineral(q * 0.8 + vec2(t * 0.05, 0.0));
    return 1.0 - smoothstep(0.0, 0.16, c.y - c.x);
}

fn water(p: vec2<f32>, world: vec2<f32>, pixel: f32, light: vec4<f32>) -> vec4<f32> {
    let t = globals.time;
    // Small waves only matter where the kernel touches air.
    let wave = 0.10 * sin(p.x * 1.3 + t * 1.1) + 0.05 * sin(p.x * 3.1 - t * 1.7);
    let edge = contour(vec2(p.x, p.y + wave), WATER);
    let surface = 0.5 - edge.air;
    let coverage = smoothstep(-pixel, pixel, surface);
    let size = vec2<f32>(textureDimensions(tile_map));
    let tint = textureSampleLevel(tint_map, map_sampler, p / size, 0.0).rgb;

    // Two distant ridges drift behind the water as the camera moves.
    let far = p - (view.world_position.xy * vec2(1.0, -1.0)) * 0.018;
    let near = p - (view.world_position.xy * vec2(1.0, -1.0)) * 0.009;
    let ridge_a = noise(far * vec2(0.10, 0.07)) * 0.7 + noise(far * 0.31) * 0.3;
    let ridge_b = noise(near * vec2(0.16, 0.12) + 37.0) * 0.7 + noise(near * 0.47) * 0.3;
    var color = tint * (1.08 - 0.17 * smoothstep(0.30, 0.78, ridge_a)
                             - 0.13 * smoothstep(0.34, 0.76, ridge_b));

    // Broad shafts stay in world space as the camera moves.
    let q = world * 0.013;
    let lane = q.x - q.y*0.38 + 0.08*sin(q.y + 0.45*t);
    let rays = 0.5+0.5*sin(lane*2.7+0.24*t + 1.3*sin(lane*1.1-0.13*t));
    let silk = 0.5+0.5*sin(lane*7.9-0.31*t + sin(q.y*2.0+0.3*t));
    let gleam = (rays*rays + 0.25*silk) * light.a * light.a;
    color = color * light.rgb * 1.25 + (tint * 0.55 + vec3(0.01, 0.03, 0.035)) * gleam;

    // Contact shade next to rock and a bright line where water meets air.
    color *= 1.0 - 0.42 * smoothstep(0.04, SHORE, edge.solid);
    let foam = 1.0 - smoothstep(0.0, 0.10 + pixel, surface);
    color += vec3(0.42, 0.58, 0.62) * foam * light.rgb;
    return vec4(color, coverage);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let own = u32(round(material.info.x));
    let style = u32(round(material.info.y));
    let raw = in.uv;
    let pixel = max(fwidth(raw).x, 0.0005);
    let size = vec2<f32>(textureDimensions(tile_map));
    let sampled = textureSampleLevel(light_map, map_sampler, raw / size, 0.0);
    let light = vec4(sampled.rgb * sampled.rgb * 2.0, sampled.a);
    let p = raw;
    // Implicit derivatives must be taken before any branch.
    let tex = textureSample(color_texture, color_sampler, raw * 0.125 + f32(own) * 0.37).rgb;
    if (own == WATER) {
        return water(raw, in.world_position.xy, pixel, light);
    }

    // Warp the outline by a fraction of a tile to break up the lattice.
    let warp = vec2(noise(raw * 0.9 + 11.0), noise(raw * 0.9 + 47.0)) - 0.5
             + 0.35 * (vec2(noise(raw * 3.1), noise(raw * 3.1 + 23.0)) - 0.5);
    let edge = contour(raw + warp * 0.34, own);
    let t = globals.time;
    let shore = edge.solid - SHORE;
    let coverage = smoothstep(-pixel, pixel, shore);
    // Noise only ever extends a material. Neighbours therefore overlap and the
    // upper layer decides the joint, leaving no gap for the backdrop.
    let ragged = edge.margin + noise(raw * 7.0) * 0.16;
    let joint = smoothstep(-2.0 * pixel - 0.03, 0.0, ragged);
    let alpha = coverage * joint;
    if (alpha <= 0.002) { discard; }

    // Quantize the finest relief to keep the facets readable at close zoom.
    var stone = tex * material.color.rgb;
    if (style == 1u) { stone = mix(vec3(0.70,0.19,0.14),stone,0.33); }
    if (style == 4u) { stone = mix(vec3(0.03,0.16,0.18),stone,0.19); }
    if (style == 3u) { stone *= vec3(1.0,0.29,0.12); }
    // Broad mottling hides the repeat of the base texture.
    stone *= 0.84 + 0.32 * noise(raw * 0.21 + 5.0);
    let coarse = floor(p*48.0)/48.0;
    let grain = jitter(floor(p*36.0)).x - 0.5;
    let detail = 1.0 - smoothstep(0.045,0.18,pixel);
    var base = stone;
    if (detail > 0.0) {
        var scale = vec2(1.65, 2.9);
        if (style == 1u || style == 6u) { scale = vec2(4.6); }
        if (style == 2u) { scale = vec2(3.0, 7.0); }
        let cell = mineral(coarse * scale);
        let gap = cell.y-cell.x;
        let seam = 1.0-smoothstep(0.0,0.10+pixel,gap);
        let shade = dot(cell.zw,vec2(0.35,0.55));
        var relief = stone * (1.03 - shade - 0.42*seam);
        if (style == 1u || style == 6u) {
            let pore = 1.0 - smoothstep(0.01,0.09,cell.x);
            relief = stone * (1.15 - shade - 0.65*pore - 0.32*seam);
        } else if (style == 2u) {
            relief = stone * (0.94 - 0.28*shade - 0.12*seam + 0.07*sin(coarse.y*22.0+sin(coarse.x*3.0)));
        } else if (style == 3u) {
            relief = stone * (0.32 - 0.32*shade) + vec3(1.35,0.34,0.018)*seam*(0.86+0.14*sin(t*1.9+p.x*3.0));
        } else if (style == 4u || style == 5u) {
            relief += vec3(0.24,0.42,0.46)*seam;
        }
        base = mix(stone,relief*(1.0 + grain*0.26), detail);
    }

    // Shape the outcrop: lit ledges face up, undersides fall into shade.
    let normal = edge.slope / max(length(edge.slope), 0.001);
    let crust = 1.0 - smoothstep(0.0, 0.42, shore);
    let up = normal.y * crust;
    base *= 1.0 + 0.55 * max(up, 0.0) - 0.45 * max(-up, 0.0) - 0.10 * crust;
    // A thin dark joint separates touching materials.
    base *= 1.0 - 0.30 * (1.0 - smoothstep(0.0, 0.16, abs(ragged))) * smoothstep(0.1, 0.4, shore);
    var lit = base * light.rgb * 1.35;
    if (light.a > 0.02 && up > 0.0) {
        lit += base * caustic(raw, t) * up * light.a * light.a * 0.9;
    }
    lit = mix(lit, base * 1.25, material.info.z);
    return vec4(lit, alpha);
}
