// Every shader of the Direct3D renderer. The build script compiles each entry point on its own.
//
// b0 holds the viewport. b1 holds three vectors that each effect reads in its own way. A layout here
// describes as many of those 48 bytes as its shaders read.

cbuffer ViewportConstants : register(b0) {
    float2 viewport_size;
    float2 viewport_padding;
};

Texture2D image : register(t0);
SamplerState image_sampler : register(s0);

struct VertexInput {
    float2 position : POSITION;
    float2 uv : TEXCOORD0;
    float4 color : COLOR0;
    float2 cover : COVER0;
};

struct PixelInput {
    float4 position : SV_POSITION;
    float2 uv : TEXCOORD0;
    float4 color : COLOR0;
    float2 cover : COVER0;
};

PixelInput vs_main(VertexInput input)
{
    PixelInput output;
    float2 ndc = float2(input.position.x / viewport_size.x * 2.0 - 1.0,
                        1.0 - input.position.y / viewport_size.y * 2.0);
    output.position = float4(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    output.cover = input.cover;
    return output;
}

// The opacity of a shape at this pixel, which its edges may only touch.
float shape_opacity(PixelInput input)
{
    return input.color.a * saturate(min(input.cover.x, input.cover.y));
}

float4 ps_solid(PixelInput input) : SV_TARGET
{
    return float4(input.color.rgb, shape_opacity(input));
}

float4 ps_textured(PixelInput input) : SV_TARGET
{
    return image.Sample(image_sampler, input.uv) * float4(input.color.rgb, shape_opacity(input));
}

float rounded_box_distance(float2 p, float2 half_size, float radius)
{
    float2 q = abs(p) - half_size + radius;
    return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;
}

cbuffer ShadowConstants : register(b1) {
    float shadow_quad_width;
    float shadow_quad_height;
    float shadow_corner_radius;
    float shadow_blur;
    float shadow_line_width;
    float3 shadow_padding;
};

float approximate_erf(float x)
{
    float magnitude = abs(x);
    float t = 1.0 + (0.278393 + (0.230389 + 0.078108 * magnitude * magnitude) * magnitude) * magnitude;
    t *= t;
    return sign(x) * (1.0 - 1.0 / (t * t));
}

float4 ps_shadow(PixelInput input) : SV_TARGET
{
    float2 quad_size = float2(shadow_quad_width, shadow_quad_height);
    float2 local = (input.uv - 0.5) * quad_size;
    float edge_distance = rounded_box_distance(local, quad_size * 0.5 - shadow_blur, shadow_corner_radius);
    float sigma = max(shadow_blur * 0.5, 0.001);
    float coverage = 0.5 - 0.5 * approximate_erf(edge_distance / (sigma * 1.41421356));

    // A line leaves out what is further inside than its width.
    float inside = 0.5 - 0.5 * approximate_erf((edge_distance + shadow_line_width) / (sigma * 1.41421356));
    coverage -= shadow_line_width > 0.0 ? inside : 0.0;
    return float4(input.color.rgb, input.color.a * coverage);
}

// A value from 0 to 1 that looks random and stays the same for a pixel.
float pixel_noise(float2 pixel)
{
    float3 p = frac(pixel.xyx * 0.1031);
    p += dot(p, p.yzx + 33.33);
    return frac((p.x + p.y) * p.z);
}

float3 hsv_to_rgb(float h, float s, float v)
{
    float3 rgb = saturate(abs(fmod(h / 60.0 + float3(0.0, 4.0, 2.0), 6.0) - 3.0) - 1.0);
    return v * lerp(float3(1.0, 1.0, 1.0), rgb, s);
}

float4 ps_color_picker(PixelInput input) : SV_TARGET
{
    // The hue is spread over two channels, because 256 steps would show.
    float hue = (input.color.r * 256.0 + input.color.g) / 257.0 * 360.0;
    float3 rgb = hsv_to_rgb(hue, saturate(input.uv.x), saturate(1.0 - input.uv.y));

    // A little noise hides the steps between the colors that a screen can show.
    rgb += (pixel_noise(input.position.xy) - 0.5) / 255.0;
    return float4(saturate(rgb), shape_opacity(input));
}

cbuffer BackdropConstants : register(b1) {
    float2 backdrop_target_size;
    float backdrop_intensity;
    float backdrop_style;
    float backdrop_pixel_scale;
    float backdrop_light;
    float backdrop_grain;
    float backdrop_shrink;
};

static const float backdrop_pattern_strength[16] = {0.0, 0.2, 0.035, 0.05, 0.09, 0.08, 0.5, 0.045, 0.04, 0.06, 0.07, 0.14, 0.045, 0.09, 0.055, 0.05};
// The patterns to pick from are stronger than in the window, where there is much more of them to see.
static const float backdrop_swatch_intensity = 1.3;
static const float backdrop_swatch_code = 8192.0;

float backdrop_hash(float2 p)
{
    uint2 q = asuint(int2(p));
    uint h = q.x * 374761393u + q.y * 668265263u;
    h = (h ^ (h >> 13)) * 1274126177u;
    h ^= h >> 16;
    return h / 4294967296.0;
}

// Smooth noise from 0 to 1, followed by how steeply it rises to the right and downwards.
float3 backdrop_noise(float2 p)
{
    float2 i = floor(p);
    float2 f = p - i;
    float2 s = f * f * (3.0 - 2.0 * f);
    float2 rise = 6.0 * f * (1.0 - f);

    float a = backdrop_hash(i);
    float b = backdrop_hash(i + float2(1.0, 0.0));
    float c = backdrop_hash(i + float2(0.0, 1.0));
    float d = backdrop_hash(i + float2(1.0, 1.0));
    float twist = a - b - c + d;

    return float3(a + (b - a) * s.x + (c - a) * s.y + twist * s.x * s.y,
                  (b - a + twist * s.y) * rise.x,
                  (c - a + twist * s.x) * rise.y);
}

static const int backdrop_bias_cells = 4096;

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
    return max((int)round(logical * scale), 2);
}

// How far each pixel is into its cell of a pattern that repeats.
float2 backdrop_repeat(float2 p, float2 cell)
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
    float swing = 2.5 * saturate((abs(along) - 6.0) / 7.0);
    float height = swing * sin(along * turn);
    float lean = swing * turn * cos(along * turn);
    float stretch = sqrt(1.0 + lean * lean);
    float rising = abs(across - height) / stretch - half_width;
    float falling = abs(across + height) / stretch - half_width;

    // The wires take turns lying on top, and the lower one stops short of the upper one.
    float upper = lean > 0.0 ? rising : falling;
    float lower = lean > 0.0 ? falling : rising;
    float hidden = saturate((upper - opening) * scale);
    return max(saturate(0.5 - upper * scale), saturate(0.5 - lower * scale) * hidden);
}

// A fence of barbed wire in diamonds, with a barb like a star on every crossing.
float backdrop_barbed_wire(float2 q, float scale)
{
    float spacing = 70.0;
    float spike = 12.5;
    float spike_width = 2.0;

    // From here on the wires run along the two axes, with the crossing in the middle.
    float2 cell = float2(spacing, spacing);
    float2 slanted = float2(q.x + q.y, q.y - q.x) * 0.7071068 / scale;
    float2 place = backdrop_repeat(slanted, cell) - cell * 0.5;
    float wires = max(backdrop_twisted_wire(place.x, place.y, scale), backdrop_twisted_wire(place.y, place.x, scale));

    // The four spikes point between the wires and get thinner towards their ends.
    float2 corner = abs(place);
    float outward = saturate((corner.x + corner.y) / (2.0 * spike));
    float barb = length(corner - float2(spike, spike) * outward) - spike_width * (1.0 - outward);
    float around = saturate((barb - 1.4) * scale + 0.5);

    return max(wires * around, saturate(0.5 - barb * scale));
}

// A checkerboard. Two squares together take an even number of pixels, which keeps the edges sharp.
float backdrop_checker(float2 q, float scale)
{
    float strength = 0.45;
    float pair = floor(24.0 * scale + 0.5) * 2.0;

    // How deep a pixel lies in a square of its column and of its row.
    float2 depth = (0.25 - abs(frac(q / pair + 0.25) - 0.5)) * pair;
    float2 inside = saturate(depth + 0.5);

    return strength * (inside.x + inside.y - 2.0 * inside.x * inside.y);
}

// Bricks laid in a zigzag, four times as long as they are wide.
float backdrop_herringbone(float2 q, float scale, float line_width)
{
    float width = 13.0 * scale;
    float slant = 0.7071068;

    float2 place = float2(q.x + q.y, q.y - q.x) * slant / width;
    float2 cell = floor(place);
    float2 within = place - cell;

    // Along a row of cells, four belong to a brick that lies and the next four to bricks that stand.
    float part = backdrop_repeat(float2(cell.x - cell.y, 0.0), float2(8.0, 1.0)).x;
    float along = part + within.x;
    float across = within.y;
    if (part > 3.5) {
        along = 7.0 - part + within.y;
        across = within.x;
    }

    float edge = min(min(along, 4.0 - along), min(across, 1.0 - across));
    return backdrop_line(edge * width, line_width);
}

float backdrop_dots(int2 p, float scale, int stroke)
{
    int spacing = backdrop_spacing(24.0, scale);
    return backdrop_wrap(p.x, spacing) < stroke && backdrop_wrap(p.y, spacing) < stroke ? 1.0 : 0.0;
}

float backdrop_grid(int2 p, float scale)
{
    int spacing = backdrop_spacing(40.0, scale);
    return backdrop_wrap(p.x, spacing) == 0 || backdrop_wrap(p.y, spacing) == 0 ? 1.0 : 0.0;
}

float backdrop_lines(int2 p, float scale, int stroke)
{
    return backdrop_wrap(p.x + p.y, backdrop_spacing(10.0, scale)) < stroke ? 1.0 : 0.0;
}

// Round dots, with every other row moved by half a step.
float backdrop_polka(int2 p, float scale)
{
    int spacing = backdrop_spacing(28.0, scale);
    int row = backdrop_floor_div(p.y, spacing);
    int offset = backdrop_wrap(row, 2) == 1 ? spacing >> 1 : 0;
    int column = backdrop_floor_div(p.x - offset, spacing);
    float2 center = float2(column * spacing + offset, row * spacing) + spacing * 0.5;

    return saturate(2.0 * scale + 0.5 - length(float2(p) - center));
}

// The contour lines of a map. How steep the ground is decides how wide a line gets, so that all of
// them look equally thin.
float backdrop_topography(int2 p, float scale)
{
    float size = 170.0 * scale;
    float2 place = float2(p) / size;

    float3 hills = backdrop_noise(place) * 0.65;
    float3 bumps = backdrop_noise(place * 2.1 + float2(5.2, 1.3)) * 0.35;
    float height = (hills.x + bumps.x) * 8.0;
    float2 slope = (hills.yz + bumps.yz * 2.1) * 8.0 / size;

    float contour = min(frac(height), 1.0 - frac(height)) / max(length(slope), 0.00001);
    return saturate(1.0 - contour / 0.9);
}

// Stars in loose clusters, a few of them larger and soft, with fainter dust in between.
float backdrop_starfield(int2 p, float scale)
{
    int spacing = backdrop_spacing(14.0, scale);
    int2 star_cell = int2(backdrop_floor_div(p.x, spacing), backdrop_floor_div(p.y, spacing));
    float2 cell = float2(star_cell);
    float2 jitter = float2(backdrop_hash(cell + float2(9.0, 0.0)), backdrop_hash(cell + float2(0.0, 9.0)));
    int2 star = star_cell * spacing + 1 + int2(jitter * max(spacing - 3, 1));

    float seed = backdrop_hash(cell + float2(5.0, 3.0));
    float away = length(float2(p - star));
    float sigma = max(0.5 * scale, 0.35);
    float shape = seed > 0.9 ? exp(-away * away / (2.0 * sigma * sigma)) : (away < 0.5 ? 1.0 : 0.0);

    float cluster = backdrop_noise(cell / 7.0 + float2(3.1, 7.7)).x;
    bool has_star = backdrop_hash(cell) < 0.07 + 0.12 * cluster * cluster;
    float stars = has_star ? shape * (0.3 + 0.7 * seed * seed) : 0.0;

    int dust_spacing = backdrop_spacing(9.0, scale);
    int2 dust_cell = int2(backdrop_floor_div(p.x, dust_spacing), backdrop_floor_div(p.y, dust_spacing));
    float2 key = float2(dust_cell) + float2(101.0, 57.0);
    float2 dust_jitter = float2(backdrop_hash(key + float2(9.0, 0.0)), backdrop_hash(key + float2(0.0, 9.0)));
    int2 speck = dust_cell * dust_spacing + int2(dust_jitter * dust_spacing);
    bool has_dust = all(p == speck) && backdrop_hash(key) < 0.2;
    float dust = has_dust ? 0.12 + 0.12 * backdrop_hash(key + float2(5.0, 3.0)) : 0.0;

    return max(stars, dust);
}

float backdrop_scanlines(int2 p, float scale, int stroke)
{
    return backdrop_wrap(p.y, backdrop_spacing(3.0, scale)) < stroke ? 1.0 : 0.0;
}

float backdrop_crosshatch(int2 p, float scale, int stroke)
{
    int spacing = backdrop_spacing(14.0, scale);
    return backdrop_wrap(p.x + p.y, spacing) < stroke || backdrop_wrap(p.x - p.y, spacing) < stroke ? 1.0 : 0.0;
}

float backdrop_waves(float2 q, float scale, float line_width)
{
    float turn = 6.2831853 / (56.0 * scale);
    float height = 5.0 * scale;
    float spacing = 20.0 * scale;
    float slope = height * turn * cos(q.x * turn);
    float offset = backdrop_repeat(float2(0.0, q.y + height * sin(q.x * turn)), float2(1.0, spacing)).y;

    return backdrop_line((offset - spacing * 0.5) / sqrt(1.0 + slope * slope), line_width);
}

float backdrop_triangles(float2 q, float scale, float line_width)
{
    float height = 34.0 * scale;
    float3 axes = float3(q.y, q.y * 0.5 + q.x * 0.8660254, q.y * 0.5 - q.x * 0.8660254) / height;
    float3 edges = abs(frac(axes + 0.5) - 0.5) * height;

    return backdrop_line(min(edges.x, min(edges.y, edges.z)), line_width);
}

// Rows of circles, each of which covers the lower half of the row above it. The lowest circle that
// reaches a pixel is the one to be seen there.
float backdrop_scales(float2 q, float scale, float line_width)
{
    float radius = 26.0 * scale;
    float first_row = floor(q.y / (radius * 0.5));
    float distance = radius;
    [loop] for (int index = 0; index < 4; ++index) {
        float row = first_row + 2.0 - float(index);
        float shift = backdrop_repeat(float2(row, 0.0), float2(2.0, 1.0)).x * radius;
        float across = backdrop_repeat(float2(q.x - shift, 0.0), float2(2.0 * radius, 1.0)).x - radius;
        float reach = length(float2(across, q.y - row * radius * 0.5));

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

float backdrop_bricks(int2 p, float scale, int stroke)
{
    int height = backdrop_spacing(18.0, scale);
    int width = backdrop_spacing(44.0, scale);
    int shift = backdrop_wrap(backdrop_floor_div(p.y, height), 2) == 1 ? width >> 1 : 0;

    return backdrop_wrap(p.y, height) < stroke || backdrop_wrap(p.x - shift, width) < stroke ? 1.0 : 0.0;
}

// How much of the pattern `style` there is at a pixel, from 0 to 1.
float backdrop_pattern(float2 pixel, float2 origin, float scale, int style)
{
    int stroke = max((int)round(scale), 1);
    float line_width = max(scale, 1.0);
    int2 p = int2(floor(pixel)) - int2(origin);
    float2 q = float2(p);

    float pattern = 0.0;
    [forcecase] switch (style) {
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
float4 backdrop_color(PixelInput input)
{
    bool swatch = input.uv.x > backdrop_swatch_code * 0.5;
    int swatch_style = (int)(input.uv.x / backdrop_swatch_code) - 1;
    int style = clamp(swatch ? swatch_style : (int)(backdrop_style + 0.5), 0, 15);

    float2 size = backdrop_target_size;
    float2 center = floor(size * 0.5);
    float2 swatch_center = float2(input.uv.x - (swatch_style + 1) * backdrop_swatch_code, input.uv.y);
    float2 start = swatch ? swatch_center - center * backdrop_shrink : input.uv;
    float2 pixel = (input.position.xy - start) / backdrop_shrink;

    float scale = max(backdrop_pixel_scale, 0.5);
    float pattern = 0.0;
    if (backdrop_shrink >= 1.0) {
        pattern = backdrop_pattern(pixel, center, scale, style);
    } else {
        [loop] for (int index = 0; index < 16; ++index) {
            float2 sample_offset = (float2(index & 3, index >> 2) - 1.5) * 0.25 / backdrop_shrink;
            pattern += backdrop_pattern(pixel + sample_offset, center, scale, style) / 16.0;
        }

        // Dots and stars get smaller in both directions, and lines only in one. A checkerboard
        // stays as bright as it is.
        bool is_points = style == 1 || style == 6;
        bool is_area = style == 11;
        float thinner = is_points ? backdrop_shrink * backdrop_shrink : backdrop_shrink;
        pattern = min(pattern / (is_area ? 1.0 : thinner), 1.0);
    }

    float shown = swatch ? backdrop_swatch_intensity : backdrop_intensity;
    float light = saturate(1.0 - (pixel.y + size.y * 0.2) / (size.y * 1.3));
    float3 ink = dot(input.color.rgb, float3(0.299, 0.587, 0.114)) > 0.5 ? 0.0 : 1.0;

    float3 rgb = input.color.rgb;
    rgb = lerp(rgb, 1.0, light * 0.07 * backdrop_light);
    rgb = lerp(rgb, ink, pattern * backdrop_pattern_strength[style] * shown);
    rgb += (pixel_noise(input.position.xy) - 0.5) * (10.5 / 255.0) * backdrop_grain;

    return float4(saturate(rgb), shape_opacity(input));
}

float4 ps_backdrop(PixelInput input) : SV_TARGET
{
    return backdrop_color(input);
}

cbuffer BlurConstants : register(b1) {
    float2 blur_target_size;
    float2 blur_step;

    // Only for liquid glass, in physical pixels. The radii go clockwise from the top left.
    float2 lens_size;
    float lens_depth;
    float lens_tone;
    float4 lens_radii;
    // The number of physical pixels in a logical one.
    float lens_scale;
};

// Reads the blurred level as a cubic B-spline in four bilinear taps. Plain bilinear stretched over
// many pixels shows the level's texels as blocks, and the spline is smooth across them.
float3 sample_blurred(float2 uv)
{
    float2 coord = uv / blur_step - 0.5;
    float2 base = floor(coord);
    float2 f = coord - base;
    float2 f2 = f * f;
    float2 f3 = f2 * f;
    float2 w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
    float2 w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
    float2 w3 = f3 / 6.0;
    float2 g0 = w0 + w1;
    float2 g1 = 1.0 - g0;
    float2 t0 = (base - 0.5 + w1 / g0) * blur_step;
    float2 t1 = (base + 1.5 + w3 / g1) * blur_step;

    return (image.Sample(image_sampler, t0).rgb * g0.x + image.Sample(image_sampler, float2(t1.x, t0.y)).rgb * g1.x) * g0.y +
           (image.Sample(image_sampler, float2(t0.x, t1.y)).rgb * g0.x + image.Sample(image_sampler, t1).rgb * g1.x) * g1.y;
}

float4 ps_backdrop_blur(PixelInput input) : SV_TARGET
{
    float3 rgb = sample_blurred(input.position.xy / blur_target_size);
    float luma = dot(rgb, float3(0.299, 0.587, 0.114));
    rgb = lerp(float3(luma, luma, luma), rgb, 1.15) + (pixel_noise(input.position.xy) - 0.5) * (4.0 / 255.0);
    return float4(saturate(rgb), shape_opacity(input));
}

// Liquid glass. Its rim works like a lens: it shows what is further inside, more so towards the edge,
// and the colours part a little on the way. The very edge catches the light at two corners, in the
// colours of what is behind it. The middle is flat and stays clear.
float4 ps_liquid_glass(PixelInput input) : SV_TARGET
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
    const float2 light = float2(0.55, 0.835);

    float2 local = (input.uv - 0.5) * lens_size;
    float2 half_size = lens_size * 0.5;
    float shorter_half = min(half_size.x, half_size.y);

    // How far this pixel is into the rim, from 0 in the middle to 1 at the edge. The rim has the shape
    // of the real corner at the edge and gets rounder further in, so nothing of the corner is left out
    // and there is no crease on the diagonal.
    float corner = local.x < 0.0 ? (local.y < 0.0 ? lens_radii.x : lens_radii.w)
                                 : (local.y < 0.0 ? lens_radii.y : lens_radii.z);
    float bend = min(max(corner, lens_depth), shorter_half);
    float2 outward = max(abs(local) - half_size + bend, 0.0) / bend;
    float2 normal = outward / max(length(outward), 0.0001) * sign(local);

    // Where the real corner crosses the diagonal. A square one does so at 1.
    float crossing = 1.0 - (1.0 - sqrt(0.5)) * min(corner / bend, 1.0);
    float crossing_squared = crossing * crossing;
    float squareness = (2.0 * crossing_squared - 1.0) / (crossing_squared * crossing_squared);

    float2 squared = outward * outward;
    float reach = sqrt(saturate(squared.x + squared.y - squareness * squared.x * squared.y));
    float edge = saturate(1.0 + (reach - 1.0) * bend / lens_depth);

    // The rim starts so gently that nobody sees where.
    float slope = edge * edge * edge;
    float2 pull = -normal * slope * min(lens_depth * max_pull, shorter_half * max_pull_share);

    float2 pixel = input.position.xy;
    float3 rgb;
    rgb.r = sample_blurred((pixel + pull * (1.0 - dispersion)) / blur_target_size).r;
    rgb.g = sample_blurred((pixel + pull) / blur_target_size).g;
    rgb.b = sample_blurred((pixel + pull * (1.0 + dispersion)) / blur_target_size).b;

    // Strong colours get stronger. Pale ones lose what is left of theirs, or cream would turn brown
    // once it is darkened.
    const float3 luma_weights = float3(0.299, 0.587, 0.114);
    float luma = dot(rgb, luma_weights);
    float chroma = max(rgb.r, max(rgb.g, rgb.b)) - min(rgb.r, min(rgb.g, rgb.b));
    float saturation = lerp(pale_saturation, strong_saturation, saturate(chroma * 2.5));
    rgb = saturate(lerp(float3(luma, luma, luma), rgb, saturation));

    // Darkens what is bright for light text, or brightens what is dark for dark text.
    rgb = lens_tone >= 0.0 ? rgb / (1.0 + lens_tone * luma)
                      : 1.0 - (1.0 - rgb) / (1.0 - lens_tone * (1.0 - luma));

    // Black and white stay as they are, so there is no haze where nothing is behind the glass.
    float facing = dot(normal, light);
    rgb += rgb * (1.0 - rgb) * slope * rim_light * (0.35 + 0.65 * facing * facing);

    // The lit line follows the real corners. The light falls on the top left one, and leaves at the
    // bottom right.
    float2 beyond = abs(local) - half_size + corner;
    float inside = corner - length(max(beyond, 0.0)) - min(max(beyond.x, beyond.y), 0.0);
    float along = input.uv.x + input.uv.y - 1.0;
    float glint = pow(min(abs(along), 1.0), line_falloff) * (along > 0.0 ? line_far_share : 1.0);
    float strength = saturate(line_width * lens_scale - inside) * (0.25 + 0.75 * glint);
    rgb += strength * (line_white + line_color * sample_blurred(pixel / blur_target_size));

    rgb += (pixel_noise(pixel) - 0.5) * (3.0 / 255.0);

    return float4(saturate(rgb), shape_opacity(input));
}

// Weather. Every particle is an instance made of a strip with four corners.

struct ParticleInput {
    float2 center : CENTER;
    float2 axis : AXIS;
    float half_width : HALF_WIDTH;
    float2 shape : SHAPE;
    float4 color : COLOR0;
    uint corner : SV_VertexID;
};

struct ParticlePixel {
    float4 position : SV_POSITION;
    // Across and along the particle, from -1 to 1. The end that falls first is at 1.
    float2 place : TEXCOORD0;
    float2 shape : TEXCOORD1;
    float4 color : COLOR0;
};

ParticlePixel vs_particle(ParticleInput input)
{
    float2 place = float2(input.corner & 1, input.corner >> 1) * 2.0 - 1.0;
    float2 across = float2(input.axis.y, -input.axis.x) / max(length(input.axis), 0.0001) * input.half_width;
    float2 position = input.center + across * place.x + input.axis * place.y;

    ParticlePixel output;
    float2 ndc = float2(position.x / viewport_size.x * 2.0 - 1.0, 1.0 - position.y / viewport_size.y * 2.0);
    output.position = float4(ndc, 0.0, 1.0);
    output.place = place;
    output.shape = input.shape;
    output.color = input.color;
    return output;
}

float4 ps_snow(ParticlePixel input) : SV_TARGET
{
    // No flake is round, and each one is uneven in its own way.
    float angle = atan2(input.place.y, input.place.x);
    float bumps = sin(angle * 3.0 + input.shape.y) * 0.6 + sin(angle * 5.0 + input.shape.y * 2.0) * 0.4;
    float reach = length(input.place) * (1.12 + 0.12 * bumps);

    float edge = saturate((1.0 - reach) / (1.0 - input.shape.x));
    return float4(input.color.rgb, input.color.a * edge * edge * (3.0 - 2.0 * edge));
}

// The trail that a drop leaves while the eye follows: soft at both ends, and brighter toward the head.
float4 ps_rain(ParticlePixel input) : SV_TARGET
{
    const float head_share = 0.14;
    const float tail_share = 0.6;

    float toward_head = saturate(input.place.y * 0.5 + 0.5);
    float tail = smoothstep(0.0, tail_share, toward_head) * (0.55 + 0.45 * toward_head);
    float head = smoothstep(0.0, 1.0, (1.0 - toward_head) / head_share);
    float across = smoothstep(0.0, 1.0, 1.0 - abs(input.place.x));
    return float4(input.color.rgb, input.color.a * across * tail * head);
}

struct FullscreenOutput {
    float4 position : SV_POSITION;
    float2 uv : TEXCOORD0;
};

FullscreenOutput vs_fullscreen(uint vertex : SV_VertexID)
{
    FullscreenOutput output;
    float2 uv = float2((vertex << 1) & 2, vertex & 2);
    output.position = float4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

Texture2DMS<float4, 4> samples : register(t0);

// Averages the samples of every pixel, like the GPU does by itself for a whole image.
float4 ps_resolve(FullscreenOutput input) : SV_TARGET
{
    int2 pixel = int2(input.position.xy);
    return (samples.Load(pixel, 0) + samples.Load(pixel, 1) + samples.Load(pixel, 2) + samples.Load(pixel, 3)) * 0.25;
}

// Halves its source through five taps, a small tent rather than a box, so fine detail does not alias
// into the level below.
float4 ps_downsample(FullscreenOutput input) : SV_TARGET
{
    float2 diagonal = float2(blur_step.x, -blur_step.y);
    float4 sum = image.Sample(image_sampler, input.uv) * 4.0;
    sum += image.Sample(image_sampler, input.uv - blur_step) + image.Sample(image_sampler, input.uv + blur_step);
    sum += image.Sample(image_sampler, input.uv - diagonal) + image.Sample(image_sampler, input.uv + diagonal);
    return sum * 0.125;
}

float4 ps_blur(FullscreenOutput input) : SV_TARGET
{
    const float offsets[4] = {0.0, 1.411764706, 3.294117647, 5.176470588};
    const float weights[4] = {0.196482550, 0.296906965, 0.094470398, 0.010381362};

    float4 sum = image.Sample(image_sampler, input.uv) * weights[0];
    [unroll] for (int i = 1; i < 4; i++) {
        sum += image.Sample(image_sampler, input.uv + blur_step * offsets[i]) * weights[i];
        sum += image.Sample(image_sampler, input.uv - blur_step * offsets[i]) * weights[i];
    }

    return sum;
}
