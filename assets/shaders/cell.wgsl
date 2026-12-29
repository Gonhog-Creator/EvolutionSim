// Living cells, drawn from their genes. src/cell_skin.rs packs them so:
// uv: place in body radii, x towards the front. Colour: pigment and a seed.
// Normal: shares of motor, sense and mouth in the budget of the cell.
// Tangent: shares of light, vent gas and uptake, then stickiness.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

// World width, world height, unused, unused.
@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> info: vec4<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var light_map: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var light_sampler: sampler;

fn hash(p: vec2<i32>) -> f32 {
    var h = u32(p.x) * 747796405u + u32(p.y) * 2891336453u + 277803737u;
    h = ((h >> ((h >> 28u) + 4u)) ^ h) * 277803737u;
    return f32((h >> 22u) ^ h) / 4294967295.0;
}

// Grains scattered over the cell: distance to the nearest in cells of the
// lattice, and its own random number. Only a share of the places holds one.
fn grains(p: vec2<f32>, size: f32, share: f32, seed: i32) -> vec2<f32> {
    let q = p * size;
    var best = vec2(9.0, 0.0);
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let id = vec2<i32>(floor(q)) + vec2(i, j);
            let own = hash(id + vec2(seed, 7));
            if (own > share) { continue; }
            let at = vec2<f32>(id) + 0.25 + 0.5 * vec2(hash(id + vec2(seed, 31)), hash(id + vec2(seed, 59)));
            let d = distance(q, at);
            if (d < best.x) { best = vec2(d, hash(id + vec2(seed, 83))); }
        }
    }
    return best;
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let uv = vec2(0.5 + in.world_position.x / info.x, 0.5 - in.world_position.y / info.y);
    let encoded = textureSample(light_map, light_sampler, uv).rgb;
    let light = encoded * encoded * 2.0;
    // Keep in step with display_tint in lighting.rs.
    let tint = min(mix(light * 1.2, vec3(1.0), 0.22), vec3(1.35));
    let p = in.uv;
    let px = max(fwidth(p.y), 0.001);
#ifdef VERTEX_COLORS
    let base = in.color.rgb;
    let seed = in.color.a;
#else
    let base = vec3(0.5);
    let seed = 0.5;
#endif
#ifdef VERTEX_TANGENTS
    let feeds = in.world_tangent;
#else
    let feeds = vec4(0.0);
#endif
    let motor = smoothstep(0.08, 0.36, in.world_normal.x);
    let sense = in.world_normal.y;
    let mouth = smoothstep(0.08, 0.34, in.world_normal.z);
    let stick = feeds.w;
    let t = globals.time + seed * 40.0;
    let own = i32(seed * 997.0);
    // Fine parts fade out before they would flicker.
    let near = 1.0 - smoothstep(0.05, 0.16, px);

    // Swimmers are long. Eaters push out lobes and change shape.
    let axes = vec2(1.0 + 0.42 * motor, 1.0 - 0.36 * motor);
    let turn = atan2(p.y / axes.y, p.x / axes.x);
    let lobes = sin(turn * 3.0 + t * 0.7) * 0.6 + sin(turn * 5.0 - t * 0.5 + seed * 6.0) * 0.4;
    let uneven = sin(turn * 2.0 + seed * 17.0) * 0.6 + sin(turn * 3.0 + seed * 41.0) * 0.4;
    let gape = mouth * 0.30 * (1.0 - smoothstep(0.0, 0.55, abs(turn)));
    let skin = 1.0 + 0.06 * uneven + 0.15 * mouth * lobes - gape;
    let r = length(p / axes) / skin;
    let edge = 1.6 * px;
    let inside = 1.0 - smoothstep(1.0 - edge, 1.0 + 0.4 * edge, r);
    let dome = sqrt(max(1.0 - r * r, 0.0));
    let q = p / axes;

    // Clear flesh, denser towards the wall.
    var c = base * (0.42 + 0.45 * smoothstep(0.55, 1.0, r));
    var a = 0.60 + 0.30 * smoothstep(0.60, 0.97, r);

    // Green discs that catch light.
    let green = smoothstep(0.05, 0.30, feeds.x);
    let disc = grains(q, 2.5, 0.95 * green, own);
    let leaf = (1.0 - smoothstep(0.30, 0.42, disc.x)) * step(0.02, feeds.x) * step(r, 0.90);
    let ridge = 0.80 + 0.35 * near * sin(disc.x * 26.0);
    c = mix(c, vec3(0.10, 0.42, 0.10) * (0.8 + 0.6 * disc.y) * ridge, leaf * 0.92);
    a = max(a, leaf * 0.92);
    // Golden sulphur grains of those that live on vent gas.
    let gold = smoothstep(0.05, 0.32, feeds.y);
    let grain = grains(q + 3.7, 3.6, 0.85 * gold, own + 13);
    let bead = (1.0 - smoothstep(0.17, 0.30, grain.x)) * step(0.02, feeds.y) * step(r, 0.88);
    c = mix(c, vec3(1.0, 0.62, 0.13) * (1.15 - 1.6 * grain.x), bead * 0.95);
    a = max(a, bead * 0.95);
    // Clear food bubbles behind the mouth.
    let meal = grains(q - vec2(0.2, 1.3), 1.9, 0.75 * mouth, own + 29);
    let bubble = smoothstep(0.24, 0.34, meal.x) * (1.0 - smoothstep(0.34, 0.42, meal.x));
    let food = (1.0 - smoothstep(0.24, 0.30, meal.x)) * step(r, 0.8);
    c = mix(c, vec3(0.60, 0.20, 0.24), food * 0.55);
    c += vec3(0.5, 0.42, 0.45) * bubble * step(r, 0.84) * near;

    // Core with a darker heart.
    let core = distance(q, vec2(-0.18, 0.14 * sin(seed * 30.0)));
    c = mix(c, base * 0.30 + vec3(0.10, 0.07, 0.13), (1.0 - smoothstep(0.24, 0.31, core)) * 0.85);
    c = mix(c, vec3(0.035, 0.025, 0.05), (1.0 - smoothstep(0.08, 0.13, core)) * 0.9);
    // A red spot that tells light from dark, up front.
    let spot = distance(q, vec2(0.62, 0.34));
    let sees = smoothstep(0.08, 0.30, sense);
    c = mix(c, vec3(0.85, 0.07, 0.03), (1.0 - smoothstep(0.13 * sees, 0.13 * sees + 0.05, spot)) * step(0.05, sees));

    // Wall, shine and light gathered in the far rim.
    let wall = smoothstep(0.86, 0.94, r);
    c = mix(c, mix(base, vec3(1.0), 0.30), wall * 0.75);
    c += vec3(0.55, 0.65, 0.68) * pow(max(1.0 - distance(q, vec2(-0.10, 0.0) + 0.42 * vec2(0.3, 0.8)) * 2.6, 0.0), 2.0) * 0.55;
    a = max(a, wall * 0.95);
    // The mouth is a dark groove.
    let lips = distance(q, vec2(0.80, 0.0));
    c = mix(c, vec3(0.10, 0.015, 0.03), mouth * (1.0 - smoothstep(0.14, 0.30, lips)) * 0.85);

    // Outside the body: slime of the sticky, hairs of those that take up food,
    // and whips of the swimmers.
    let out = r - 1.0;
    let slime = stick * (1.0 - smoothstep(0.10, 0.42, out)) * step(0.0, out);
    var c2 = mix(base, vec3(0.70, 0.85, 0.90), 0.6);
    var a2 = 0.20 * slime + 0.16 * slime * smoothstep(0.22, 0.34, out);
    let takes = smoothstep(0.08, 0.34, feeds.z);
    let hair = pow(0.5 + 0.5 * cos(turn * 26.0 + 0.5 * sin(t * 2.0 + turn * 3.0)), 4.0);
    let hairs = takes * (1.0 - smoothstep(0.10, 0.24, out)) * mix(0.25, hair, near);
    a2 = max(a2, 0.55 * hairs);
    let back = -p.x - axes.x * 0.92;
    if (back > 0.0 && motor > 0.05) {
        let long_ = 0.7 + 1.0 * motor;
        let along = back / long_;
        // Fast swimmers have a pair.
        let spread = 0.16 * smoothstep(0.45, 0.60, motor);
        let beat = 0.30 * along * (1.4 - 0.4 * along) * sin(back * 5.2 - t * (5.0 + 5.0 * motor));
        let line = abs(abs(p.y - beat) - spread * (0.6 + along));
        let thick = max(0.055 * (1.0 - 0.6 * along), 0.7 * px);
        let whip = (1.0 - smoothstep(thick, thick + 1.2 * px, line)) * (1.0 - smoothstep(0.85, 1.0, along));
        a2 = max(a2, whip * 0.80);
    }
    let shade = max(tint, vec3(0.50, 0.55, 0.60));
    let color = mix(c2 * 0.8, c, inside) * shade;
    return vec4(color, clamp(mix(a2, a, inside), 0.0, 0.97));
}
