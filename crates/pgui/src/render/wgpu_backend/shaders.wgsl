// Every shader the renderer uses, ported from the original HLSL.
//
// Bind groups, shared by every pipeline:
//   group 0: the viewport (logical size of the frame) and the linear clamp sampler
//   group 1: the texture a draw samples (a 1x1 white texture when it samples nothing)
//   group 2: per-draw effect parameters; see EffectUniform in plan.rs for each shader's layout

struct Viewport {
    size: vec2f,
    padding: vec2f,
};

struct Effect {
    a: vec4f,
    b: vec4f,
};

@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(0) @binding(1) var image_sampler: sampler;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(2) @binding(0) var<uniform> effect: Effect;

struct VertexInput {
    @location(0) position: vec2f,
    @location(1) uv: vec2f,
    @location(2) color: vec4f,
};

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
};

// Vertices arrive in logical pixels with y growing downwards.
@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let ndc = vec2f(input.position.x / viewport.size.x * 2.0 - 1.0, 1.0 - input.position.y / viewport.size.y * 2.0);
    output.position = vec4f(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

@fragment
fn fs_solid(input: VertexOutput) -> @location(0) vec4f {
    return input.color;
}

@fragment
fn fs_textured(input: VertexOutput) -> @location(0) vec4f {
    return textureSample(image, image_sampler, input.uv) * input.color;
}

// ---- Weather ---------------------------------------------------------------------------------------

struct ParticleInput {
    @builtin(vertex_index) corner: u32,
    @location(0) center: vec2f,
    @location(1) axis: vec2f,
    @location(2) half_width: f32,
    @location(3) shape: vec2f,
    @location(4) color: vec4f,
};

struct ParticleOutput {
    @builtin(position) position: vec4f,
    // Across and along the particle, from -1 to 1. The end that falls first is at 1.
    @location(0) place: vec2f,
    @location(1) shape: vec2f,
    @location(2) color: vec4f,
};

@vertex
fn vs_particle(input: ParticleInput) -> ParticleOutput {
    // A strip of four corners.
    let place = vec2f(f32(input.corner & 1u), f32(input.corner >> 1u)) * 2.0 - 1.0;
    let along = input.axis;
    let across = vec2f(along.y, -along.x) / max(length(along), 0.0001) * input.half_width;
    let point = input.center + across * place.x + along * place.y;

    var output: ParticleOutput;
    let ndc = vec2f(point.x / viewport.size.x * 2.0 - 1.0, 1.0 - point.y / viewport.size.y * 2.0);
    output.position = vec4f(ndc, 0.0, 1.0);
    output.place = place;
    output.shape = input.shape;
    output.color = input.color;
    return output;
}

@fragment
fn fs_snow(input: ParticleOutput) -> @location(0) vec4f {
    // No flake is round, and each one is uneven in its own way.
    let angle = atan2(input.place.y, input.place.x);
    let bumps = sin(angle * 3.0 + input.shape.y) * 0.6 + sin(angle * 5.0 + input.shape.y * 2.0) * 0.4;
    let reach = length(input.place) * (1.12 + 0.12 * bumps);

    let edge = saturate((1.0 - reach) / (1.0 - input.shape.x));
    return vec4f(input.color.rgb, input.color.a * edge * edge * (3.0 - 2.0 * edge));
}

// The trail that a drop leaves while the eye follows: soft at both ends, and brighter toward the head.
@fragment
fn fs_rain(input: ParticleOutput) -> @location(0) vec4f {
    const HEAD_SHARE = 0.14;
    const TAIL_SHARE = 0.6;

    let toward_head = saturate(input.place.y * 0.5 + 0.5);
    let tail = smoothstep(0.0, TAIL_SHARE, toward_head) * (0.55 + 0.45 * toward_head);
    let head = smoothstep(0.0, 1.0, (1.0 - toward_head) / HEAD_SHARE);
    let across = smoothstep(0.0, 1.0, 1.0 - abs(input.place.x));
    return vec4f(input.color.rgb, input.color.a * across * tail * head);
}

// ---- Shadows ---------------------------------------------------------------------------------------

fn rounded_box_distance(p: vec2f, half_size: vec2f, radius: f32) -> f32 {
    let q = abs(p) - half_size + radius;
    return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

fn approximate_erf(x: f32) -> f32 {
    let magnitude = abs(x);
    var t = 1.0 + (0.278393 + (0.230389 + 0.078108 * magnitude * magnitude) * magnitude) * magnitude;
    t *= t;
    return sign(x) * (1.0 - 1.0 / (t * t));
}

// effect.a = (quad width, quad height, corner radius, blur), effect.b = (line width, 0, 0, 0)
@fragment
fn fs_shadow(input: VertexOutput) -> @location(0) vec4f {
    let quad_size = effect.a.xy;
    let corner_radius = effect.a.z;
    let blur = effect.a.w;

    let local = (input.uv - 0.5) * quad_size;
    let edge_distance = rounded_box_distance(local, quad_size * 0.5 - blur, corner_radius);
    let sigma = max(blur * 0.5, 0.001);
    var coverage = 0.5 - 0.5 * approximate_erf(edge_distance / (sigma * 1.41421356));

    // A line leaves out what is further inside than its width.
    let line_width = effect.b.x;
    let inside = 0.5 - 0.5 * approximate_erf((edge_distance + line_width) / (sigma * 1.41421356));
    coverage -= select(0.0, inside, line_width > 0.0);
    return vec4f(input.color.rgb, input.color.a * coverage);
}

// ---- Colour picker ---------------------------------------------------------------------------------

// A value from 0 to 1 that looks random and stays the same for a pixel.
fn pixel_noise(pixel: vec2f) -> f32 {
    var p = fract(pixel.xyx * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> vec3f {
    let rgb = saturate(abs((h / 60.0 + vec3f(0.0, 4.0, 2.0)) % 6.0 - 3.0) - 1.0);
    return v * mix(vec3f(1.0), rgb, s);
}

// The hue arrives in the red and green channels; u is saturation and v runs from full value to black.
@fragment
fn fs_color_picker(input: VertexOutput) -> @location(0) vec4f {
    // The hue is spread over two channels, because 256 steps would show.
    let hue = (input.color.r * 256.0 + input.color.g) / 257.0 * 360.0;
    var rgb = hsv_to_rgb(hue, saturate(input.uv.x), saturate(1.0 - input.uv.y));

    // A little noise hides the steps between the colors that a screen can show.
    rgb += (pixel_noise(input.position.xy) - 0.5) / 255.0;
    return vec4f(saturate(rgb), input.color.a);
}

// ---- Backdrop patterns -----------------------------------------------------------------------------

const SWATCH_CODE: f32 = 8192.0;
const BIAS_CELLS: i32 = 4096;

// The patterns to pick from are stronger than in the window, where there is much more of them to see.
const SWATCH_INTENSITY: f32 = 1.3;

fn backdrop_hash(p: vec2f) -> f32 {
    let q = bitcast<vec2u>(vec2i(p));
    var h = q.x * 374761393u + q.y * 668265263u;
    h = (h ^ (h >> 13u)) * 1274126177u;
    h ^= h >> 16u;
    return f32(h) / 4294967296.0;
}

fn backdrop_value_noise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let a = backdrop_hash(i);
    let b = backdrop_hash(i + vec2f(1.0, 0.0));
    let c = backdrop_hash(i + vec2f(0.0, 1.0));
    let d = backdrop_hash(i + vec2f(1.0, 1.0));
    return a + (b - a) * s.x + (c - a) * s.y + (a - b - c + d) * s.x * s.y;
}

// Positive modulo and floor division for pixel coordinates that may be negative.
fn backdrop_wrap(a: i32, b: i32) -> i32 {
    return i32(u32(a + b * BIAS_CELLS) % u32(b));
}

fn backdrop_floor_div(a: i32, b: i32) -> i32 {
    return i32(u32(a + b * BIAS_CELLS) / u32(b)) - BIAS_CELLS;
}

fn backdrop_spacing(logical: f32, scale: f32) -> i32 {
    return max(i32(round(logical * scale)), 2);
}

// How far each pixel is into its cell of a pattern that repeats.
fn backdrop_repeat(p: vec2f, cell: vec2f) -> vec2f {
    return p - cell * floor(p / cell);
}

// How much of a pixel a line covers whose middle is this far away.
fn backdrop_line(distance: f32, width: f32) -> f32 {
    return saturate(width * 0.5 + 0.5 - abs(distance));
}

// Every pattern is evaluated and the wanted one selected, so the derivatives the topography lines
// need are always taken in uniform control flow.
// Two thin wires twisted around each other, which meet where a barb sits. `along` is the distance
// from the barb along the wire, and `across` the distance to its side. The space between two barbs is a
// whole number of half turns, so that the wires meet up again.
fn backdrop_twisted_wire(along: f32, across: f32, scale: f32) -> f32 {
    let half_width = 0.95;
    let turn = 6.2831853 / 20.0;
    let opening = 0.5;

    // The wires part a little outside the barb.
    let swing = 2.5 * saturate((abs(along) - 6.0) / 7.0);
    let height = swing * sin(along * turn);
    let lean = swing * turn * cos(along * turn);
    let stretch = sqrt(1.0 + lean * lean);
    let rising = abs(across - height) / stretch - half_width;
    let falling = abs(across + height) / stretch - half_width;

    // The wires take turns lying on top, and the lower one stops short of the upper one.
    let upper = select(falling, rising, lean > 0.0);
    let lower = select(rising, falling, lean > 0.0);
    let hidden = saturate((upper - opening) * scale);
    return max(saturate(0.5 - upper * scale), saturate(0.5 - lower * scale) * hidden);
}

// A fence of barbed wire in diamonds, with a barb like a star on every crossing.
fn backdrop_barbed_wire(q: vec2f, scale: f32) -> f32 {
    let spacing = 70.0;
    let spike = 12.5;
    let spike_width = 2.0;

    // From here on the wires run along the two axes, with the crossing in the middle.
    let cell = vec2f(spacing, spacing);
    let slanted = vec2f(q.x + q.y, q.y - q.x) * 0.7071068 / scale;
    let place = backdrop_repeat(slanted, cell) - cell * 0.5;
    let wires = max(backdrop_twisted_wire(place.x, place.y, scale), backdrop_twisted_wire(place.y, place.x, scale));

    // The four spikes point between the wires and get thinner towards their ends.
    let corner = abs(place);
    let outward = saturate((corner.x + corner.y) / (2.0 * spike));
    let barb = length(corner - vec2f(spike, spike) * outward) - spike_width * (1.0 - outward);
    let around = saturate((barb - 1.4) * scale + 0.5);

    return max(wires * around, saturate(0.5 - barb * scale));
}

// A checkerboard. Two squares together take an even number of pixels, which keeps the edges sharp.
fn backdrop_checker(q: vec2f, scale: f32) -> f32 {
    let strength = 0.45;
    let pair = floor(24.0 * scale + 0.5) * 2.0;

    // How deep a pixel lies in a square of its column and of its row.
    let depth = (0.25 - abs(fract(q / pair + 0.25) - 0.5)) * pair;
    let inside = saturate(depth + 0.5);

    return strength * (inside.x + inside.y - 2.0 * inside.x * inside.y);
}

// Bricks laid in a zigzag, four times as long as they are wide.
fn backdrop_herringbone(q: vec2f, scale: f32, line_width: f32) -> f32 {
    let width = 13.0 * scale;
    let slant = 0.7071068;

    let place = vec2f(q.x + q.y, q.y - q.x) * slant / width;
    let cell = floor(place);
    let within = place - cell;

    // Along a row of cells, four belong to a brick that lies and the next four to bricks that stand.
    let part = backdrop_repeat(vec2f(cell.x - cell.y, 0.0), vec2f(8.0, 1.0)).x;
    var along = part + within.x;
    var across = within.y;
    if (part > 3.5) {
        along = 7.0 - part + within.y;
        across = within.x;
    }

    let edge = min(min(along, 4.0 - along), min(across, 1.0 - across));
    return backdrop_line(edge * width, line_width);
}

// `shrink` is how large a pixel of the pattern is on the screen.
fn backdrop_pattern(pixel: vec2f, origin: vec2f, scale: f32, shrink: f32, style: i32) -> f32 {
    let stroke = max(i32(round(scale)), 1);
    let p = vec2i(floor(pixel)) - vec2i(origin);

    let dot_spacing = backdrop_spacing(24.0, scale);
    let dots = select(0.0, 1.0, backdrop_wrap(p.x, dot_spacing) < stroke && backdrop_wrap(p.y, dot_spacing) < stroke);

    let grid_spacing = backdrop_spacing(40.0, scale);
    let grid = select(0.0, 1.0, backdrop_wrap(p.x, grid_spacing) == 0 || backdrop_wrap(p.y, grid_spacing) == 0);

    let lines = select(0.0, 1.0, backdrop_wrap(p.x + p.y, backdrop_spacing(10.0, scale)) < stroke);

    let polka_spacing = backdrop_spacing(28.0, scale);
    let polka_row = backdrop_floor_div(p.y, polka_spacing);
    let polka_offset = select(0, polka_spacing >> 1u, backdrop_wrap(polka_row, 2) == 1);
    let polka_column = backdrop_floor_div(p.x - polka_offset, polka_spacing);
    let polka_center = vec2f(f32(polka_column * polka_spacing + polka_offset), f32(polka_row * polka_spacing)) + f32(polka_spacing) * 0.5;
    let polka = saturate(2.0 * scale + 0.5 - length(vec2f(p) - polka_center));

    let terrain = vec2f(p) / (170.0 * scale);
    let height = (backdrop_value_noise(terrain) * 0.65 + backdrop_value_noise(terrain * 2.1 + vec2f(5.2, 1.3)) * 0.35) * 8.0;
    let contour = min(fract(height), 1.0 - fract(height)) / max(length(vec2f(dpdx(height), dpdy(height))) * shrink, 0.00001);
    let topography = saturate(1.0 - contour / 0.9);

    let star_spacing = backdrop_spacing(14.0, scale);
    let star_cell = vec2i(backdrop_floor_div(p.x, star_spacing), backdrop_floor_div(p.y, star_spacing));
    let cell = vec2f(star_cell);
    let star_jitter = vec2f(backdrop_hash(cell + vec2f(9.0, 0.0)), backdrop_hash(cell + vec2f(0.0, 9.0)));
    let star = star_cell * star_spacing + 1 + vec2i(star_jitter * f32(max(star_spacing - 3, 1)));
    let star_seed = backdrop_hash(cell + vec2f(5.0, 3.0));
    let star_distance = length(vec2f(p - star));
    let star_sigma = max(0.5 * scale, 0.35);
    let star_glow = exp(-star_distance * star_distance / (2.0 * star_sigma * star_sigma));
    let star_shape = select(select(0.0, 1.0, star_distance < 0.5), star_glow, star_seed > 0.9);
    let star_cluster = backdrop_value_noise(cell / 7.0 + vec2f(3.1, 7.7));
    let has_star = backdrop_hash(cell) < 0.07 + 0.12 * star_cluster * star_cluster;
    let stars = select(0.0, star_shape * (0.3 + 0.7 * star_seed * star_seed), has_star);

    let dust_spacing = backdrop_spacing(9.0, scale);
    let dust_cell = vec2i(backdrop_floor_div(p.x, dust_spacing), backdrop_floor_div(p.y, dust_spacing));
    let dust_key = vec2f(dust_cell) + vec2f(101.0, 57.0);
    let dust = dust_cell * dust_spacing
        + vec2i(vec2f(backdrop_hash(dust_key + vec2f(9.0, 0.0)), backdrop_hash(dust_key + vec2f(0.0, 9.0))) * f32(dust_spacing));
    let dust_level = select(0.0, 0.12 + 0.12 * backdrop_hash(dust_key + vec2f(5.0, 3.0)), all(p == dust) && backdrop_hash(dust_key) < 0.2);
    let starfield = max(stars, dust_level);

    let scanlines = select(0.0, 1.0, backdrop_wrap(p.y, backdrop_spacing(3.0, scale)) < stroke);

    let hatch_spacing = backdrop_spacing(14.0, scale);
    let crosshatch = select(0.0, 1.0, backdrop_wrap(p.x + p.y, hatch_spacing) < stroke || backdrop_wrap(p.x - p.y, hatch_spacing) < stroke);

    let line_width = max(scale, 1.0);
    let q = vec2f(p);

    let wave_turn = 6.2831853 / (56.0 * scale);
    let wave_height = 5.0 * scale;
    let wave_spacing = 20.0 * scale;
    let wave_slope = wave_height * wave_turn * cos(q.x * wave_turn);
    let wave_offset = backdrop_repeat(vec2f(0.0, q.y + wave_height * sin(q.x * wave_turn)), vec2f(1.0, wave_spacing)).y;
    let waves = backdrop_line((wave_offset - wave_spacing * 0.5) / sqrt(1.0 + wave_slope * wave_slope), line_width);

    let triangle_height = 34.0 * scale;
    let triangle_axes = vec3f(q.y, q.y * 0.5 + q.x * 0.8660254, q.y * 0.5 - q.x * 0.8660254) / triangle_height;
    let triangle_edges = abs(fract(triangle_axes + 0.5) - 0.5) * triangle_height;
    let triangles = backdrop_line(min(triangle_edges.x, min(triangle_edges.y, triangle_edges.z)), line_width);

    // Rows of circles, each of which covers the lower half of the row above it. The lowest circle that
    // reaches a pixel is the one to be seen there.
    let scale_radius = 26.0 * scale;
    let scale_row = floor(q.y / (scale_radius * 0.5));
    var scale_distance = scale_radius;
    for (var index = 0; index < 4; index++) {
        let above = f32(index);
        let row = scale_row + 2.0 - above;
        let shift = backdrop_repeat(vec2f(row, 0.0), vec2f(2.0, 1.0)).x * scale_radius;
        let across = backdrop_repeat(vec2f(q.x - shift, 0.0), vec2f(2.0 * scale_radius, 1.0)).x - scale_radius;
        let reach = length(vec2f(across, q.y - row * scale_radius * 0.5));

        if (reach < scale_radius) {
            scale_distance = reach;
            break;
        }
    }

    let scale_edge = backdrop_line(scale_radius - line_width * 0.5 - scale_distance, line_width);
    let scale_arcs = max(backdrop_line(scale_radius * 0.7 - scale_distance, line_width),
                           backdrop_line(scale_radius * 0.4 - scale_distance, line_width));
    let scales = max(scale_edge, scale_arcs * 0.7);

    let brick_height = backdrop_spacing(18.0, scale);
    let brick_width = backdrop_spacing(44.0, scale);
    let brick_shift = select(0, brick_width >> 1u, backdrop_wrap(backdrop_floor_div(p.y, brick_height), 2) == 1);
    let is_joint = backdrop_wrap(p.y, brick_height) < stroke || backdrop_wrap(p.x - brick_shift, brick_width) < stroke;
    let bricks = select(0.0, 1.0, is_joint);

    var pattern = 0.0;
    pattern = select(pattern, dots, style == 1);
    pattern = select(pattern, grid, style == 2);
    pattern = select(pattern, lines, style == 3);
    pattern = select(pattern, polka, style == 4);
    pattern = select(pattern, topography, style == 5);
    pattern = select(pattern, starfield, style == 6);
    pattern = select(pattern, scanlines, style == 7);
    pattern = select(pattern, crosshatch, style == 8);
    pattern = select(pattern, waves, style == 10);
    pattern = select(pattern, triangles, style == 12);
    pattern = select(pattern, scales, style == 14);
    pattern = select(pattern, bricks, style == 15);

    if (style == 9) {
        pattern = backdrop_barbed_wire(q, scale);
    }

    if (style == 11) {
        pattern = backdrop_checker(q, scale);
    }

    if (style == 13) {
        pattern = backdrop_herringbone(q, scale, line_width);
    }

    return pattern;
}

fn pattern_strength(style: i32) -> f32 {
    var strengths = array<f32, 16>(0.0, 0.2, 0.035, 0.05, 0.09, 0.08, 0.5, 0.045, 0.04, 0.06, 0.07, 0.14, 0.045, 0.09, 0.055, 0.05);
    return strengths[style];
}

// effect.a = (target width, target height, intensity, style)
// effect.b = (pixel scale, light, grain, shrink)
//
// The window's background, at its real size or smaller. A smaller one averages what falls into each of
// its pixels, like a picture of the window would, and makes up for lines that got thinner than a pixel.
//
// A pattern swatch is a small background with another pattern. It has its style in u, in steps of the
// swatch code, with its center in pixels added on, where the center of the window goes. Any other
// background only has the place it starts at, which is zero for the window itself.
@fragment
fn fs_backdrop(input: VertexOutput) -> @location(0) vec4f {
    let size = effect.a.xy;
    let intensity = effect.a.z;
    let light_strength = effect.b.y;
    let grain = effect.b.z;
    let shrink = effect.b.w;

    let swatch = input.uv.x > SWATCH_CODE * 0.5;
    let swatch_style = i32(input.uv.x / SWATCH_CODE) - 1;
    let style = clamp(select(i32(effect.a.w + 0.5), swatch_style, swatch), 0, 15);

    let center = floor(size * 0.5);
    let swatch_center = vec2f(input.uv.x - f32(swatch_style + 1) * SWATCH_CODE, input.uv.y);
    let start = select(input.uv, swatch_center - center * shrink, swatch);
    let pixel = (input.position.xy - start) / shrink;

    let scale = max(effect.b.x, 0.5);
    var pattern = 0.0;
    if (shrink >= 1.0) {
        pattern = backdrop_pattern(pixel, center, scale, 1.0, style);
    } else {
        for (var index = 0; index < 16; index++) {
            let sample_offset = (vec2f(f32(index & 3), f32(index >> 2u)) - 1.5) * 0.25 / shrink;
            pattern += backdrop_pattern(pixel + sample_offset, center, scale, shrink, style) / 16.0;
        }

        // Dots and stars get smaller in both directions, and lines only in one. A checkerboard
        // stays as bright as it is.
        let is_points = style == 1 || style == 6;
        let is_area = style == 11;
        let thinner = select(shrink, shrink * shrink, is_points);
        pattern = min(pattern / select(thinner, 1.0, is_area), 1.0);
    }

    let shown = select(intensity, SWATCH_INTENSITY, swatch);
    let light = saturate(1.0 - (pixel.y + size.y * 0.2) / (size.y * 1.3));
    let ink = select(vec3f(1.0), vec3f(0.0), dot(input.color.rgb, vec3f(0.299, 0.587, 0.114)) > 0.5);

    var rgb = input.color.rgb;
    rgb = mix(rgb, vec3f(1.0), light * 0.07 * light_strength);
    rgb = mix(rgb, ink, pattern * pattern_strength(style) * shown);
    rgb += (pixel_noise(input.position.xy) - 0.5) * (10.5 / 255.0) * grain;

    return vec4f(saturate(rgb), input.color.a);
}

// ---- Frosted glass ---------------------------------------------------------------------------------

// Reads the blurred level as a cubic B-spline in four bilinear taps. Plain bilinear stretched over
// many pixels shows the level's texels as blocks; the spline is smooth across them.
fn sample_blurred(uv: vec2f, texel: vec2f) -> vec3f {
    let coord = uv / texel - 0.5;
    let base = floor(coord);
    let f = coord - base;
    let f2 = f * f;
    let f3 = f2 * f;
    let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    let w3 = f3 / 6.0;
    let g0 = w0 + w1;
    let g1 = 1.0 - g0;
    let t0 = (base - 0.5 + w1 / g0) * texel;
    let t1 = (base + 1.5 + w3 / g1) * texel;

    let top = textureSampleLevel(image, image_sampler, t0, 0.0).rgb * g0.x + textureSampleLevel(image, image_sampler, vec2f(t1.x, t0.y), 0.0).rgb * g1.x;
    let bottom = textureSampleLevel(image, image_sampler, vec2f(t0.x, t1.y), 0.0).rgb * g0.x + textureSampleLevel(image, image_sampler, t1, 0.0).rgb * g1.x;
    return top * g0.y + bottom * g1.y;
}

// effect.a = (frame width, frame height, texel width of the level, texel height of the level)
@fragment
fn fs_backdrop_blur(input: VertexOutput) -> @location(0) vec4f {
    var rgb = sample_blurred(input.position.xy / effect.a.xy, effect.a.zw);
    let luma = dot(rgb, vec3f(0.299, 0.587, 0.114));
    rgb = mix(vec3f(luma), rgb, 1.15) + (pixel_noise(input.position.xy) - 0.5) * (4.0 / 255.0);
    return vec4f(saturate(rgb), input.color.a);
}

// ---- Fullscreen passes: the blur chain and the final copy to the window --------------------------

struct FullscreenOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
};

// One triangle that covers the whole target.
@vertex
fn vs_fullscreen(@builtin(vertex_index) vertex: u32) -> FullscreenOutput {
    var output: FullscreenOutput;
    let uv = vec2f(f32((vertex << 1u) & 2u), f32(vertex & 2u));
    output.position = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

// Halves its source through five taps, a small tent rather than a box, so fine detail does not alias
// into the level below. effect.a.zw is the source's texel size.
@fragment
fn fs_downsample(input: FullscreenOutput) -> @location(0) vec4f {
    let step = effect.a.zw;
    let diagonal = vec2f(step.x, -step.y);
    var sum = textureSampleLevel(image, image_sampler, input.uv, 0.0) * 4.0;
    sum += textureSampleLevel(image, image_sampler, input.uv - step, 0.0) + textureSampleLevel(image, image_sampler, input.uv + step, 0.0);
    sum += textureSampleLevel(image, image_sampler, input.uv - diagonal, 0.0) + textureSampleLevel(image, image_sampler, input.uv + diagonal, 0.0);
    return sum * 0.125;
}

// One direction of a separable Gaussian, seven bilinear taps covering thirteen texels.
// effect.a.zw is the distance between taps along the blur direction.
@fragment
fn fs_blur(input: FullscreenOutput) -> @location(0) vec4f {
    let step = effect.a.zw;
    var offsets = array<f32, 4>(0.0, 1.411764706, 3.294117647, 5.176470588);
    var weights = array<f32, 4>(0.196482550, 0.296906965, 0.094470398, 0.010381362);

    var sum = textureSampleLevel(image, image_sampler, input.uv, 0.0) * weights[0];
    for (var i = 1; i < 4; i += 1) {
        sum += textureSampleLevel(image, image_sampler, input.uv + step * offsets[i], 0.0) * weights[i];
        sum += textureSampleLevel(image, image_sampler, input.uv - step * offsets[i], 0.0) * weights[i];
    }
    return sum;
}

@fragment
fn fs_blit(input: FullscreenOutput) -> @location(0) vec4f {
    return textureSampleLevel(image, image_sampler, input.uv, 0.0);
}
