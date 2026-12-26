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
// Upper left. Tile coordinates grow downwards.
const TOWARDS_LIGHT: vec2<f32> = vec2<f32>(-0.45, -0.89);

// Two random values per lattice cell. Integer arithmetic: a float hash can
// round differently on either side of a cell border and leave visible seams.
fn jitter(p: vec2<f32>) -> vec2<f32> {
    var v = bitcast<vec2<u32>>(vec2<i32>(floor(p)));
    v = v * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2(16u);
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2(16u);
    return vec2<f32>(v >> vec2(8u)) / 16777216.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(jitter(i).x, jitter(i + vec2(1.0, 0.0)).x, u.x),
               mix(jitter(i + vec2(0.0, 1.0)).x, jitter(i + vec2(1.0, 1.0)).x, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return noise(p) * 0.57 + noise(p * 2.13 + 17.3) * 0.29 + noise(p * 4.31 + 41.7) * 0.14;
}

// Gradient noise around 0.5. Unlike value noise it has no plateaus along the
// lattice, so thresholds give natural outlines.
fn slope_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = dot(jitter(i) - 0.5, f);
    let b = dot(jitter(i + vec2(1.0, 0.0)) - 0.5, f - vec2(1.0, 0.0));
    let c = dot(jitter(i + vec2(0.0, 1.0)) - 0.5, f - vec2(0.0, 1.0));
    let d = dot(jitter(i + vec2(1.0, 1.0)) - 0.5, f - vec2(1.0, 1.0));
    return 0.5 + 1.3 * mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Each octave is rotated against the previous one.
fn landscape(p: vec2<f32>) -> f32 {
    let turn = mat2x2<f32>(1.63, 1.22, -1.22, 1.63);
    let q = turn * p + 7.7;
    let r = turn * q + 3.1;
    return slope_noise(p) * 0.66 + slope_noise(q) * 0.23 + slope_noise(r) * 0.11;
}

// Sand-like grain from 0 to 1. Rounded instead of square, with a finer octave
// that appears only when a pixel can show it.
fn grain(p: vec2<f32>, pixel: f32) -> f32 {
    let near = 1.0 - smoothstep(0.004, 0.012, pixel);
    return mix(noise(p), 0.5 * noise(p * 1.3) + 0.5 * noise(p * 3.7 + 13.0), near);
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

// One layer of chiselled stone. x: brightness of the facet and its bevel,
// y: crack darkness, z: random value per block.
fn blocks(p: vec2<f32>, bevel: f32, pixel: f32) -> vec3<f32> {
    let cell = mineral(p);
    let gap = sqrt(cell.y) - sqrt(cell.x);
    let id = jitter(floor(p - cell.zw + 0.5) + 3.7);
    let near = 1.0 - smoothstep(0.0, bevel, gap);
    let side = dot(cell.zw, TOWARDS_LIGHT) / max(sqrt(cell.x), 0.05);
    let tilt = dot(cell.zw, (id - 0.5) * 1.5);
    let crack = 1.0 - smoothstep(0.012, 0.05 + pixel * 1.5, gap);
    return vec3(1.0 + 0.40 * side * near + tilt * 0.62 + (id.y - 0.5) * 0.26, crack, id.x);
}

// Moving light network, used on sunlit ledges.
fn caustic(p: vec2<f32>, t: f32) -> f32 {
    let q = p + 0.35 * vec2(sin(p.y * 1.7 + t * 0.6), cos(p.x * 1.5 - t * 0.5));
    let c = mineral(q * 0.8 + vec2(t * 0.05, 0.0));
    return 1.0 - smoothstep(0.0, 0.16, c.y - c.x);
}

// Distant cliffs: x is coverage, y a lit upper edge.
fn cliffs(p: vec2<f32>, level: f32, soft: f32) -> vec2<f32> {
    let shape = landscape(p);
    let above = landscape(p - vec2(0.0, 0.07));
    let cover = smoothstep(level, level + soft, shape);
    return vec2(cover, cover * clamp((shape - above) * 9.0, 0.0, 1.0));
}

// Suspended motes on a drifting jittered lattice.
fn motes(p: vec2<f32>, pixel: f32, t: f32) -> f32 {
    let q = p + vec2(0.10 * sin(t * 0.23 + p.y * 0.7), -0.035 * t);
    let id = floor(q);
    let r = jitter(id);
    let d = length(fract(q) - 0.15 - 0.7 * r);
    let size = 0.012 + 0.022 * r.y;
    let blink = 0.55 + 0.45 * sin(t * (0.5 + r.x) + r.y * 40.0);
    return (1.0 - smoothstep(size, size + pixel * 1.5 + 0.015, d)) * blink * step(0.42, r.x);
}

fn water(p: vec2<f32>, world: vec2<f32>, pixel: f32, light: vec4<f32>) -> vec4<f32> {
    let t = globals.time;
    // Small waves only matter where the kernel touches air.
    let wave = 0.10 * sin(p.x * 1.3 + t * 1.1) + 0.05 * sin(p.x * 3.1 - t * 1.7);
    let edge = contour(vec2(p.x, p.y + wave), WATER);
    let surface = 0.5 - edge.air;
    let coverage = smoothstep(-pixel, pixel, surface);
    let size = vec2<f32>(textureDimensions(tile_map));
    let map = textureSampleLevel(tint_map, map_sampler, p / size, 0.0);
    let tint = map.rgb;

    // Three ranges of cliffs recede behind the water and drift with the camera.
    let eye = view.world_position.xy * vec2(1.0, -1.0);
    let far = cliffs((p - eye * 0.020) * vec2(0.055, 0.045) + 3.0, 0.49, 0.06);
    let mid = cliffs((p - eye * 0.013) * vec2(0.080, 0.062) + 37.0, 0.53, 0.03);
    let near = cliffs((p - eye * 0.006) * vec2(0.115, 0.090) + 71.0, 0.57, 0.018);
    // Haze towards the open sky keeps distant ranges pale in bright water.
    var color = tint * (1.10 + 0.22 * light.a);
    color = mix(color, tint * 0.76, far.x * 0.85);
    color += tint * 0.16 * far.y;
    color = mix(color, tint * 0.54, mid.x * 0.85);
    color += tint * 0.20 * mid.y;
    let grit = fbm(p * 1.4 - eye * 0.01) - 0.5;
    color = mix(color, tint * (0.36 + 0.18 * grit), near.x * 0.70);
    color += tint * 0.26 * near.y;

    // Broad shafts stay in world space as the camera moves.
    let q = world * 0.013;
    let lane = q.x - q.y*0.38 + 0.08*sin(q.y + 0.45*t);
    let rays = 0.5+0.5*sin(lane*2.7+0.24*t + 1.3*sin(lane*1.1-0.13*t));
    let silk = 0.5+0.5*sin(lane*7.9-0.31*t + sin(q.y*2.0+0.3*t));
    let gleam = (rays*rays + 0.35*silk*rays) * light.a * light.a;
    color = color * light.rgb * 1.25 + (tint * 0.55 + vec3(0.01, 0.03, 0.035)) * gleam;

    // Marine snow in two depths. Fade it before the lattice aliases.
    let close = 1.0 - smoothstep(0.05, 0.14, pixel);
    if (close > 0.0) {
        let snow = motes(p * 0.9, pixel, t) * 0.55 + motes(p * 1.7 + 19.0, pixel * 1.7, t * 1.3) * 0.35;
        color += (tint * 0.8 + 0.10) * (light.rgb * 0.6 + 0.25) * snow * close;
    }

    // Contact shade next to rock and a bright line where water meets air.
    color *= 1.0 - 0.58 * smoothstep(0.0, SHORE, edge.solid);
    let foam = 1.0 - smoothstep(0.0, 0.10 + pixel, surface);
    color += vec3(0.42, 0.58, 0.62) * foam * light.rgb;
    return vec4(color, coverage);
}

// Surface of each material. rgb is reflectance, a is light it emits itself.
fn rock(p: vec2<f32>, base: vec3<f32>, pixel: f32) -> vec4<f32> {
    let bend = vec2(noise(p * 0.45), noise(p * 0.45 + 9.0)) * 0.9;
    let big = blocks((p + bend) * vec2(0.62, 0.95), 0.22, pixel * 0.7);
    let small = blocks((p + bend * 0.6) * vec2(1.7, 2.5) + 13.0, 0.30, pixel * 2.0);
    // Broken zones alternate with massive ones.
    let broken = smoothstep(0.40, 0.66, noise(p * 0.33 + 21.0));
    // Sediment beds, gently folded.
    let bed = p.y * 0.55 + 1.6 * noise(p * vec2(0.10, 0.16) + 4.0);
    let layer = jitter(vec2(floor(bed), 5.0));
    let line = 1.0 - smoothstep(0.0, 0.07 + pixel, min(fract(bed), 1.0 - fract(bed)));
    var c = base * mix(vec3(0.84, 0.92, 1.05), vec3(1.16, 1.03, 0.88), layer.x) * (0.88 + 0.24 * layer.y);
    // Jointed blocks grade into massive, bedded rock.
    let jointed = smoothstep(0.34, 0.62, slope_noise(p * 0.21 + 50.0) + 0.10 * broken);
    c *= mix(1.0, big.x, 0.30 + 0.70 * jointed) * mix(1.0, small.x, 0.35 + 0.65 * broken);
    // Cracks open and close along their length.
    let open = smoothstep(0.30, 0.65, noise(p * 1.1 + 80.0));
    c *= 1.0 - (0.10 + 0.50 * open) * (0.15 + 0.85 * jointed) * big.y;
    c *= 1.0 - 0.34 * small.y * broken - (0.12 + 0.26 * (1.0 - jointed)) * line;
    c *= 0.82 + 0.36 * fbm(p * 2.6);
    // Occasional mineral flecks.
    let fleck = jitter(floor(p * 21.0));
    c += base * 1.3 * step(0.988, fleck.x) * fleck.y
       * (1.0 - smoothstep(0.24, 0.46, length(fract(p * 21.0) - 0.5)));
    return vec4(c, 0.0);
}

fn sediment(p: vec2<f32>, base: vec3<f32>, pixel: f32) -> vec4<f32> {
    let fold = 1.3 * noise(p * vec2(0.16, 0.22)) + 0.22 * noise(p * vec2(0.9, 1.3));
    let bed = p.y * 1.25 + fold * 2.2;
    let layer = jitter(vec2(floor(bed), 2.0));
    let f = fract(bed);
    var c = base * (0.90 + 0.17 * layer.x) * (0.93 + 0.13 * f);
    let fine = 0.5 + 0.5 * sin(bed * 25.0 + 2.0 * noise(p * 2.0));
    c *= 0.965 + 0.07 * fine * (1.0 - smoothstep(0.02, 0.07, pixel));
    // Embedded pebbles and shell fragments, denser in some beds.
    let q = p * vec2(2.1, 2.6) + 31.0;
    let cell = mineral(q);
    let id = jitter(floor(q - cell.zw + 0.5) + 7.1);
    let radius = 0.10 + 0.16 * id.y;
    let there = step(0.93 - 0.32 * layer.y * layer.y, id.x);
    let r = length(cell.zw * vec2(0.85, 1.15));
    let inside = (1.0 - smoothstep(radius - 0.02 - pixel * 2.0, radius + 0.01, r)) * there;
    let ball = 1.0 + 1.5 * dot(cell.zw, TOWARDS_LIGHT);
    let hue = mix(vec3(0.62, 0.60, 0.60), vec3(1.18, 1.06, 0.94), id.y);
    let under = (1.0 - smoothstep(radius, radius + 0.10, length(cell.zw - vec2(0.02, 0.05)))) * there;
    c *= 1.0 - 0.30 * under;
    c = mix(c, base * hue * ball, inside);
    c *= 0.93 + 0.14 * grain(p * 30.0, pixel);
    return vec4(c, 0.0);
}

fn reef(p: vec2<f32>, pixel: f32, inside: f32) -> vec4<f32> {
    // Colonies of different species share the reef.
    let q = p * 0.55 + 0.35 * vec2(noise(p * 0.8), noise(p * 0.8 + 31.0));
    let colony = mineral(q);
    let id = jitter(floor(q - colony.zw + 0.5) + 11.0);
    let gap = sqrt(colony.y) - sqrt(colony.x);
    // Neighbouring colonies are mostly kin, with a few strangers.
    let kin = clamp(slope_noise(p * 0.10 + 5.0) * 1.5 - 0.25 + (id.x - 0.5) * 0.34, 0.0, 1.0);
    var hue = mix(vec3(0.46, 0.15, 0.36), vec3(0.62, 0.17, 0.19), smoothstep(0.22, 0.38, kin));
    hue = mix(hue, vec3(0.70, 0.30, 0.15), smoothstep(0.50, 0.64, kin));
    hue = mix(hue, vec3(0.62, 0.48, 0.25), smoothstep(0.76, 0.86, kin));
    hue *= 0.86 + 0.28 * id.y;
    // Only the outer colonies live. Below lies their old limestone.
    let old = smoothstep(1.2, 3.6, inside + 1.6 * (noise(p * 0.7) - 0.5));
    hue = mix(hue, vec3(0.30, 0.265, 0.235) * (0.85 + 0.3 * id.x), old * 0.88);
    let dome = 1.0 + 0.55 * dot(colony.zw, TOWARDS_LIGHT);
    var c = hue * dome;
    if (id.y > 0.45) {
        // Brain coral: meandering ridges.
        let w = p * 2.4 + 1.5 * vec2(noise(p * 1.7), noise(p * 1.7 + 50.0));
        let maze = noise(w * 2.0) + 0.5 * noise(w * 4.0 + 9.0);
        let ridge = abs(fract(maze * 3.4) - 0.5) * 2.0;
        c *= 0.62 + 0.62 * smoothstep(0.12, 0.8, ridge);
    } else {
        // Star coral: ringed polyps.
        let polyp = mineral(p * 3.6);
        let r = sqrt(polyp.x);
        let ring = smoothstep(0.10, 0.22, r) * (1.0 - smoothstep(0.26, 0.46, r));
        c *= 0.66 + 0.75 * ring;
        c = mix(c, hue * 0.30, 1.0 - smoothstep(0.05, 0.13, r));
    }
    c *= mix(0.42, 0.66, old) + mix(0.58, 0.34, old) * smoothstep(0.0, 0.16, gap);
    return vec4(c, 0.0);
}

fn lava(p: vec2<f32>, pixel: f32, t: f32) -> vec4<f32> {
    let flow = vec2(noise(p * 0.7 + vec2(t * 0.05, 0.0)), noise(p * 0.7 + vec2(8.0, -t * 0.04)));
    let plate = mineral(p * 1.25 + flow * 0.9);
    let gap = sqrt(plate.y) - sqrt(plate.x);
    let pulse = 0.72 + 0.28 * sin(t * 0.8 + 6.0 * noise(p * 0.5));
    let heat = (1.0 - smoothstep(0.0, 0.30, gap)) * pulse + 0.35 * smoothstep(0.62, 0.85, fbm(p * 1.1 - flow));
    let crust = vec3(0.075, 0.035, 0.032) * (0.7 + 0.8 * fbm(p * 4.0)) * (1.0 + 0.9 * dot(plate.zw, TOWARDS_LIGHT));
    let hot = mix(vec3(0.85, 0.09, 0.01), vec3(1.7, 0.95, 0.22), smoothstep(0.55, 1.0, heat));
    return vec4(mix(crust, hot, smoothstep(0.12, 0.62, heat)), smoothstep(0.05, 0.5, heat));
}

fn crystal(p: vec2<f32>, base: vec3<f32>, pixel: f32, glow: f32, t: f32) -> vec4<f32> {
    // Leaning prisms: stretch the lattice along two directions.
    let lean = vec2(p.x * 1.55 + p.y * 0.55, p.y * 0.72 - p.x * 0.18);
    let q = lean + 0.30 * noise(p * 0.8);
    let big = blocks(q, 0.34, pixel);
    let cell = mineral(q);
    let gap = sqrt(cell.y) - sqrt(cell.x);
    let shards = blocks(q * 2.3 + 5.0, 0.4, pixel * 2.0);
    let facet = step(0.0, cell.z + (big.z - 0.5) * 0.3);
    var c = base * big.x * mix(0.78, 1.16, facet) * mix(1.0, shards.x, 0.45);
    // Thin bright arris on each prism.
    let arris = (1.0 - smoothstep(0.03, 0.09 + pixel, gap)) * smoothstep(0.0, 0.03, gap);
    c += (base + 0.12) * arris * 0.55;
    let core = exp(-7.0 * cell.x) * (0.75 + 0.25 * sin(t * 0.7 + big.z * 20.0));
    c += base * core * glow * 2.6 * smoothstep(0.35, 0.9, big.z);
    return vec4(c, glow * (0.25 + 0.75 * core));
}

fn ooze(p: vec2<f32>, base: vec3<f32>, pixel: f32, t: f32) -> vec4<f32> {
    let q = p * 1.5 + 0.5 * vec2(noise(p + t * 0.06), noise(p + 30.0 - t * 0.05));
    let cell = mineral(q);
    let id = jitter(floor(q - cell.zw + 0.5) + 2.0);
    let r = sqrt(cell.x);
    let size = 0.16 + 0.24 * id.x;
    let rim = smoothstep(size - 0.09, size, r) * (1.0 - smoothstep(size, size + 0.04 + pixel, r));
    let shine = 1.0 - smoothstep(0.0, 0.07, length(cell.zw - TOWARDS_LIGHT * size * 0.55));
    var c = base * (0.62 + 0.55 * fbm(p * 0.9));
    c *= 1.0 + 0.55 * rim;
    c += base * shine * 0.9;
    return vec4(c, 0.05);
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
    // Implicit derivatives must be taken before any branch.
    let tex = textureSample(color_texture, color_sampler, raw * 0.125 + f32(own) * 0.37).rgb;
    let mean = textureSampleBias(color_texture, color_sampler, raw * 0.125, 9.0).rgb;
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

    // Tiles between this point and open water.
    let inside = textureSampleLevel(tint_map, map_sampler, raw / size, 0.0).a * 15.9;
    // The base texture only contributes grain; its average sets the hue.
    let grain = clamp(tex / max(mean, vec3(0.02)), vec3(0.6), vec3(1.5));
    let stone = mean * material.color.rgb;
    var surface = vec4(stone, 0.0);
    let detail = 1.0 - smoothstep(0.10, 0.34, pixel);
    if (detail > 0.0) {
        switch style {
            case 1u: { surface = reef(raw, pixel, inside); }
            case 2u: { surface = sediment(raw, stone, pixel); }
            case 3u: { surface = lava(raw, pixel, t); }
            case 4u: { surface = crystal(raw, vec3(0.022, 0.13, 0.165), pixel, 1.0, t); }
            case 5u: { surface = crystal(raw, stone * vec3(0.78, 0.92, 1.0), pixel, 0.12, t); }
            case 6u: { surface = ooze(raw, stone, pixel, t); }
            default: { surface = rock(raw, stone, pixel); }
        }
    }
    var flat_color = stone;
    if (style == 1u) { flat_color = vec3(0.52, 0.22, 0.18); }
    if (style == 3u) { flat_color = vec3(0.75, 0.20, 0.03); }
    if (style == 4u) { flat_color = vec3(0.04, 0.24, 0.29); }
    var base = mix(flat_color, surface.rgb, detail);
    if (style != 3u) {
        base *= mix(vec3(1.0), grain, 0.45);
        base *= 0.86 + 0.28 * noise(raw * 0.21 + 5.0);
    }

    // Shape the outcrop: lit ledges face up, undersides fall into shade.
    let normal = edge.slope / max(length(edge.slope), 0.001);
    let crust = 1.0 - smoothstep(0.0, 0.42, shore);
    let facing = dot(normal, -TOWARDS_LIGHT) * crust;
    base *= 1.0 + 0.50 * max(facing, 0.0) - 0.55 * max(-facing, 0.0) - 0.08 * crust;
    // A thin dark joint separates touching materials.
    base *= 1.0 - 0.38 * (1.0 - smoothstep(0.0, 0.20, abs(ragged))) * smoothstep(0.1, 0.4, shore);

    // Growth on upward ledges: algal turf in sunlight, pale silt in the dark.
    let ledge = smoothstep(0.25, 0.75, normal.y);
    if (style != 3u && ledge > 0.0) {
        let tuft = noise(vec2(raw.x * 9.0, raw.y * 2.0)) * 0.6 + noise(vec2(raw.x * 23.0, raw.y * 3.0)) * 0.4;
        let patches = smoothstep(0.32, 0.62, noise(raw * 0.55 + 60.0));
        let sunny = smoothstep(0.03, 0.25, light.a);
        let thick = (0.07 + 0.24 * tuft) * mix(0.45, 1.0, patches);
        let cover = (1.0 - smoothstep(thick - 0.02 - pixel, thick, shore)) * ledge;
        let turf = mix(vec3(0.05, 0.16, 0.07), vec3(0.22, 0.40, 0.11), 1.0 - shore / max(thick, 0.01))
                 * (0.75 + 0.6 * tuft);
        let silt = mix(stone, vec3(0.24, 0.27, 0.30), 0.55) * (0.95 + 0.3 * tuft);
        var film = mix(silt, turf, sunny);
        if (style == 2u) { film = mix(stone * 1.22, film, 0.75 * patches * sunny); }
        if (style == 1u) { film = mix(base * 1.25, film, 0.25 * patches); }
        base = mix(base, film, cover * 0.92);
        surface.a *= 1.0 - cover;
    }

    // Rock deep inside a mass recedes, so open water stays the focus.
    let buried = smoothstep(1.0, 7.0, inside);
    let grey = dot(base, vec3(0.30, 0.55, 0.15));
    base = mix(base, mix(base, vec3(grey) * vec3(0.86, 0.95, 1.12), 0.35) * 0.50, buried);

    var lit = base * light.rgb * 1.35;
    let up = max(normal.y, 0.0) * crust;
    if (light.a > 0.02 && up > 0.0) {
        lit += base * caustic(raw, t) * up * light.a * light.a * 0.9;
    }
    // Crisp rim where a ledge catches the light.
    let rim = (1.0 - smoothstep(0.0, 0.035 + pixel * 1.2, shore)) * max(facing, 0.0);
    lit += (base * 0.9 + 0.03) * light.rgb * rim;
    lit = mix(lit, surface.rgb * 1.25, material.info.z * mix(1.0, surface.a, detail));
    return vec4(lit, alpha);
}
