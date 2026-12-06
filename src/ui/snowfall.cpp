#include "ui/snowfall.h"

#include <algorithm>
#include <cmath>
#include <numbers>
#include <ranges>
#include <vector>

#include "core/animation.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "render/renderer.h"
#include "ui/theme.h"

namespace {
constexpr u32   K_SPRITE_SIZE         = 32;
constexpr float K_SOFT_SOLID_SHARE    = 0.35f;
constexpr float K_BLURRED_SOLID_SHARE = 0.0f;
constexpr float K_REFERENCE_AREA      = 680.0f * 312.0f;

struct Range {
	float low;
	float high;
};

enum class FlakeLook : u8 {
	SOFT,
	BLURRED,
};

struct LayerLook {
	float     flakes;
	Range     radius;
	Range     fall_speed;
	Range     sway;
	Range     frequency;
	Range     alpha;
	FlakeLook look;
};

constexpr LayerLook K_LAYERS[]{
	{.flakes = 150.0f, .radius = {0.7f, 1.15f}, .fall_speed = {17.0f, 27.0f}, .sway = {3.0f, 8.0f}, .frequency = {0.4f, 1.0f}, .alpha = {0.3f, 0.48f}, .look = FlakeLook::SOFT},
	{.flakes = 80.0f, .radius = {1.3f, 2.3f}, .fall_speed = {26.0f, 38.0f}, .sway = {5.0f, 12.0f}, .frequency = {0.35f, 0.9f}, .alpha = {0.6f, 0.85f}, .look = FlakeLook::SOFT},
	{.flakes = 10.0f, .radius = {3.6f, 5.6f}, .fall_speed = {44.0f, 58.0f}, .sway = {8.0f, 16.0f}, .frequency = {0.3f, 0.7f}, .alpha = {0.3f, 0.45f}, .look = FlakeLook::BLURRED},
};

constexpr float K_FALL_FLUTTER       = 0.18f;
constexpr float K_FALL_FLUTTER_RATIO = 1.7f;
constexpr float K_TUMBLE_HARMONIC    = 0.45f;
constexpr float K_TUMBLE_RATIO       = 2.3f;

constexpr float K_MAX_STEP                = 0.05f;
constexpr float K_UNFOCUSED_FRAME_SECONDS = 1.0f / 30.0f;
constexpr float K_SPAWN_BAND              = 60.0f;
constexpr float K_WRAP_MARGIN             = 20.0f;
constexpr float K_FALL_OUT_MARGIN         = 8.0f;
constexpr float K_TWO_PI                  = std::numbers::pi_v<float> * 2.0f;
constexpr float K_DEGREES_TO_RADIANS      = std::numbers::pi_v<float> / 180.0f;

constexpr float K_LIGHT_THEME_LUMINANCE = 0.25f;
constexpr Color K_DARK_THEME_SNOW{255, 255, 255, 255};
constexpr Color K_LIGHT_THEME_SNOW{150, 164, 188, 255};

[[nodiscard]] auto smoothstep(float t_share) -> float
{
	return t_share * t_share * (3.0f - 2.0f * t_share);
}

[[nodiscard]] auto dot_pixels(float t_solid_share) -> std::vector<u8>
{
	constexpr float HALF = K_SPRITE_SIZE * 0.5f;

	std::vector<u8> pixels(static_cast<usize>(K_SPRITE_SIZE) * K_SPRITE_SIZE * 4);

	for (const u32 y : std::views::iota(0u, K_SPRITE_SIZE)) {
		for (const u32 x : std::views::iota(0u, K_SPRITE_SIZE)) {
			const float from_center_x = static_cast<float>(x) + 0.5f - HALF;
			const float from_center_y = static_cast<float>(y) + 0.5f - HALF;
			const float distance      = std::hypot(from_center_x, from_center_y) / HALF;
			const float edge          = std::clamp((1.0f - distance) / (1.0f - t_solid_share), 0.0f, 1.0f);
			u8*         pixel         = pixels.data() + (static_cast<usize>(y) * K_SPRITE_SIZE + x) * 4;

			pixel[0] = 255;
			pixel[1] = 255;
			pixel[2] = 255;
			pixel[3] = to_alpha(smoothstep(edge));
		}
	}

	return pixels;
}

[[nodiscard]] auto snow_color() -> Color
{
	return luminance(g_theme.window) > K_LIGHT_THEME_LUMINANCE ? K_LIGHT_THEME_SNOW : K_DARK_THEME_SNOW;
}
}

Snowfall::~Snowfall() = default;

auto Snowfall::create_texture(Renderer* t_renderer) -> void
{
	const std::vector<u8> soft    = dot_pixels(K_SOFT_SOLID_SHARE);
	const std::vector<u8> blurred = dot_pixels(K_BLURRED_SOLID_SHARE);

	m_soft_sprite    = Assets::create_texture(t_renderer, soft.data(), K_SPRITE_SIZE, K_SPRITE_SIZE);
	m_blurred_sprite = Assets::create_texture(t_renderer, blurred.data(), K_SPRITE_SIZE, K_SPRITE_SIZE);
}

auto Snowfall::clear() -> void
{
	for (std::vector<Flake>& flakes : m_flakes) {
		flakes.clear();
	}

	m_field = Vec2{};
}

auto Snowfall::random() -> float
{
	m_random_state ^= m_random_state << 13;
	m_random_state ^= m_random_state >> 17;
	m_random_state ^= m_random_state << 5;

	return static_cast<float>(m_random_state >> 8) * (1.0f / 16777216.0f);
}

auto Snowfall::spawn(u32 t_layer, Rect t_region) -> Snowfall::Flake
{
	const LayerLook& look    = K_LAYERS[t_layer];
	const auto       between = [this](Range t_range) { return std::lerp(t_range.low, t_range.high, random()); };

	return Flake{
		.x            = t_region.x + random() * t_region.w,
		.y            = t_region.y + random() * t_region.h,
		.radius       = between(look.radius),
		.fall_speed   = between(look.fall_speed),
		.sway         = between(look.sway),
		.frequency    = between(look.frequency),
		.phase        = random() * K_TWO_PI,
		.wobble_phase = random() * K_TWO_PI,
		.alpha        = between(look.alpha),
	};
}

auto Snowfall::populate(Rect t_region) -> void
{
	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		std::vector<Flake>* flakes = &m_flakes[layer];
		const float         wanted = K_LAYERS[layer].flakes / K_REFERENCE_AREA * m_field.x * m_field.y;

		while (static_cast<float>(flakes->size()) < std::round(wanted)) {
			flakes->push_back(spawn(layer, t_region));
		}
	}
}

auto Snowfall::grow_field(Vec2 t_size) -> void
{
	if (t_size.x > m_field.x) {
		const Rect added{m_field.x, 0.0f, t_size.x - m_field.x, m_field.y};
		m_field.x = t_size.x;
		populate(added);
	}

	if (t_size.y > m_field.y) {
		const Rect added{0.0f, m_field.y, m_field.x, t_size.y - m_field.y};
		m_field.y = t_size.y;
		populate(added);
	}
}

auto Snowfall::update(float t_delta_seconds, Rect t_area, bool t_focused, float t_speed, float t_angle_degrees) -> void
{
	m_area = t_area;
	if (m_area.w <= 0.0f || m_area.h <= 0.0f) return;

	grow_field(Vec2{m_area.w, m_area.h});

	const float step  = std::min(t_delta_seconds, K_MAX_STEP);
	const float lean  = std::tan(t_angle_degrees * K_DEGREES_TO_RADIANS);
	const float left  = -K_WRAP_MARGIN;
	const float right = m_field.x + K_WRAP_MARGIN;
	const Rect  top_band{0.0f, -K_SPAWN_BAND, m_field.x, K_SPAWN_BAND};
	m_time += step;

	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		for (Flake& flake : m_flakes[layer]) {
			const float flutter = 1.0f + K_FALL_FLUTTER * std::sin(m_time * flake.frequency * K_FALL_FLUTTER_RATIO + flake.wobble_phase);
			const float tumble  = std::cos(m_time * flake.frequency + flake.phase) + K_TUMBLE_HARMONIC * std::sin(m_time * flake.frequency * K_TUMBLE_RATIO + flake.wobble_phase);
			const float fall    = flake.fall_speed * t_speed * flutter;

			flake.y += fall * step;
			flake.x += (fall * lean + tumble * flake.sway) * step;

			if (flake.x < left) {
				flake.x += right - left;
			} else if (flake.x > right) {
				flake.x -= right - left;
			}

			if (flake.y - flake.radius > m_field.y + K_FALL_OUT_MARGIN) {
				flake = spawn(layer, top_band);
			}
		}
	}

	if (t_focused) {
		animation::request_frame();
	} else {
		animation::request_frame_after(K_UNFOCUSED_FRAME_SECONDS);
	}
}

auto Snowfall::draw(DrawList* t_draw_list) const -> void
{
	if (m_flakes[0].empty()) return;

	const Color color = snow_color();

	t_draw_list->push_clip(m_area);

	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		const Texture* sprite = K_LAYERS[layer].look == FlakeLook::BLURRED ? m_blurred_sprite.get() : m_soft_sprite.get();

		for (const Flake& flake : m_flakes[layer]) {
			const Rect dot{m_area.x + flake.x - flake.radius, m_area.y + flake.y - flake.radius, flake.radius * 2.0f, flake.radius * 2.0f};
			if (!dot.overlaps(m_area)) continue;

			t_draw_list->add_image(dot, sprite, with_alpha(color, to_alpha(flake.alpha)));
		}
	}

	t_draw_list->pop_clip();
}
