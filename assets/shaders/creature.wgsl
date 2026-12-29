// Skin, fins and eyes of jointed animals, lit by the shared terrain light map.
// Mesh layout comes from src/pelt.rs: uv.x = 8 * surface + along, uv.y runs
// across, the normal holds the sideways direction and z / |xy| the pattern.
// Vertex colours are the inherited dark, warm and mirror pigments, not RGB.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

// World width, world height, unused, unused.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var light_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var light_sampler: sampler;

// Same upper-left light as terrain.wgsl, leaning towards the viewer.
const SUN: vec3<f32> = vec3<f32>(-0.34, 0.68, 0.65);

fn hash(p: vec2<i32>) -> f32 {
    var h = u32(p.x) * 747796405u + u32(p.y) * 2891336453u + 277803737u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return f32((h >> 22u) ^ h) / 4294967295.0;
}

fn noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(i), hash(i + vec2(1, 0)), u.x),
        mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), u.x),
        u.y,
    );
}

// Overlapping rows of scales. Returns the distance from each scale's free edge.
fn scales(p: vec2<f32>) -> f32 {
    let row = floor(p.x);
    let q = vec2(p.x - row, fract(p.y + 0.5 * (row - 2.0 * floor(row * 0.5))) - 0.5);
    let arc = q.x - 0.45 + 2.0 * q.y * q.y;
    return select(arc, arc + 1.0, arc < 0.0);
}

// Same mixture as pigment() in components.rs before dark cells are added, in
// linear light.
fn tissue(warm: f32, mirror: f32) -> vec3<f32> {
    let sand = vec3(0.83, 0.65, 0.41);
    let amber = vec3(0.81, 0.133, 0.027);
    let silver = vec3(0.205, 0.587, 0.674);
    return mix(mix(sand, amber, warm * warm), silver, mirror * (1.0 - 0.5 * warm));
}

const INK: vec3<f32> = vec3<f32>(0.020, 0.027, 0.036);

fn body(t: f32, s: f32, side: vec2<f32>, pattern: f32, pigments: vec3<f32>, px: f32) -> vec4<f32> {
    // The tail stump closes in a half circle.
    let stump = clamp(1.0 - t / 0.10, 0.0, 1.0);
    let rim = sqrt(max(1.0 - stump * stump, 0.0));
    let edge = 1.0 - smoothstep(rim - px, rim + px, abs(s));
    let x = clamp(s, -1.0, 1.0);
    let dome = sqrt(max(1.0 - x * x, 0.0));
    // Unroll the flank, so markings compress towards the outline.
    let wrap = asin(x);
    let close = 1.0 - smoothstep(0.10, 0.30, px);

    // Markings: blotches at low pattern values, bands at high ones.
    let warp = noise(vec2(t * 3.0, wrap * 2.0) + pattern * 40.0);
    // More dark cells widen every marking.
    let reach = 0.45 - 0.75 * pigments.x;
    let band = smoothstep(reach, reach + 0.5, sin(t * (9.0 + 9.0 * pattern) + abs(wrap) * 1.4 + warp * 1.8));
    let spot = 0.66 - 0.26 * pigments.x;
    let blotch = smoothstep(spot, spot + 0.10, noise(vec2(t * 7.0, wrap * 2.8) + pattern * 71.0));
    let marks = mix(blotch, band, smoothstep(0.3, 0.6, pattern)) * smoothstep(2.75, 2.35, t);

    // Warm pigment gathers on the flanks and head, pale tissue lies below it.
    let flush = clamp(pigments.y * (0.75 + 0.45 * smoothstep(0.2, 0.7, abs(x))), 0.0, 1.0);
    let base = tissue(flush, pigments.z);
    let pale = mix(base, vec3(0.70, 0.62, 0.46), 0.35);
    var c = mix(base, pale, smoothstep(0.55, 0.95, abs(x)) * 0.55) * (1.0 - 0.60 * pigments.x);
    c = mix(c, INK + base * 0.10, marks * (0.35 + 0.55 * pigments.x));
    c = mix(c, INK + base * 0.16, (0.25 + 0.45 * pigments.x) * (1.0 - smoothstep(0.04, 0.34, abs(x))));

    // Scales shrink towards the tail and stop at the gill cover.
    let scaled = smoothstep(2.38, 2.22, t) * close;
    let lap = scales(vec2(-t * 8.0, wrap * 3.4));
    let relief = (smoothstep(0.0, 0.25, lap) - 0.72) * scaled;
    c *= 1.0 + 0.30 * relief;

    // Gill cover, lateral line and lips.
    let gill = abs(t - 2.30 + 0.16 * x * x);
    c *= 1.0 - 0.55 * (1.0 - smoothstep(0.0, 0.05, gill)) * smoothstep(0.15, 0.45, abs(x));
    let line_ = 1.0 - smoothstep(0.03, 0.09 + px, abs(abs(x) - 0.52));
    c = mix(c, pale * 1.15, line_ * 0.45 * smoothstep(2.25, 2.0, t) * smoothstep(0.1, 0.5, t));
    let lips = smoothstep(2.88, 2.95, t);
    c = mix(c, vec3(0.10, 0.045, 0.05), lips * 0.75 * (1.0 - smoothstep(0.3, 1.0, abs(x)) * 0.4));

    let tilt = side * x + vec2(side.y, -side.x) * relief * 0.14;
    let normal = normalize(vec3(tilt, dome + 0.18));
    let lit = max(dot(normal, SUN), 0.0);
    c *= 0.20 + 0.80 * lit;
    // Light bleeds through thin tissue at the tail and outline.
    c += base * 0.12 * (1.0 - dome) * (0.4 + 0.6 * smoothstep(1.2, 0.0, t));
    let halfway = normalize(SUN + vec3(0.0, 0.0, 1.0));
    let gloss = pow(max(dot(normal, halfway), 0.0), 34.0);
    c += vec3(0.30, 0.34, 0.36) * gloss * (0.75 + 0.5 * relief);
    // Reflecting cells shift from green to violet with the angle of the skin.
    let sheen = 0.5 + 0.5 * cos(6.2832 * (dot(normal.xy, SUN.xy) * 0.9 + t * 0.22 + vec3(0.05, 0.38, 0.62)));
    c += sheen * vec3(0.16, 0.24, 0.26) * pigments.z * lit * (1.0 - 0.7 * marks) * (0.6 + 0.8 * relief + 0.4 * gloss);
    // Cool light from the water above picks out the upper rim.
    c += vec3(0.07, 0.13, 0.16) * smoothstep(0.62, 0.95, abs(x)) * max(normal.y, 0.0);
    // Contact line that separates the animal from busy backgrounds.
    c *= 1.0 - 0.55 * smoothstep(0.86, 1.0, abs(x));
    return vec4(c, edge);
}

fn fin(t: f32, v: f32, side: vec2<f32>, pigments: vec3<f32>, px: f32) -> vec4<f32> {
    // Fins carry most of the warm pigment.
    let base = tissue(sqrt(pigments.y), pigments.z * 0.8) * (1.0 - 0.45 * pigments.x);
    let fine = smoothstep(0.12, 0.35, px);
    // Rays fan out from the root and fork near the tip.
    let ray = 0.5 + 0.5 * cos(v * mix(17.0, 26.0, smoothstep(0.45, 0.9, t)));
    let bone = ray * ray * (1.0 - fine);
    let lead = smoothstep(0.62, 0.92, v);
    // Membrane is scalloped between the rays along its trailing edge.
    let cut = -0.84 - 0.09 * ray;
    let soft = max(px, 0.07);
    let edge = smoothstep(cut - soft, cut + soft, v) * (1.0 - smoothstep(1.0 - soft, 1.0, v));
    var c = mix(base * 0.62, mix(base, vec3(0.85, 0.80, 0.68), 0.45), 0.55 * bone + 0.45 * lead);
    // A darker band and a bright margin.
    c *= 1.0 - (0.15 + 0.60 * pigments.x) * smoothstep(0.42, 0.55, t) * smoothstep(0.80, 0.66, t);
    c = mix(c, mix(base, vec3(1.0, 0.95, 0.82), 0.45), smoothstep(-0.55, -0.80, v) * 0.45);
    c *= 0.72 + 0.34 * max(dot(side, SUN.xy), 0.0) + 0.16 * (1.0 - t);
    let alpha = 0.46 + 0.30 * bone + 0.34 * lead + 0.25 * (1.0 - t);
    return vec4(c, min(alpha, 0.96) * edge);
}

fn eye(p: vec2<f32>, side: vec2<f32>, pigments: vec3<f32>) -> vec4<f32> {
    let base = tissue(pigments.y, pigments.z) * (1.0 - 0.6 * pigments.x);
    let r = length(p);
    let px = fwidth(r);
    let ahead = vec2(side.y, -side.x);
    let world = ahead * p.x + side * p.y;
    // Lid, iris and pupil. The pupil looks slightly ahead.
    var c = base * (0.42 + 0.30 * world.y);
    let iris = length(p - vec2(0.05, 0.0));
    let fibre = 0.80 + 0.20 * sin(atan2(p.y, p.x) * 15.0);
    let gold = mix(vec3(0.95, 0.62, 0.14), 1.0 - base, 0.35) * fibre * (0.55 + 0.65 * iris);
    c = mix(c, vec3(0.02, 0.02, 0.03), 1.0 - smoothstep(0.72 - px, 0.72 + px, r));
    c = mix(c, gold, 1.0 - smoothstep(0.62 - px, 0.62 + px, iris));
    let pupil = length((p - vec2(0.10, 0.0)) * vec2(1.0, 1.15));
    c = mix(c, vec3(0.008, 0.010, 0.016), 1.0 - smoothstep(0.36 - px, 0.36 + px, pupil));
    // Cornea catches the light from above.
    let glint = length(world - vec2(-0.20, 0.26));
    c = mix(c, vec3(0.90, 0.93, 0.94), 1.0 - smoothstep(0.13 - px, 0.13 + px, glint));
    return vec4(c, 1.0 - smoothstep(1.0 - 2.0 * px, 1.0, r));
}

// A clump of cells: clear flesh, a mosaic of cells with their nuclei, a pale
// gut in the middle and a beating fringe. p is 1 at the skin.
fn soft(p: vec2<f32>, side: vec2<f32>, pattern: f32, pigments: vec3<f32>, px: f32) -> vec4<f32> {
    let t = globals.time;
    let seed = dot(pigments, vec3(31.0, 57.0, 83.0)) + pattern * 19.0;
    let turn = atan2(p.y, p.x);
    // An uneven outline of its own, which breathes a little.
    let ring = vec2(cos(turn), sin(turn));
    let lumps = noise(ring * 1.6 + seed) - 0.5;
    let small = noise(ring * 3.4 + seed * 1.7 + 0.15 * t) - 0.5;
    let skin = 0.94 + (0.22 + 0.30 * pattern) * lumps + 0.07 * small;
    let r = length(p) / skin;
    let inside = 1.0 - smoothstep(1.0 - 2.0 * px, 1.0 + px, r);

    // Cells: nearest and second nearest point of a jittered lattice.
    let q = p * (3.0 + 2.6 * fract(seed * 0.37)) + seed;
    var one = 9.0;
    var two = 9.0;
    var near = vec2(0.0);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let id = floor(q) + vec2(f32(i), f32(j));
            let c = id + 0.2 + 0.6 * vec2(hash(vec2<i32>(id)), hash(vec2<i32>(id) + vec2(71, 13)));
            let d = distance(q, c);
            if (d < one) { two = one; one = d; near = id; } else if (d < two) { two = d; }
        }
    }
    let close = 1.0 - smoothstep(0.10, 0.28, px);
    let wall = (1.0 - smoothstep(0.03, 0.16, two - one)) * close;
    let kind = hash(vec2<i32>(near) + vec2(5, 41));

    let base = tissue(pigments.y, pigments.z) * (1.0 - 0.45 * pigments.x);
    let dome = sqrt(max(1.0 - r * r, 0.0));
    let world = side * p.y + vec2(side.y, -side.x) * p.x;
    let normal = normalize(vec3(world, dome + 0.25));
    let lit = 0.45 + 0.55 * max(dot(normal, SUN), 0.0);
    var c = base * (0.55 + 0.5 * kind * close) * lit;
    c = mix(c, mix(base, vec3(1.0), 0.35) * lit, wall * 0.55);
    let nucleus = (1.0 - smoothstep(0.10, 0.17, one)) * close;
    c = mix(c, INK + base * 0.25, nucleus * 0.7);
    // The gut shows through where flesh is thickest.
    let gut = 1.0 - smoothstep(0.18, 0.52, length(p * vec2(1.0, 1.25) - vec2(0.18, 0.0)));
    c = mix(c, vec3(0.62, 0.42, 0.20) * lit, gut * 0.45);
    let halfway = normalize(SUN + vec3(0.0, 0.0, 1.0));
    c += vec3(0.32, 0.38, 0.40) * pow(max(dot(normal, halfway), 0.0), 26.0);
    // Light gathers in the rim of clear flesh.
    c += mix(base, vec3(0.45, 0.80, 0.88), 0.6) * smoothstep(0.62, 0.98, r) * 0.55;
    let flesh = inside * (0.62 + 0.30 * smoothstep(0.55, 1.0, r) + 0.18 * gut);

    // Cilia beat in waves that run around the body.
    let wave = 0.16 * sin(turn * 5.0 - t * 7.0);
    let hair = pow(0.5 + 0.5 * cos((turn + wave * (r - 1.0) * 3.0) * 44.0), 3.0);
    let reach = 0.17 + 0.05 * sin(turn * 5.0 - t * 7.0);
    let out = smoothstep(0.96, 1.0, r) * (1.0 - smoothstep(0.4 * reach, reach, r - 1.0));
    let cilia = out * mix(0.30, hair, 1.0 - smoothstep(0.012, 0.035, px)) * 0.62;
    let pale = mix(base, vec3(0.75, 0.93, 0.95), 0.7);
    let alpha = max(flesh, cilia);
    return vec4(mix(pale, c, inside), min(alpha, 0.96));
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = vec2(0.5 + in.world_position.x / info.x, 0.5 - in.world_position.y / info.y);
    let encoded = textureSample(light_map, light_sampler, uv).rgb;
    let light = encoded * encoded * 2.0;
    // Keep in step with display_tint in lighting.rs.
    let tint = min(mix(light * 1.2, vec3(1.0), 0.22), vec3(1.35));
#ifdef VERTEX_COLORS
    let pigments = in.color.rgb;
#else
    let pigments = vec3(0.5);
#endif
    let id = u32(in.uv.x / 8.0 + 0.001);
    let along = in.uv.x - f32(id) * 8.0;
    let length_ = max(length(in.world_normal.xy), 1e-4);
    let side = in.world_normal.xy / length_;
    let px = max(fwidth(in.uv.y), 0.001);
    // Derivatives must run outside the branches.
    let disc = eye(vec2(along - 1.0, in.uv.y), side, pigments);
    var surface = disc;
    if (id == 1u) {
        surface = body(along, in.uv.y, side, in.world_normal.z / length_, pigments, px);
    } else if (id == 2u) {
        surface = fin(clamp(along, 0.0, 1.0), in.uv.y, side, pigments, px);
    } else if (id == 4u) {
        surface = soft(vec2(along - 2.0, in.uv.y), side, in.world_normal.z / length_, pigments, px);
    }
    // A soft edge of cool light, strongest from above, keeps animals clear of
    // dark water at any hour. It is light from the camera's lamp, so to speak.
    var rim = 0.0;
    if (id == 1u) {
        let up = max(side.y * in.uv.y, 0.0);
        rim = smoothstep(0.50, 0.92, abs(in.uv.y)) * (0.30 + 0.70 * up);
    } else if (id == 2u) {
        rim = 0.16;
    }
    let lamp = vec3(0.34, 0.62, 0.70) * rim;
    return vec4(surface.rgb * max(tint, vec3(0.62, 0.66, 0.70)) + lamp, surface.a);
}
