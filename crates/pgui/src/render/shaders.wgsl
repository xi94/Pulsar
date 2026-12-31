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
    c: vec4f,
    d: vec4f,
};

@group(0) @binding(0) var<uniform> viewport: Viewport;
@group(0) @binding(1) var image_sampler: sampler;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(2) @binding(0) var<uniform> effect: Effect;

struct VertexInput {
    @location(0) position: vec2f,
    @location(1) uv: vec2f,
    @location(2) color: vec4f,
    @location(3) cover: vec2f,
};

struct VertexOutput {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) cover: vec2f,
};

// Vertices arrive in logical pixels with y growing downwards.
@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let ndc = vec2f(input.position.x / viewport.size.x * 2.0 - 1.0, 1.0 - input.position.y / viewport.size.y * 2.0);
    output.position = vec4f(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    output.cover = input.cover;
    return output;
}

// The opacity of a shape at this pixel, which its edges may only touch.
fn shape_opacity(input: VertexOutput) -> f32 {
    return input.color.a * saturate(min(input.cover.x, input.cover.y));
}

@fragment
fn fs_solid(input: VertexOutput) -> @location(0) vec4f {
    return vec4f(input.color.rgb, shape_opacity(input));
}

@fragment
fn fs_textured(input: VertexOutput) -> @location(0) vec4f {
    return textureSample(image, image_sampler, input.uv) * vec4f(input.color.rgb, shape_opacity(input));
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
    return vec4f(saturate(rgb), shape_opacity(input));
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

// Smooth noise from 0 to 1, followed by how steeply it rises to the right and downwards.
fn backdrop_noise(p: vec2f) -> vec3f {
    let i = floor(p);
    let f = p - i;
    let s = f * f * (3.0 - 2.0 * f);
    let rise = 6.0 * f * (1.0 - f);

    let a = backdrop_hash(i);
    let b = backdrop_hash(i + vec2f(1.0, 0.0));
    let c = backdrop_hash(i + vec2f(0.0, 1.0));
    let d = backdrop_hash(i + vec2f(1.0, 1.0));
    let twist = a - b - c + d;

    return vec3f(a + (b - a) * s.x + (c - a) * s.y + twist * s.x * s.y,
                  (b - a + twist * s.y) * rise.x,
                  (c - a + twist * s.x) * rise.y);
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

fn backdrop_dots(p: vec2i, scale: f32, stroke: i32) -> f32 {
    let spacing = backdrop_spacing(24.0, scale);
    return select(0.0, 1.0, backdrop_wrap(p.x, spacing) < stroke && backdrop_wrap(p.y, spacing) < stroke);
}

fn backdrop_grid(p: vec2i, scale: f32) -> f32 {
    let spacing = backdrop_spacing(40.0, scale);
    return select(0.0, 1.0, backdrop_wrap(p.x, spacing) == 0 || backdrop_wrap(p.y, spacing) == 0);
}

fn backdrop_lines(p: vec2i, scale: f32, stroke: i32) -> f32 {
    return select(0.0, 1.0, backdrop_wrap(p.x + p.y, backdrop_spacing(10.0, scale)) < stroke);
}

// Round dots, with every other row moved by half a step.
fn backdrop_polka(p: vec2i, scale: f32) -> f32 {
    let spacing = backdrop_spacing(28.0, scale);
    let row = backdrop_floor_div(p.y, spacing);
    let offset = select(0, spacing >> 1u, backdrop_wrap(row, 2) == 1);
    let column = backdrop_floor_div(p.x - offset, spacing);
    let center = vec2f(f32(column * spacing + offset), f32(row * spacing)) + f32(spacing) * 0.5;

    return saturate(2.0 * scale + 0.5 - length(vec2f(p) - center));
}

// The contour lines of a map. How steep the ground is decides how wide a line gets, so that all of
// them look equally thin.
fn backdrop_topography(p: vec2i, scale: f32) -> f32 {
    let size = 170.0 * scale;
    let place = vec2f(p) / size;

    let hills = backdrop_noise(place) * 0.65;
    let bumps = backdrop_noise(place * 2.1 + vec2f(5.2, 1.3)) * 0.35;
    let height = (hills.x + bumps.x) * 8.0;
    let slope = (hills.yz + bumps.yz * 2.1) * 8.0 / size;

    let contour = min(fract(height), 1.0 - fract(height)) / max(length(slope), 0.00001);
    return saturate(1.0 - contour / 0.9);
}

// Stars in loose clusters, a few of them larger and soft, with fainter dust in between.
fn backdrop_starfield(p: vec2i, scale: f32) -> f32 {
    let spacing = backdrop_spacing(14.0, scale);
    let star_cell = vec2i(backdrop_floor_div(p.x, spacing), backdrop_floor_div(p.y, spacing));
    let cell = vec2f(star_cell);
    let jitter = vec2f(backdrop_hash(cell + vec2f(9.0, 0.0)), backdrop_hash(cell + vec2f(0.0, 9.0)));
    let star = star_cell * spacing + 1 + vec2i(jitter * f32(max(spacing - 3, 1)));

    let seed = backdrop_hash(cell + vec2f(5.0, 3.0));
    let away = length(vec2f(p - star));
    let sigma = max(0.5 * scale, 0.35);
    let shape = select(select(0.0, 1.0, away < 0.5), exp(-away * away / (2.0 * sigma * sigma)), seed > 0.9);

    let cluster = backdrop_noise(cell / 7.0 + vec2f(3.1, 7.7)).x;
    let has_star = backdrop_hash(cell) < 0.07 + 0.12 * cluster * cluster;
    let stars = select(0.0, shape * (0.3 + 0.7 * seed * seed), has_star);

    let dust_spacing = backdrop_spacing(9.0, scale);
    let dust_cell = vec2i(backdrop_floor_div(p.x, dust_spacing), backdrop_floor_div(p.y, dust_spacing));
    let key = vec2f(dust_cell) + vec2f(101.0, 57.0);
    let dust_jitter = vec2f(backdrop_hash(key + vec2f(9.0, 0.0)), backdrop_hash(key + vec2f(0.0, 9.0)));
    let speck = dust_cell * dust_spacing + vec2i(dust_jitter * f32(dust_spacing));
    let has_dust = all(p == speck) && backdrop_hash(key) < 0.2;
    let dust = select(0.0, 0.12 + 0.12 * backdrop_hash(key + vec2f(5.0, 3.0)), has_dust);

    return max(stars, dust);
}

fn backdrop_scanlines(p: vec2i, scale: f32, stroke: i32) -> f32 {
    return select(0.0, 1.0, backdrop_wrap(p.y, backdrop_spacing(3.0, scale)) < stroke);
}

fn backdrop_crosshatch(p: vec2i, scale: f32, stroke: i32) -> f32 {
    let spacing = backdrop_spacing(14.0, scale);
    return select(0.0, 1.0, backdrop_wrap(p.x + p.y, spacing) < stroke || backdrop_wrap(p.x - p.y, spacing) < stroke);
}

fn backdrop_waves(q: vec2f, scale: f32, line_width: f32) -> f32 {
    let turn = 6.2831853 / (56.0 * scale);
    let height = 5.0 * scale;
    let spacing = 20.0 * scale;
    let slope = height * turn * cos(q.x * turn);
    let offset = backdrop_repeat(vec2f(0.0, q.y + height * sin(q.x * turn)), vec2f(1.0, spacing)).y;

    return backdrop_line((offset - spacing * 0.5) / sqrt(1.0 + slope * slope), line_width);
}

fn backdrop_triangles(q: vec2f, scale: f32, line_width: f32) -> f32 {
    let height = 34.0 * scale;
    let axes = vec3f(q.y, q.y * 0.5 + q.x * 0.8660254, q.y * 0.5 - q.x * 0.8660254) / height;
    let edges = abs(fract(axes + 0.5) - 0.5) * height;

    return backdrop_line(min(edges.x, min(edges.y, edges.z)), line_width);
}

// Rows of circles, each of which covers the lower half of the row above it. The lowest circle that
// reaches a pixel is the one to be seen there.
fn backdrop_scales(q: vec2f, scale: f32, line_width: f32) -> f32 {
    let radius = 26.0 * scale;
    let first_row = floor(q.y / (radius * 0.5));
    var distance = radius;
    for (var index = 0; index < 4; index++) {
        let row = first_row + 2.0 - f32(index);
        let shift = backdrop_repeat(vec2f(row, 0.0), vec2f(2.0, 1.0)).x * radius;
        let across = backdrop_repeat(vec2f(q.x - shift, 0.0), vec2f(2.0 * radius, 1.0)).x - radius;
        let reach = length(vec2f(across, q.y - row * radius * 0.5));

        if (reach < radius) {
            distance = reach;
            break;
        }
    }

    let edge = backdrop_line(radius - line_width * 0.5 - distance, line_width);
    let arcs = max(backdrop_line(radius * 0.7 - distance, line_width),
                   backdrop_line(radius * 0.4 - distance, line_width));

    return max(edge, arcs * 0.7);
}

fn backdrop_bricks(p: vec2i, scale: f32, stroke: i32) -> f32 {
    let height = backdrop_spacing(18.0, scale);
    let width = backdrop_spacing(44.0, scale);
    let shift = select(0, width >> 1u, backdrop_wrap(backdrop_floor_div(p.y, height), 2) == 1);

    return select(0.0, 1.0, backdrop_wrap(p.y, height) < stroke || backdrop_wrap(p.x - shift, width) < stroke);
}

// How much of the pattern `style` there is at a pixel, from 0 to 1.
fn backdrop_pattern(pixel: vec2f, origin: vec2f, scale: f32, style: i32) -> f32 {
    let stroke = max(i32(round(scale)), 1);
    let line_width = max(scale, 1.0);
    let p = vec2i(floor(pixel)) - vec2i(origin);
    let q = vec2f(p);

    switch (style) {
        case 1: { return backdrop_dots(p, scale, stroke); }
        case 2: { return backdrop_grid(p, scale); }
        case 3: { return backdrop_lines(p, scale, stroke); }
        case 4: { return backdrop_polka(p, scale); }
        case 5: { return backdrop_topography(p, scale); }
        case 6: { return backdrop_starfield(p, scale); }
        case 7: { return backdrop_scanlines(p, scale, stroke); }
        case 8: { return backdrop_crosshatch(p, scale, stroke); }
        case 9: { return backdrop_barbed_wire(q, scale); }
        case 10: { return backdrop_waves(q, scale, line_width); }
        case 11: { return backdrop_checker(q, scale); }
        case 12: { return backdrop_triangles(q, scale, line_width); }
        case 13: { return backdrop_herringbone(q, scale, line_width); }
        case 14: { return backdrop_scales(q, scale, line_width); }
        case 15: { return backdrop_bricks(p, scale, stroke); }
        default: { return 0.0; }
    }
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
        pattern = backdrop_pattern(pixel, center, scale, style);
    } else {
        for (var index = 0; index < 16; index++) {
            let sample_offset = (vec2f(f32(index & 3), f32(index >> 2u)) - 1.5) * 0.25 / shrink;
            pattern += backdrop_pattern(pixel + sample_offset, center, scale, style) / 16.0;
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

    return vec4f(saturate(rgb), shape_opacity(input));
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
    return vec4f(saturate(rgb), shape_opacity(input));
}

// Liquid glass. Its rim works like a lens: it shows what is further inside, more so towards the edge,
// and the colours part a little on the way. The very edge catches the light at two corners, in the
// colours of what is behind it. The middle is flat and stays clear.
//
// effect.a as above, effect.b = (width, height, depth, tone) and effect.c = the corner radii, clockwise
// from the top left, all in physical pixels. effect.d.x is how many of them make a logical one.
@fragment
fn fs_liquid_glass(input: VertexOutput) -> @location(0) vec4f {
    const MAX_PULL = 2.2;
    const MAX_PULL_SHARE = 0.9;
    const DISPERSION = 0.05;
    const STRONG_SATURATION = 1.7;
    const PALE_SATURATION = 0.7;
    const RIM_LIGHT = 0.9;
    const LINE_WIDTH = 1.2;
    const LINE_WHITE = 0.1;
    const LINE_COLOR = 0.95;
    const LINE_FALLOFF = 1.6;
    const LINE_FAR_SHARE = 0.62;
    const LIGHT = vec2f(0.55, 0.835);

    let size = effect.b.xy;
    let depth = effect.b.z;
    let tone = effect.b.w;
    let scale = effect.d.x;

    let local = (input.uv - 0.5) * size;
    let half_size = size * 0.5;
    let shorter_half = min(half_size.x, half_size.y);

    // How far this pixel is into the rim, from 0 in the middle to 1 at the edge. The rim has the shape
    // of the real corner at the edge and gets rounder further in, so nothing of the corner is left out
    // and there is no crease on the diagonal.
    let left = select(effect.c.w, effect.c.x, local.y < 0.0);
    let right = select(effect.c.z, effect.c.y, local.y < 0.0);
    let corner = select(right, left, local.x < 0.0);
    let bend = min(max(corner, depth), shorter_half);
    let outward = max(abs(local) - half_size + bend, vec2f(0.0)) / bend;
    let normal = outward / max(length(outward), 0.0001) * sign(local);

    // Where the real corner crosses the diagonal. A square one does so at 1.
    let crossing = 1.0 - (1.0 - sqrt(0.5)) * min(corner / bend, 1.0);
    let crossing_squared = crossing * crossing;
    let squareness = (2.0 * crossing_squared - 1.0) / (crossing_squared * crossing_squared);

    let squared = outward * outward;
    let reach = sqrt(saturate(squared.x + squared.y - squareness * squared.x * squared.y));
    let edge = saturate(1.0 + (reach - 1.0) * bend / depth);

    // The rim starts so gently that nobody sees where.
    let slope = edge * edge * edge;
    let pull = -normal * slope * min(depth * MAX_PULL, shorter_half * MAX_PULL_SHARE);

    let pixel = input.position.xy;
    let red = sample_blurred((pixel + pull * (1.0 - DISPERSION)) / effect.a.xy, effect.a.zw).r;
    let green = sample_blurred((pixel + pull) / effect.a.xy, effect.a.zw).g;
    let blue = sample_blurred((pixel + pull * (1.0 + DISPERSION)) / effect.a.xy, effect.a.zw).b;

    // Strong colours get stronger. Pale ones lose what is left of theirs, or cream would turn brown
    // once it is darkened.
    var rgb = vec3f(red, green, blue);
    let luma = dot(rgb, vec3f(0.299, 0.587, 0.114));
    let chroma = max(red, max(green, blue)) - min(red, min(green, blue));
    let saturation = mix(PALE_SATURATION, STRONG_SATURATION, saturate(chroma * 2.5));
    rgb = saturate(mix(vec3f(luma), rgb, saturation));

    // Darkens what is bright for light text, or brightens what is dark for dark text.
    if (tone >= 0.0) {
        rgb = rgb / (1.0 + tone * luma);
    } else {
        rgb = 1.0 - (1.0 - rgb) / (1.0 - tone * (1.0 - luma));
    }

    // Black and white stay as they are, so there is no haze where nothing is behind the glass.
    let facing = dot(normal, LIGHT);
    rgb += rgb * (1.0 - rgb) * slope * RIM_LIGHT * (0.35 + 0.65 * facing * facing);

    // The lit line follows the real corners. The light falls on the top left one, and leaves at the
    // bottom right.
    let beyond = abs(local) - half_size + corner;
    let inside = corner - length(max(beyond, vec2f(0.0))) - min(max(beyond.x, beyond.y), 0.0);
    let along = input.uv.x + input.uv.y - 1.0;
    let glint = pow(min(abs(along), 1.0), LINE_FALLOFF) * select(1.0, LINE_FAR_SHARE, along > 0.0);
    let strength = saturate(LINE_WIDTH * scale - inside) * (0.25 + 0.75 * glint);
    rgb += strength * (LINE_WHITE + LINE_COLOR * sample_blurred(pixel / effect.a.xy, effect.a.zw));

    rgb += (pixel_noise(pixel) - 0.5) * (3.0 / 255.0);

    return vec4f(saturate(rgb), shape_opacity(input));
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
