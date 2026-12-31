// A triangle that covers the target. Its uv runs bottom-up like the textures it reads.

out vec2 pixel_uv;
out vec4 pixel_color;
out vec2 pixel_shape;
out vec2 pixel_cover;

void main()
{
    vec2 uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
    pixel_uv = uv;
    pixel_color = vec4(1.0);
    pixel_shape = vec2(0.0);
    pixel_cover = vec2(1.0);
}
