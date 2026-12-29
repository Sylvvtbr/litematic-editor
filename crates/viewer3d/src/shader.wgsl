struct Uniforms {
    view_proj: mat4x4<f32>,
    cam_pos: vec4<f32>,
    light_dir: vec4<f32>,
    params: vec4<f32>,      // x: grid_on, y: ortho, z: slice_y, w: unused
    bounds: vec4<f32>,      // center_x, center_y, center_z, ground_y
    grid_info: vec4<f32>,   // center_x, center_z, half_span, unused
    atlas_info: vec4<f32>,  // width, height, tiles_per_row, tile_size
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas_tex: texture_2d<f32>;
@group(0) @binding(2) var atlas_samp: sampler;
@group(0) @binding(3) var app_tex: texture_2d<f32>;

struct CubeIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) face: u32,
    @location(3) uv: vec2<f32>,
    @location(4) inst_pos: vec3<f32>,
    @location(5) inst_app: u32,
};

struct CubeOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) atlas_origin: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) shade: f32,
};

@vertex
fn vs_cube(v: CubeIn) -> CubeOut {
    var out: CubeOut;
    let world = v.inst_pos + v.pos;
    out.clip = u.view_proj * vec4<f32>(world, 1.0);
    let row = v.face / 2u;
    let chan = v.face % 2u;
    let c = textureLoad(app_tex, vec2<i32>(i32(v.inst_app), i32(row)), 0);
    var tile = 0u;
    if (chan == 0u) {
        tile = u32(round(c.r * 255.0)) + u32(round(c.g * 255.0)) * 256u;
    } else {
        tile = u32(round(c.b * 255.0)) + u32(round(c.a * 255.0)) * 256u;
    }
    let tpr = u32(u.atlas_info.z);
    let tile_size = u.atlas_info.w;
    out.atlas_origin = vec2<f32>(f32(tile % tpr), f32(tile / tpr)) * tile_size;
    out.uv = v.uv;
    let face_shade = array<f32, 6>(1.0, 0.52, 0.84, 0.84, 0.68, 0.68)[v.face];
    let ndl = max(dot(normalize(v.normal), normalize(u.light_dir.xyz)), 0.0);
    out.shade = face_shade * (0.84 + 0.24 * ndl);
    return out;
}

@fragment
fn fs_cube(in: CubeOut) -> @location(0) vec4<f32> {
    let uv_in = clamp(in.uv, vec2<f32>(0.002), vec2<f32>(0.998));
    let uv = (in.atlas_origin + uv_in * u.atlas_info.w) / u.atlas_info.xy;
    let c = textureSample(atlas_tex, atlas_samp, uv);
    if (c.a < 0.04) {
        discard;
    }
    return vec4<f32>(c.rgb * in.shade, c.a);
}

// Chao com grade, gerado sem vertex buffer
struct GridOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
};

@vertex
fn vs_grid(@builtin(vertex_index) vi: u32) -> GridOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -1.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, 1.0), vec2<f32>(-1.0, 1.0),
    );
    let c = corners[vi];
    let s = u.grid_info.z;
    let world = vec3<f32>(u.grid_info.x + c.x * s, u.bounds.w, u.grid_info.y + c.y * s);
    var out: GridOut;
    out.world = world;
    out.clip = u.view_proj * vec4<f32>(world, 1.0);
    return out;
}

@fragment
fn fs_grid(in: GridOut) -> @location(0) vec4<f32> {
    let g = abs(fract(in.world.xz + vec2<f32>(0.5)) - vec2<f32>(0.5));
    let dist = max(in.world.x - u.grid_info.x, in.world.z - u.grid_info.y);
    let fade = clamp(1.0 - (abs(dist) / max(u.grid_info.z, 1.0)) * 0.65, 0.25, 1.0);
    let line = 1.0 - smoothstep(0.018, 0.035, min(g.x, g.y));
    let major = 1.0 - smoothstep(0.025, 0.05, min(
        abs(fract(in.world.x / 8.0 + 0.5) - 0.5) * 8.0,
        abs(fract(in.world.z / 8.0 + 0.5) - 0.5) * 8.0,
    ));
    let base = vec3<f32>(0.115, 0.108, 0.085) * fade;
    let col = mix(base, vec3<f32>(0.27, 0.26, 0.22) * fade, max(line * 0.7, major));
    return vec4<f32>(col, 1.0);
}

