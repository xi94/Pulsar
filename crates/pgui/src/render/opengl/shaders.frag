// Every fragment shader of the OpenGL renderer. A program picks one of them by defining PS_MAIN.

layout(origin_upper_left) in vec4 gl_FragCoord;

in vec2 pixel_uv;
in vec4 pixel_color;

// Only particles fill this in. For them, pixel_uv is the place across and along the particle.
in vec2 pixel_shape;

// How much two opposite edges leave of this pixel. The lower one counts.
in vec2 pixel_cover;

out vec4 out_color;

uniform sampler2D image;

float saturate(float x)
{
    return clamp(x, 0.0, 1.0);
}

vec3 saturate(vec3 x)
{
    return clamp(x, 0.0, 1.0);
}

vec4 ps_solid()
{
    return pixel_color;
}

vec4 ps_textured()
{
    return texture(image, pixel_uv) * pixel_color;
}

float rounded_box_distance(vec2 p, vec2 half_size, float radius)
{
    vec2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

layout(std140) uniform ShadowConstants {
    float quad_width;
    float quad_height;
    float corner_radius;
    float blur;
    float line_width;
} shadow;

float approximate_erf(float x)
{
    float magnitude = abs(x);
    float t = 1.0 + (0.278393 + (0.230389 + 0.078108 * magnitude * magnitude) * magnitude) * magnitude;
    t *= t;
    return sign(x) * (1.0 - 1.0 / (t * t));
}

vec4 ps_shadow()
{
    vec2 quad_size = vec2(shadow.quad_width, shadow.quad_height);
    vec2 local = (pixel_uv - 0.5) * quad_size;
    float edge_distance = rounded_box_distance(local, quad_size * 0.5 - shadow.blur, shadow.corner_radius);
    float sigma = max(shadow.blur * 0.5, 0.001);
    float coverage = 0.5 - 0.5 * approximate_erf(edge_distance / (sigma * 1.41421356));

    // A line leaves out what is further inside than its width.
    float inside = 0.5 - 0.5 * approximate_erf((edge_distance + shadow.line_width) / (sigma * 1.41421356));
    coverage -= shadow.line_width > 0.0 ? inside : 0.0;
    return vec4(pixel_color.rgb, pixel_color.a * coverage);
}

// A value from 0 to 1 that looks random and stays the same for a pixel.
float pixel_noise(vec2 pixel)
{
    vec3 p = fract(pixel.xyx * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return fract((p.x + p.y) * p.z);
}

vec3 hsv_to_rgb(float h, float s, float v)
{
    vec3 rgb = saturate(abs(mod(h / 60.0 + vec3(0.0, 4.0, 2.0), 6.0) - 3.0) - 1.0);
    return v * mix(vec3(1.0), rgb, s);
}

vec4 ps_color_picker()
{
    // The hue is spread over two channels, because 256 steps would show.
    float hue = (pixel_color.r * 256.0 + pixel_color.g) / 257.0 * 360.0;
    vec3 rgb = hsv_to_rgb(hue, clamp(pixel_uv.x, 0.0, 1.0), clamp(1.0 - pixel_uv.y, 0.0, 1.0));

    // A little noise hides the steps between the colors that a screen can show.
    rgb += (pixel_noise(gl_FragCoord.xy) - 0.5) / 255.0;
    return vec4(clamp(rgb, 0.0, 1.0), pixel_color.a);
}

layout(std140) uniform BackdropConstants {
    vec2 target_size;
    float intensity;
    float style;
    float pixel_scale;
    float light;
    float grain;
    float shrink;
} backdrop;

const float backdrop_pattern_strength[16] = float[16](0.0, 0.2, 0.035, 0.05, 0.09, 0.08, 0.5, 0.045, 0.04, 0.06, 0.07, 0.14, 0.045, 0.09, 0.055, 0.05);
// The patterns to pick from are stronger than in the window, where there is much more of them to see.
const float backdrop_swatch_intensity = 1.3;
const float backdrop_swatch_code = 8192.0;
const int backdrop_bias_cells = 4096;

float backdrop_hash(vec2 p)
{
    uvec2 q = uvec2(ivec2(p));
    uint h = q.x * 374761393u + q.y * 668265263u;
    h = (h ^ (h >> 13)) * 1274126177u;
    h ^= h >> 16;
    return float(h) / 4294967296.0;
}

// Smooth noise from 0 to 1, followed by how steeply it rises to the right and downwards.
vec3 backdrop_noise(vec2 p)
{
    vec2 i = floor(p);
    vec2 f = p - i;
    vec2 s = f * f * (3.0 - 2.0 * f);
    vec2 rise = 6.0 * f * (1.0 - f);

    float a = backdrop_hash(i);
    float b = backdrop_hash(i + vec2(1.0, 0.0));
    float c = backdrop_hash(i + vec2(0.0, 1.0));
    float d = backdrop_hash(i + vec2(1.0, 1.0));
    float twist = a - b - c + d;

    return vec3(a + (b - a) * s.x + (c - a) * s.y + twist * s.x * s.y,
                  (b - a + twist * s.y) * rise.x,
                  (c - a + twist * s.x) * rise.y);
}

int backdrop_wrap(int a, int b)
{
    return int(uint(a + b * backdrop_bias_cells) % uint(b));
}

int backdrop_floor_div(int a, int b)
{
    return int(uint(a + b * backdrop_bias_cells) / uint(b)) - backdrop_bias_cells;
}

int backdrop_spacing(float logical, float scale)
{
    return max(int(roundEven(logical * scale)), 2);
}

// How far each pixel is into its cell of a pattern that repeats.
vec2 backdrop_repeat(vec2 p, vec2 cell)
{
    return p - cell * floor(p / cell);
}

// How much of a pixel a line covers whose middle is this far away.
float backdrop_line(float distance, float width)
{
    return saturate(width * 0.5 + 0.5 - abs(distance));
}

// Two thin wires twisted around each other, which meet where a barb sits. `along` is the distance
// from the barb along the wire, and `across` the distance to its side. The space between two barbs is a
// whole number of half turns, so that the wires meet up again.
float backdrop_twisted_wire(float along, float across, float scale)
{
    float half_width = 0.95;
    float turn = 6.2831853 / 20.0;
    float opening = 0.5;

    // The wires part a little outside the barb.
    float swing = 2.5 * clamp((abs(along) - 6.0) / 7.0, 0.0, 1.0);
    float height = swing * sin(along * turn);
    float lean = swing * turn * cos(along * turn);
    float stretch = sqrt(1.0 + lean * lean);
    float rising = abs(across - height) / stretch - half_width;
    float falling = abs(across + height) / stretch - half_width;

    // The wires take turns lying on top, and the lower one stops short of the upper one.
    float upper = lean > 0.0 ? rising : falling;
    float lower = lean > 0.0 ? falling : rising;
    float hidden = clamp((upper - opening) * scale, 0.0, 1.0);
    return max(clamp(0.5 - upper * scale, 0.0, 1.0), clamp(0.5 - lower * scale, 0.0, 1.0) * hidden);
}

// A fence of barbed wire in diamonds, with a barb like a star on every crossing.
float backdrop_barbed_wire(vec2 q, float scale)
{
    float spacing = 70.0;
    float spike = 12.5;
    float spike_width = 2.0;

    // From here on the wires run along the two axes, with the crossing in the middle.
    vec2 cell = vec2(spacing, spacing);
    vec2 slanted = vec2(q.x + q.y, q.y - q.x) * 0.7071068 / scale;
    vec2 place = backdrop_repeat(slanted, cell) - cell * 0.5;
    float wires = max(backdrop_twisted_wire(place.x, place.y, scale), backdrop_twisted_wire(place.y, place.x, scale));

    // The four spikes point between the wires and get thinner towards their ends.
    vec2 corner = abs(place);
    float outward = clamp((corner.x + corner.y) / (2.0 * spike), 0.0, 1.0);
    float barb = length(corner - vec2(spike, spike) * outward) - spike_width * (1.0 - outward);
    float around = clamp((barb - 1.4) * scale + 0.5, 0.0, 1.0);

    return max(wires * around, clamp(0.5 - barb * scale, 0.0, 1.0));
}

// A checkerboard. Two squares together take an even number of pixels, which keeps the edges sharp.
float backdrop_checker(vec2 q, float scale)
{
    float strength = 0.45;
    float pair = floor(24.0 * scale + 0.5) * 2.0;

    // How deep a pixel lies in a square of its column and of its row.
    vec2 depth = (0.25 - abs(fract(q / pair + 0.25) - 0.5)) * pair;
    vec2 inside = clamp(depth + 0.5, 0.0, 1.0);

    return strength * (inside.x + inside.y - 2.0 * inside.x * inside.y);
}

// Bricks laid in a zigzag, four times as long as they are wide.
float backdrop_herringbone(vec2 q, float scale, float line_width)
{
    float width = 13.0 * scale;
    float slant = 0.7071068;

    vec2 place = vec2(q.x + q.y, q.y - q.x) * slant / width;
    vec2 cell = floor(place);
    vec2 within = place - cell;

    // Along a row of cells, four belong to a brick that lies and the next four to bricks that stand.
    float part = backdrop_repeat(vec2(cell.x - cell.y, 0.0), vec2(8.0, 1.0)).x;
    float along = part + within.x;
    float across = within.y;
    if (part > 3.5) {
        along = 7.0 - part + within.y;
        across = within.x;
    }

    float edge = min(min(along, 4.0 - along), min(across, 1.0 - across));
    return backdrop_line(edge * width, line_width);
}

float backdrop_dots(ivec2 p, float scale, int stroke)
{
    int spacing = backdrop_spacing(24.0, scale);
    return backdrop_wrap(p.x, spacing) < stroke && backdrop_wrap(p.y, spacing) < stroke ? 1.0 : 0.0;
}

float backdrop_grid(ivec2 p, float scale)
{
    int spacing = backdrop_spacing(40.0, scale);
    return backdrop_wrap(p.x, spacing) == 0 || backdrop_wrap(p.y, spacing) == 0 ? 1.0 : 0.0;
}

float backdrop_lines(ivec2 p, float scale, int stroke)
{
    return backdrop_wrap(p.x + p.y, backdrop_spacing(10.0, scale)) < stroke ? 1.0 : 0.0;
}

// Round dots, with every other row moved by half a step.
float backdrop_polka(ivec2 p, float scale)
{
    int spacing = backdrop_spacing(28.0, scale);
    int row = backdrop_floor_div(p.y, spacing);
    int offset = backdrop_wrap(row, 2) == 1 ? spacing >> 1 : 0;
    int column = backdrop_floor_div(p.x - offset, spacing);
    vec2 center = vec2(column * spacing + offset, row * spacing) + float(spacing) * 0.5;

    return saturate(2.0 * scale + 0.5 - length(vec2(p) - center));
}

// The contour lines of a map. How steep the ground is decides how wide a line gets, so that all of
// them look equally thin.
float backdrop_topography(ivec2 p, float scale)
{
    float size = 170.0 * scale;
    vec2 place = vec2(p) / size;

    vec3 hills = backdrop_noise(place) * 0.65;
    vec3 bumps = backdrop_noise(place * 2.1 + vec2(5.2, 1.3)) * 0.35;
    float height = (hills.x + bumps.x) * 8.0;
    vec2 slope = (hills.yz + bumps.yz * 2.1) * 8.0 / size;

    float contour = min(fract(height), 1.0 - fract(height)) / max(length(slope), 0.00001);
    return saturate(1.0 - contour / 0.9);
}

// Stars in loose clusters, a few of them larger and soft, with fainter dust in between.
float backdrop_starfield(ivec2 p, float scale)
{
    int spacing = backdrop_spacing(14.0, scale);
    ivec2 star_cell = ivec2(backdrop_floor_div(p.x, spacing), backdrop_floor_div(p.y, spacing));
    vec2 cell = vec2(star_cell);
    vec2 jitter = vec2(backdrop_hash(cell + vec2(9.0, 0.0)), backdrop_hash(cell + vec2(0.0, 9.0)));
    ivec2 star = star_cell * spacing + 1 + ivec2(jitter * float(max(spacing - 3, 1)));

    float seed = backdrop_hash(cell + vec2(5.0, 3.0));
    float away = length(vec2(p - star));
    float sigma = max(0.5 * scale, 0.35);
    float shape = seed > 0.9 ? exp(-away * away / (2.0 * sigma * sigma)) : (away < 0.5 ? 1.0 : 0.0);

    float cluster = backdrop_noise(cell / 7.0 + vec2(3.1, 7.7)).x;
    bool has_star = backdrop_hash(cell) < 0.07 + 0.12 * cluster * cluster;
    float stars = has_star ? shape * (0.3 + 0.7 * seed * seed) : 0.0;

    int dust_spacing = backdrop_spacing(9.0, scale);
    ivec2 dust_cell = ivec2(backdrop_floor_div(p.x, dust_spacing), backdrop_floor_div(p.y, dust_spacing));
    vec2 key = vec2(dust_cell) + vec2(101.0, 57.0);
    vec2 dust_jitter = vec2(backdrop_hash(key + vec2(9.0, 0.0)), backdrop_hash(key + vec2(0.0, 9.0)));
    ivec2 speck = dust_cell * dust_spacing + ivec2(dust_jitter * float(dust_spacing));
    bool has_dust = p == speck && backdrop_hash(key) < 0.2;
    float dust = has_dust ? 0.12 + 0.12 * backdrop_hash(key + vec2(5.0, 3.0)) : 0.0;

    return max(stars, dust);
}

float backdrop_scanlines(ivec2 p, float scale, int stroke)
{
    return backdrop_wrap(p.y, backdrop_spacing(3.0, scale)) < stroke ? 1.0 : 0.0;
}

float backdrop_crosshatch(ivec2 p, float scale, int stroke)
{
    int spacing = backdrop_spacing(14.0, scale);
    return backdrop_wrap(p.x + p.y, spacing) < stroke || backdrop_wrap(p.x - p.y, spacing) < stroke ? 1.0 : 0.0;
}

float backdrop_waves(vec2 q, float scale, float line_width)
{
    float turn = 6.2831853 / (56.0 * scale);
    float height = 5.0 * scale;
    float spacing = 20.0 * scale;
    float slope = height * turn * cos(q.x * turn);
    float offset = backdrop_repeat(vec2(0.0, q.y + height * sin(q.x * turn)), vec2(1.0, spacing)).y;

    return backdrop_line((offset - spacing * 0.5) / sqrt(1.0 + slope * slope), line_width);
}

float backdrop_triangles(vec2 q, float scale, float line_width)
{
    float height = 34.0 * scale;
    vec3 axes = vec3(q.y, q.y * 0.5 + q.x * 0.8660254, q.y * 0.5 - q.x * 0.8660254) / height;
    vec3 edges = abs(fract(axes + 0.5) - 0.5) * height;

    return backdrop_line(min(edges.x, min(edges.y, edges.z)), line_width);
}

// Rows of circles, each of which covers the lower half of the row above it. The lowest circle that
// reaches a pixel is the one to be seen there.
float backdrop_scales(vec2 q, float scale, float line_width)
{
    float radius = 26.0 * scale;
    float first_row = floor(q.y / (radius * 0.5));
    float distance = radius;
    for (int index = 0; index < 4; ++index) {
        float row = first_row + 2.0 - float(index);
        float shift = backdrop_repeat(vec2(row, 0.0), vec2(2.0, 1.0)).x * radius;
        float across = backdrop_repeat(vec2(q.x - shift, 0.0), vec2(2.0 * radius, 1.0)).x - radius;
        float reach = length(vec2(across, q.y - row * radius * 0.5));

        if (reach < radius) {
            distance = reach;
            break;
        }
    }

    float edge = backdrop_line(radius - line_width * 0.5 - distance, line_width);
    float arcs = max(backdrop_line(radius * 0.7 - distance, line_width),
                     backdrop_line(radius * 0.4 - distance, line_width));

    return max(edge, arcs * 0.7);
}

float backdrop_bricks(ivec2 p, float scale, int stroke)
{
    int height = backdrop_spacing(18.0, scale);
    int width = backdrop_spacing(44.0, scale);
    int shift = backdrop_wrap(backdrop_floor_div(p.y, height), 2) == 1 ? width >> 1 : 0;

    return backdrop_wrap(p.y, height) < stroke || backdrop_wrap(p.x - shift, width) < stroke ? 1.0 : 0.0;
}

// How much of the pattern `style` there is at a pixel, from 0 to 1.
float backdrop_pattern(vec2 pixel, vec2 origin, float scale, int style)
{
    int stroke = max(int(roundEven(scale)), 1);
    float line_width = max(scale, 1.0);
    ivec2 p = ivec2(floor(pixel)) - ivec2(origin);
    vec2 q = vec2(p);

    float pattern = 0.0;
    switch (style) {
        case 1: pattern = backdrop_dots(p, scale, stroke); break;
        case 2: pattern = backdrop_grid(p, scale); break;
        case 3: pattern = backdrop_lines(p, scale, stroke); break;
        case 4: pattern = backdrop_polka(p, scale); break;
        case 5: pattern = backdrop_topography(p, scale); break;
        case 6: pattern = backdrop_starfield(p, scale); break;
        case 7: pattern = backdrop_scanlines(p, scale, stroke); break;
        case 8: pattern = backdrop_crosshatch(p, scale, stroke); break;
        case 9: pattern = backdrop_barbed_wire(q, scale); break;
        case 10: pattern = backdrop_waves(q, scale, line_width); break;
        case 11: pattern = backdrop_checker(q, scale); break;
        case 12: pattern = backdrop_triangles(q, scale, line_width); break;
        case 13: pattern = backdrop_herringbone(q, scale, line_width); break;
        case 14: pattern = backdrop_scales(q, scale, line_width); break;
        case 15: pattern = backdrop_bricks(p, scale, stroke); break;
    }

    return pattern;
}

// The window's background, at its real size or smaller. A smaller one averages what falls into each of
// its pixels, like a picture of the window would, and makes up for lines that got thinner than a pixel.
//
// A pattern swatch is a small background with another pattern. It has its style in u, in steps of the
// swatch code, with its center in pixels added on, where the center of the window goes. Any other
// background only has the place it starts at, which is zero for the window itself.
vec4 backdrop_color()
{
    bool swatch = pixel_uv.x > backdrop_swatch_code * 0.5;
    int swatch_style = int(pixel_uv.x / backdrop_swatch_code) - 1;
    int style = clamp(swatch ? swatch_style : int(backdrop.style + 0.5), 0, 15);

    vec2 size = backdrop.target_size;
    vec2 center = floor(size * 0.5);
    vec2 swatch_center = vec2(pixel_uv.x - float(swatch_style + 1) * backdrop_swatch_code, pixel_uv.y);
    vec2 start = swatch ? swatch_center - center * backdrop.shrink : pixel_uv;
    vec2 pixel = (gl_FragCoord.xy - start) / backdrop.shrink;

    float scale = max(backdrop.pixel_scale, 0.5);
    float pattern = 0.0;
    if (backdrop.shrink >= 1.0) {
        pattern = backdrop_pattern(pixel, center, scale, style);
    } else {
        for (int index = 0; index < 16; ++index) {
            vec2 sample_offset = (vec2(index & 3, index >> 2) - 1.5) * 0.25 / backdrop.shrink;
            pattern += backdrop_pattern(pixel + sample_offset, center, scale, style) / 16.0;
        }

        // Dots and stars get smaller in both directions, and lines only in one. A checkerboard
        // stays as bright as it is.
        bool is_points = style == 1 || style == 6;
        bool is_area = style == 11;
        float thinner = is_points ? backdrop.shrink * backdrop.shrink : backdrop.shrink;
        pattern = min(pattern / (is_area ? 1.0 : thinner), 1.0);
    }

    float shown = swatch ? backdrop_swatch_intensity : backdrop.intensity;
    float light = saturate(1.0 - (pixel.y + size.y * 0.2) / (size.y * 1.3));
    vec3 ink = vec3(dot(pixel_color.rgb, vec3(0.299, 0.587, 0.114)) > 0.5 ? 0.0 : 1.0);

    vec3 rgb = pixel_color.rgb;
    rgb = mix(rgb, vec3(1.0), light * 0.07 * backdrop.light);
    rgb = mix(rgb, ink, pattern * backdrop_pattern_strength[style] * shown);
    rgb += (pixel_noise(gl_FragCoord.xy) - 0.5) * (10.5 / 255.0) * backdrop.grain;

    return vec4(saturate(rgb), pixel_color.a);
}

vec4 ps_backdrop()
{
    return backdrop_color();
}

layout(std140) uniform BlurConstants {
    vec2 target_size;
    vec2 texel_step;

    // Only for liquid glass, in physical pixels. The radii go clockwise from the top left.
    vec2 lens_size;
    float lens_depth;
    float lens_tone;
    vec4 lens_radii;
    // The number of physical pixels in a logical one.
    float lens_scale;
} blur;

// Reads the blurred level as a cubic B-spline in four bilinear taps. Plain bilinear stretched over
// many pixels shows the level's texels as blocks, and the spline is smooth across them.
vec3 sample_blurred(vec2 uv)
{
    vec2 coord = uv / blur.texel_step - 0.5;
    vec2 base = floor(coord);
    vec2 f = coord - base;
    vec2 f2 = f * f;
    vec2 f3 = f2 * f;
    vec2 w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    vec2 w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    vec2 w3 = f3 / 6.0;
    vec2 g0 = w0 + w1;
    vec2 g1 = 1.0 - g0;
    vec2 t0 = (base - 0.5 + w1 / g0) * blur.texel_step;
    vec2 t1 = (base + 1.5 + w3 / g1) * blur.texel_step;

    return (texture(image, t0).rgb * g0.x + texture(image, vec2(t1.x, t0.y)).rgb * g1.x) * g0.y +
           (texture(image, vec2(t0.x, t1.y)).rgb * g0.x + texture(image, t1).rgb * g1.x) * g1.y;
}

// The blurred picture at a pixel that is counted from the top left.
vec3 blurred_at(vec2 pixel)
{
    return sample_blurred(vec2(pixel.x, blur.target_size.y - pixel.y) / blur.target_size);
}

vec4 ps_backdrop_blur()
{
    vec3 rgb = blurred_at(gl_FragCoord.xy);
    float luma = dot(rgb, vec3(0.299, 0.587, 0.114));
    rgb = mix(vec3(luma), rgb, 1.15) + (pixel_noise(gl_FragCoord.xy) - 0.5) * (4.0 / 255.0);
    return vec4(saturate(rgb), pixel_color.a);
}

// Liquid glass. Its rim works like a lens: it shows what is further inside, more so towards the edge,
// and the colours part a little on the way. The very edge catches the light at two corners, in the
// colours of what is behind it. The middle is flat and stays clear.
vec4 ps_liquid_glass()
{
    const float max_pull = 2.2;
    const float max_pull_share = 0.9;
    const float dispersion = 0.05;
    const float strong_saturation = 1.7;
    const float pale_saturation = 0.7;
    const float rim_light = 0.9;
    const float line_width = 1.2;
    const float line_white = 0.1;
    const float line_color = 0.95;
    const float line_falloff = 1.6;
    const float line_far_share = 0.62;
    const vec2 light = vec2(0.55, 0.835);

    vec2 local = (pixel_uv - 0.5) * blur.lens_size;
    vec2 half_size = blur.lens_size * 0.5;
    float shorter_half = min(half_size.x, half_size.y);

    // How far this pixel is into the rim, from 0 in the middle to 1 at the edge. The rim has the shape
    // of the real corner at the edge and gets rounder further in, so nothing of the corner is left out
    // and there is no crease on the diagonal.
    float corner = local.x < 0.0 ? (local.y < 0.0 ? blur.lens_radii.x : blur.lens_radii.w)
                                 : (local.y < 0.0 ? blur.lens_radii.y : blur.lens_radii.z);
    float bend = min(max(corner, blur.lens_depth), shorter_half);
    vec2 outward = max(abs(local) - half_size + bend, 0.0) / bend;
    vec2 normal = outward / max(length(outward), 0.0001) * sign(local);

    // Where the real corner crosses the diagonal. A square one does so at 1.
    float crossing = 1.0 - (1.0 - sqrt(0.5)) * min(corner / bend, 1.0);
    float crossing_squared = crossing * crossing;
    float squareness = (2.0 * crossing_squared - 1.0) / (crossing_squared * crossing_squared);

    vec2 squared = outward * outward;
    float reach = sqrt(saturate(squared.x + squared.y - squareness * squared.x * squared.y));
    float edge = saturate(1.0 + (reach - 1.0) * bend / blur.lens_depth);

    // The rim starts so gently that nobody sees where.
    float slope = edge * edge * edge;
    vec2 pull = -normal * slope * min(blur.lens_depth * max_pull, shorter_half * max_pull_share);

    vec2 pixel = gl_FragCoord.xy;
    vec3 rgb;
    rgb.r = blurred_at(pixel + pull * (1.0 - dispersion)).r;
    rgb.g = blurred_at(pixel + pull).g;
    rgb.b = blurred_at(pixel + pull * (1.0 + dispersion)).b;

    // Strong colours get stronger. Pale ones lose what is left of theirs, or cream would turn brown
    // once it is darkened.
    const vec3 luma_weights = vec3(0.299, 0.587, 0.114);
    float luma = dot(rgb, luma_weights);
    float chroma = max(rgb.r, max(rgb.g, rgb.b)) - min(rgb.r, min(rgb.g, rgb.b));
    float saturation = mix(pale_saturation, strong_saturation, saturate(chroma * 2.5));
    rgb = saturate(mix(vec3(luma, luma, luma), rgb, saturation));

    // Darkens what is bright for light text, or brightens what is dark for dark text.
    rgb = blur.lens_tone >= 0.0 ? rgb / (1.0 + blur.lens_tone * luma)
                      : 1.0 - (1.0 - rgb) / (1.0 - blur.lens_tone * (1.0 - luma));

    // Black and white stay as they are, so there is no haze where nothing is behind the glass.
    float facing = dot(normal, light);
    rgb += rgb * (1.0 - rgb) * slope * rim_light * (0.35 + 0.65 * facing * facing);

    // The lit line follows the real corners. The light falls on the top left one, and leaves at the
    // bottom right.
    vec2 beyond = abs(local) - half_size + corner;
    float inside = corner - length(max(beyond, 0.0)) - min(max(beyond.x, beyond.y), 0.0);
    float along = pixel_uv.x + pixel_uv.y - 1.0;
    float glint = pow(min(abs(along), 1.0), line_falloff) * (along > 0.0 ? line_far_share : 1.0);
    float strength = saturate(line_width * blur.lens_scale - inside) * (0.25 + 0.75 * glint);
    rgb += strength * (line_white + line_color * blurred_at(pixel));

    rgb += (pixel_noise(pixel) - 0.5) * (3.0 / 255.0);

    return vec4(saturate(rgb), pixel_color.a);
}

// Halves its source through five taps, a small tent rather than a box, so fine detail does not alias
// into the level below.
vec4 ps_downsample()
{
    vec2 diagonal = vec2(blur.texel_step.x, -blur.texel_step.y);
    vec4 sum = texture(image, pixel_uv) * 4.0;
    sum += texture(image, pixel_uv - blur.texel_step) + texture(image, pixel_uv + blur.texel_step);
    sum += texture(image, pixel_uv - diagonal) + texture(image, pixel_uv + diagonal);
    return sum * 0.125;
}

vec4 ps_blur()
{
    const float offsets[4] = float[4](0.0, 1.411764706, 3.294117647, 5.176470588);
    const float weights[4] = float[4](0.196482550, 0.296906965, 0.094470398, 0.010381362);

    vec4 sum = texture(image, pixel_uv) * weights[0];
    for (int i = 1; i < 4; i++) {
        sum += texture(image, pixel_uv + blur.texel_step * offsets[i]) * weights[i];
        sum += texture(image, pixel_uv - blur.texel_step * offsets[i]) * weights[i];
    }

    return sum;
}

vec4 ps_snow()
{
    // No flake is round, and each one is uneven in its own way.
    float angle = atan(pixel_uv.y, pixel_uv.x);
    float bumps = sin(angle * 3.0 + pixel_shape.y) * 0.6 + sin(angle * 5.0 + pixel_shape.y * 2.0) * 0.4;
    float reach = length(pixel_uv) * (1.12 + 0.12 * bumps);

    float edge = saturate((1.0 - reach) / (1.0 - pixel_shape.x));
    return vec4(pixel_color.rgb, pixel_color.a * edge * edge * (3.0 - 2.0 * edge));
}

// The trail that a drop leaves while the eye follows: soft at both ends, and brighter toward the head.
vec4 ps_rain()
{
    const float head_share = 0.14;
    const float tail_share = 0.6;

    float toward_head = saturate(pixel_uv.y * 0.5 + 0.5);
    float tail = smoothstep(0.0, tail_share, toward_head) * (0.55 + 0.45 * toward_head);
    float head = smoothstep(0.0, 1.0, (1.0 - toward_head) / head_share);
    float across = smoothstep(0.0, 1.0, 1.0 - abs(pixel_uv.x));
    return vec4(pixel_color.rgb, pixel_color.a * across * tail * head);
}

void main()
{
    out_color = PS_MAIN();
    out_color.a *= saturate(min(pixel_cover.x, pixel_cover.y));
}
