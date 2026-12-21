// Vertex channels carry illumination, tile-local UV and packed border/style flags.
#import bevy_sprite::mesh2d_vertex_output::VertexOutput
#import bevy_sprite::mesh2d_view_bindings::globals

struct TerrainMaterial {
    color: vec4<f32>,
};

@group(#{MATERIAL_BIND_GROUP}) @binding(0) var<uniform> material: TerrainMaterial;
@group(#{MATERIAL_BIND_GROUP}) @binding(1) var color_texture: texture_2d<f32>;
@group(#{MATERIAL_BIND_GROUP}) @binding(2) var color_sampler: sampler;

fn jitter(p: vec2<f32>) -> vec2<f32> {
    var v = fract(p.xyx * vec3(0.1031, 0.1030, 0.0973));
    v += vec3(dot(v, v.yzx + vec3(33.33)));
    return fract((v.xx + v.yz) * v.zy);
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

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let tex = textureSample(color_texture, color_sampler, in.uv).rgb;
    let t = globals.time;
    let light = in.color.r;
    let pos = in.color.gb;
    let flags = u32(round(in.color.a));
    let style = (flags >> 4u) & 7u;
    let pixel = max(fwidth(pos).x, 0.001);
    let borders = (vec4<u32>(flags) & vec4<u32>(1u,2u,4u,8u)) != vec4<u32>(0u);
    let d = select(vec4(2.0), vec4(pos.x, 1.0-pos.x, pos.y, 1.0-pos.y), borders);
    let edge = min(min(d.x,d.y),min(d.z,d.w));
    let p = in.uv * 8.0;
    let tint = material.color;
    if (tint.a < 0.99) {
        // Broad shafts stay in world space as the camera moves.
        let q = in.world_position.xy * 0.013;
        let lane = q.x - q.y*0.38 + 0.08*sin(q.y + 0.45*t);
        let rays = 0.5+0.5*sin(lane*2.7+0.24*t + 1.3*sin(lane*1.1-0.13*t));
        let silk = 0.5+0.5*sin(lane*7.9-0.31*t + sin(q.y*2.0+0.3*t));
        let gleam = (rays*rays + 0.25*silk) * light*light;
        let shadow = 0.94 + 0.06*smoothstep(0.0,0.19,edge);
        let water = tint.rgb*(0.72+gleam*0.47) + min(tex,vec3(0.04,0.10,0.19))*0.18 + vec3(0.006,0.014,0.016)*gleam;
        return vec4(water*light*shadow, tint.a);
    }

    // Quantize the finest relief to keep the facets readable at close zoom.
    // Some legacy variant sheets contain neutral placeholders. Keep their
    // texture detail without losing the material's identifying hue.
    var stone = tex * tint.rgb;
    if (style == 1u) { stone = mix(vec3(0.70,0.19,0.14),stone,0.33); }
    if (style == 4u) { stone = mix(vec3(0.03,0.16,0.18),stone,0.19); }
    if (style == 3u) { stone *= vec3(1.0,0.29,0.12); }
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
    // Each edge carries a three-bit neighbour material. Round exposed
    // corners with a signed distance and feather into the adjoining palette.
    let radius = 0.23;
    let corner = max(vec2(radius)-vec2(min(d.x,d.y),min(d.z,d.w)),vec2(0.));
    let cut = min(edge,radius-length(corner))+grain*0.028*detail;
    let side=select(select(2u,3u,d.w<d.z),select(0u,1u,d.y<d.x),min(d.x,d.y)<min(d.z,d.w));
    let neighbor=(flags >> (7u+3u*side)) & 7u;
    let palette=array<vec3<f32>,8>(vec3(.10,.095,.09),vec3(.58,.19,.13),vec3(.54,.39,.21),vec3(.62,.14,.022),vec3(.055,.18,.20),vec3(.52,.68,.74),vec3(.17,.33,.06),vec3(.022,.14,.21));
    let blend=1.-smoothstep(-.045,.14+pixel,cut);
    let rim=1.-smoothstep(.0,.045+pixel,abs(cut-.045));
    let soft=mix(base,palette[neighbor],blend*select(.56,.15,neighbor==7u));
    let face=soft*(1.+rim*select(-.10,.12,min(d.x,d.z)<min(d.y,d.w)));
    return vec4(mix(face,palette[neighbor],1.-smoothstep(-.024,.012,cut))*light,1.);
}
