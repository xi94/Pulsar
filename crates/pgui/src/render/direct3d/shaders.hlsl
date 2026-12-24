// Every shader of the Direct3D renderer. The build script compiles each entry point on its own.
//
// b0 holds the viewport. b1 holds two vectors that each effect reads in its own way, and all of its
// layouts here describe the same 32 bytes.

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
};

struct PixelInput {
    float4 position : SV_POSITION;
    float2 uv : TEXCOORD0;
    float4 color : COLOR0;
};

PixelInput vs_main(VertexInput input)
{
    PixelInput output;
    float2 ndc = float2(input.position.x / viewport_size.x * 2.0 - 1.0,
                        1.0 - input.position.y / viewport_size.y * 2.0);
    output.position = float4(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

float4 ps_solid(PixelInput input) : SV_TARGET
{
    return input.color;
}

float4 ps_textured(PixelInput input) : SV_TARGET
{
    return image.Sample(image_sampler, input.uv) * input.color;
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
    return float4(saturate(rgb), input.color.a);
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

float backdrop_value_noise(float2 p)
{
    float2 i = floor(p);
    float2 f = p - i;
    float2 s = f * f * (3.0 - 2.0 * f);
    float a = backdrop_hash(i);
    float b = backdrop_hash(i + float2(1.0, 0.0));
    float c = backdrop_hash(i + float2(0.0, 1.0));
    float d = backdrop_hash(i + float2(1.0, 1.0));
    return a + (b - a) * s.x + (c - a) * s.y + (a - b - c + d) * s.x * s.y;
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

// `shrink` is how large a pixel of the pattern is on the screen.
float backdrop_pattern(float2 pixel, float2 origin, float scale, float shrink, int style)
{
    int stroke = max((int)round(scale), 1);
    int2 p = int2(floor(pixel)) - int2(origin);

    int dot_spacing = backdrop_spacing(24.0, scale);
    float dots = backdrop_wrap(p.x, dot_spacing) < stroke && backdrop_wrap(p.y, dot_spacing) < stroke ? 1.0 : 0.0;

    int grid_spacing = backdrop_spacing(40.0, scale);
    float grid = backdrop_wrap(p.x, grid_spacing) == 0 || backdrop_wrap(p.y, grid_spacing) == 0 ? 1.0 : 0.0;

    float lines = backdrop_wrap(p.x + p.y, backdrop_spacing(10.0, scale)) < stroke ? 1.0 : 0.0;

    int polka_spacing = backdrop_spacing(28.0, scale);
    int polka_row = backdrop_floor_div(p.y, polka_spacing);
    int polka_offset = backdrop_wrap(polka_row, 2) == 1 ? polka_spacing >> 1 : 0;
    int polka_column = backdrop_floor_div(p.x - polka_offset, polka_spacing);
    float2 polka_center = float2(polka_column * polka_spacing + polka_offset, polka_row * polka_spacing) +
                          polka_spacing * 0.5;
    float polka = saturate(2.0 * scale + 0.5 - length(float2(p) - polka_center));

    float2 terrain = float2(p) / (170.0 * scale);
    float height = (backdrop_value_noise(terrain) * 0.65 +
                    backdrop_value_noise(terrain * 2.1 + float2(5.2, 1.3)) * 0.35) * 8.0;
    float contour = min(frac(height), 1.0 - frac(height)) / max(length(float2(ddx(height), ddy(height))) * shrink, 0.00001);
    float topography = saturate(1.0 - contour / 0.9);

    int star_spacing = backdrop_spacing(14.0, scale);
    int2 star_cell = int2(backdrop_floor_div(p.x, star_spacing), backdrop_floor_div(p.y, star_spacing));
    float2 cell = float2(star_cell);
    float2 star_jitter = float2(backdrop_hash(cell + float2(9.0, 0.0)), backdrop_hash(cell + float2(0.0, 9.0)));
    int2 star = star_cell * star_spacing + 1 + int2(star_jitter * max(star_spacing - 3, 1));
    float star_seed = backdrop_hash(cell + float2(5.0, 3.0));
    float star_distance = length(float2(p - star));
    float star_sigma = max(0.5 * scale, 0.35);
    float star_shape = star_seed > 0.9 ? exp(-star_distance * star_distance / (2.0 * star_sigma * star_sigma))
                                       : (star_distance < 0.5 ? 1.0 : 0.0);
    float star_cluster = backdrop_value_noise(cell / 7.0 + float2(3.1, 7.7));
    bool has_star = backdrop_hash(cell) < 0.07 + 0.12 * star_cluster * star_cluster;
    float stars = has_star ? star_shape * (0.3 + 0.7 * star_seed * star_seed) : 0.0;

    int dust_spacing = backdrop_spacing(9.0, scale);
    int2 dust_cell = int2(backdrop_floor_div(p.x, dust_spacing), backdrop_floor_div(p.y, dust_spacing));
    float2 dust_key = float2(dust_cell) + float2(101.0, 57.0);
    int2 dust = dust_cell * dust_spacing +
                int2(float2(backdrop_hash(dust_key + float2(9.0, 0.0)), backdrop_hash(dust_key + float2(0.0, 9.0))) *
                     dust_spacing);
    float dust_level = all(p == dust) && backdrop_hash(dust_key) < 0.2
                           ? 0.12 + 0.12 * backdrop_hash(dust_key + float2(5.0, 3.0))
                           : 0.0;
    float starfield = max(stars, dust_level);

    float scanlines = backdrop_wrap(p.y, backdrop_spacing(3.0, scale)) < stroke ? 1.0 : 0.0;

    int hatch_spacing = backdrop_spacing(14.0, scale);
    float crosshatch =
        backdrop_wrap(p.x + p.y, hatch_spacing) < stroke || backdrop_wrap(p.x - p.y, hatch_spacing) < stroke ? 1.0
                                                                                                             : 0.0;

    float line_width = max(scale, 1.0);
    float2 q = float2(p);

    float wave_turn = 6.2831853 / (56.0 * scale);
    float wave_height = 5.0 * scale;
    float wave_spacing = 20.0 * scale;
    float wave_slope = wave_height * wave_turn * cos(q.x * wave_turn);
    float wave_offset = backdrop_repeat(float2(0.0, q.y + wave_height * sin(q.x * wave_turn)), float2(1.0, wave_spacing)).y;
    float waves = backdrop_line((wave_offset - wave_spacing * 0.5) / sqrt(1.0 + wave_slope * wave_slope), line_width);

    float triangle_height = 34.0 * scale;
    float3 triangle_axes = float3(q.y, q.y * 0.5 + q.x * 0.8660254, q.y * 0.5 - q.x * 0.8660254) / triangle_height;
    float3 triangle_edges = abs(frac(triangle_axes + 0.5) - 0.5) * triangle_height;
    float triangles = backdrop_line(min(triangle_edges.x, min(triangle_edges.y, triangle_edges.z)), line_width);

    // Rows of circles, each of which covers the lower half of the row above it. The lowest circle that
    // reaches a pixel is the one to be seen there.
    float scale_radius = 26.0 * scale;
    float scale_row = floor(q.y / (scale_radius * 0.5));
    float scale_distance = scale_radius;
    [loop] for (int index = 0; index < 4; ++index) {
        float above = float(index);
        float row = scale_row + 2.0 - above;
        float shift = backdrop_repeat(float2(row, 0.0), float2(2.0, 1.0)).x * scale_radius;
        float across = backdrop_repeat(float2(q.x - shift, 0.0), float2(2.0 * scale_radius, 1.0)).x - scale_radius;
        float reach = length(float2(across, q.y - row * scale_radius * 0.5));

        if (reach < scale_radius) {
            scale_distance = reach;
            break;
        }
    }

    float scale_edge = backdrop_line(scale_radius - line_width * 0.5 - scale_distance, line_width);
    float scale_arcs = max(backdrop_line(scale_radius * 0.7 - scale_distance, line_width),
                           backdrop_line(scale_radius * 0.4 - scale_distance, line_width));
    float scales = max(scale_edge, scale_arcs * 0.7);

    int brick_height = backdrop_spacing(18.0, scale);
    int brick_width = backdrop_spacing(44.0, scale);
    int brick_shift = backdrop_wrap(backdrop_floor_div(p.y, brick_height), 2) == 1 ? brick_width >> 1 : 0;
    bool is_joint = backdrop_wrap(p.y, brick_height) < stroke || backdrop_wrap(p.x - brick_shift, brick_width) < stroke;
    float bricks = is_joint ? 1.0 : 0.0;

    float pattern = 0.0;
    pattern = style == 1 ? dots : pattern;
    pattern = style == 2 ? grid : pattern;
    pattern = style == 3 ? lines : pattern;
    pattern = style == 4 ? polka : pattern;
    pattern = style == 5 ? topography : pattern;
    pattern = style == 6 ? starfield : pattern;
    pattern = style == 7 ? scanlines : pattern;
    pattern = style == 8 ? crosshatch : pattern;
    pattern = style == 10 ? waves : pattern;
    pattern = style == 12 ? triangles : pattern;
    pattern = style == 14 ? scales : pattern;
    pattern = style == 15 ? bricks : pattern;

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
        pattern = backdrop_pattern(pixel, center, scale, 1.0, style);
    } else {
        [loop] for (int index = 0; index < 16; ++index) {
            float2 sample_offset = (float2(index & 3, index >> 2) - 1.5) * 0.25 / backdrop_shrink;
            pattern += backdrop_pattern(pixel + sample_offset, center, scale, backdrop_shrink, style) / 16.0;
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

    return float4(saturate(rgb), input.color.a);
}

float4 ps_backdrop(PixelInput input) : SV_TARGET
{
    return backdrop_color(input);
}

cbuffer BlurConstants : register(b1) {
    float2 blur_target_size;
    float2 blur_step;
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
    return float4(saturate(rgb), input.color.a);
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
