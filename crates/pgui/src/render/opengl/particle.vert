// Every particle is an instance made of a strip with four corners.

layout(std140) uniform ViewportConstants {
    vec2 size;
    vec2 padding;
} viewport;

layout(location = 0) in vec2 in_center;
layout(location = 1) in vec2 in_axis;
layout(location = 2) in float in_half_width;
layout(location = 3) in vec2 in_shape;
layout(location = 4) in vec4 in_color;

// Across and along the particle, from -1 to 1. The end that falls first is at 1.
out vec2 pixel_uv;
out vec4 pixel_color;
out vec2 pixel_shape;
out vec2 pixel_cover;

void main()
{
    vec2 place = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0 - 1.0;
    vec2 across = vec2(in_axis.y, -in_axis.x) / max(length(in_axis), 0.0001) * in_half_width;
    vec2 position = in_center + across * place.x + in_axis * place.y;

    vec2 ndc = vec2(position.x / viewport.size.x * 2.0 - 1.0, 1.0 - position.y / viewport.size.y * 2.0);
    gl_Position = vec4(ndc, 0.0, 1.0);
    pixel_uv = place;
    pixel_color = in_color;
    pixel_shape = in_shape;
    pixel_cover = vec2(1.0);
}
