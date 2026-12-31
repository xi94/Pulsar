layout(std140) uniform ViewportConstants {
    vec2 size;
    vec2 padding;
} viewport;

layout(location = 0) in vec2 in_position;
layout(location = 1) in vec2 in_uv;
layout(location = 2) in vec4 in_color;
layout(location = 3) in vec2 in_cover;

out vec2 pixel_uv;
out vec4 pixel_color;
out vec2 pixel_shape;
out vec2 pixel_cover;

void main()
{
    vec2 ndc = vec2(in_position.x / viewport.size.x * 2.0 - 1.0,
                    1.0 - in_position.y / viewport.size.y * 2.0);
    gl_Position = vec4(ndc, 0.0, 1.0);
    pixel_uv = in_uv;
    pixel_color = in_color;
    pixel_shape = vec2(0.0);
    pixel_cover = in_cover;
}
