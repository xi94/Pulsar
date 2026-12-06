#include "ui/rainfall.h"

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
constexpr u32   K_SPRITE_WIDTH   = 8;
constexpr u32   K_SPRITE_HEIGHT  = 96;
constexpr float K_HEAD_SHARE     = 0.08f;
constexpr float K_TAIL_FALLOFF   = 2.2f;
constexpr float K_REFERENCE_AREA = 680.0f * 312.0f;

struct Range {
	float low;
	float high;
};

struct LayerLook {
	float drops;
	Range speed;
	float streak_seconds;
	float width;
	Range alpha;
};

constexpr LayerLook K_LAYERS[]{
	{.drops = 90.0f, .speed = {520.0f, 640.0f}, .streak_seconds = 0.034f, .width = 2.0f, .alpha = {0.14f, 0.22f}},
	{.drops = 44.0f, .speed = {760.0f, 900.0f}, .streak_seconds = 0.038f, .width = 2.6f, .alpha = {0.22f, 0.32f}},
	{.drops = 12.0f, .speed = {1000.0f, 1160.0f}, .streak_seconds = 0.044f, .width = 3.2f, .alpha = {0.30f, 0.42f}},
};
constexpr Range K_LENGTH_SPREAD{0.85f, 1.15f};

constexpr float K_GUST         = 0.05f;
constexpr float K_GUST_RATE    = 0.11f;
constexpr float K_FLUTTER      = 0.015f;
constexpr float K_FLUTTER_RATE = 0.37f;
constexpr float K_GUST_ROOM    = K_GUST + K_FLUTTER;

constexpr float K_MAX_STEP                = 0.05f;
constexpr float K_UNFOCUSED_FRAME_SECONDS = 1.0f / 30.0f;
constexpr float K_SPAWN_BAND              = 80.0f;
constexpr float K_DEGREES_TO_RADIANS      = std::numbers::pi_v<float> / 180.0f;

constexpr float K_LIGHT_THEME_LUMINANCE   = 0.25f;
constexpr float K_LIGHT_THEME_ALPHA_BOOST = 1.5f;
constexpr Color K_DARK_THEME_RAIN{190, 208, 232, 255};
constexpr Color K_LIGHT_THEME_RAIN{96, 116, 148, 255};

[[nodiscard]] auto smoothstep(float t_share) -> float
{
	return t_share * t_share * (3.0f - 2.0f * t_share);
}

[[nodiscard]] auto streak_pixels() -> std::vector<u8>
{
	constexpr float HALF_WIDTH = K_SPRITE_WIDTH * 0.5f;

	std::vector<u8> pixels(static_cast<usize>(K_SPRITE_WIDTH) * K_SPRITE_HEIGHT * 4);

	for (const u32 y : std::views::iota(0u, K_SPRITE_HEIGHT)) {
		const float toward_head = (static_cast<float>(y) + 0.5f) / K_SPRITE_HEIGHT;
		const float tail        = std::pow(toward_head, K_TAIL_FALLOFF);
		const float head        = smoothstep(std::min(1.0f, (1.0f - toward_head) / K_HEAD_SHARE));

		for (const u32 x : std::views::iota(0u, K_SPRITE_WIDTH)) {
			const float from_middle = std::abs(static_cast<float>(x) + 0.5f - HALF_WIDTH) / HALF_WIDTH;
			const float across      = smoothstep(std::max(0.0f, 1.0f - from_middle));
			u8*         pixel       = pixels.data() + (static_cast<usize>(y) * K_SPRITE_WIDTH + x) * 4;

			pixel[0] = 255;
			pixel[1] = 255;
			pixel[2] = 255;
			pixel[3] = to_alpha(across * tail * head);
		}
	}

	return pixels;
}
}

Rainfall::~Rainfall() = default;

auto Rainfall::create_texture(Renderer* t_renderer) -> void
{
	const std::vector<u8> pixels = streak_pixels();
	m_sprite                     = Assets::create_texture(t_renderer, pixels.data(), K_SPRITE_WIDTH, K_SPRITE_HEIGHT);
}

auto Rainfall::clear() -> void
{
	for (std::vector<Drop>& drops : m_drops) {
		drops.clear();
	}

	m_field = Vec2{};
}

auto Rainfall::random() -> float
{
	m_random_state ^= m_random_state << 13;
	m_random_state ^= m_random_state >> 17;
	m_random_state ^= m_random_state << 5;

	return static_cast<float>(m_random_state >> 8) * (1.0f / 16777216.0f);
}

auto Rainfall::spawn(u32 t_layer, Rect t_region) -> Rainfall::Drop
{
	const LayerLook& look  = K_LAYERS[t_layer];
	const float      speed = std::lerp(look.speed.low, look.speed.high, random());

	return Drop{
		.x      = t_region.x + random() * t_region.w,
		.y      = t_region.y + random() * t_region.h,
		.speed  = speed,
		.length = speed * look.streak_seconds * std::lerp(K_LENGTH_SPREAD.low, K_LENGTH_SPREAD.high, random()),
		.alpha  = std::lerp(look.alpha.low, look.alpha.high, random()),
	};
}

auto Rainfall::populate(Rect t_region) -> void
{
	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		std::vector<Drop>* drops  = &m_drops[layer];
		const float        wanted = K_LAYERS[layer].drops / K_REFERENCE_AREA * m_field.x * m_field.y;

		while (static_cast<float>(drops->size()) < std::round(wanted)) {
			drops->push_back(spawn(layer, t_region));
		}
	}
}

auto Rainfall::grow_field(Vec2 t_size) -> void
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

auto Rainfall::update(float t_delta_seconds, Rect t_area, bool t_focused, float t_speed, float t_angle_degrees) -> void
{
	m_area = t_area;
	if (m_area.w <= 0.0f || m_area.h <= 0.0f) return;

	grow_field(Vec2{m_area.w, m_area.h});

	const float step = std::min(t_delta_seconds, K_MAX_STEP);
	const float lean = std::tan(t_angle_degrees * K_DEGREES_TO_RADIANS);
	m_time += step;
	m_speed = t_speed;
	m_slant = lean + std::sin(m_time * K_GUST_RATE) * K_GUST + std::sin(m_time * K_FLUTTER_RATE) * K_FLUTTER;

	const float drift_room = m_field.y * (std::abs(lean) + K_GUST_ROOM);
	const float left       = -drift_room;
	const float right      = m_field.x + drift_room;
	const Rect  top_band{left, -K_SPAWN_BAND, right - left, K_SPAWN_BAND};

	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		for (Drop& drop : m_drops[layer]) {
			const float fall = drop.speed * m_speed;

			drop.y += fall * step;
			drop.x += fall * m_slant * step;

			if (drop.x < left) {
				drop.x += right - left;
			} else if (drop.x > right) {
				drop.x -= right - left;
			}

			if (drop.y - drop.length * m_speed > m_field.y) {
				drop = spawn(layer, top_band);
			}
		}
	}

	if (t_focused) {
		animation::request_frame();
	} else {
		animation::request_frame_after(K_UNFOCUSED_FRAME_SECONDS);
	}
}

auto Rainfall::draw(DrawList* t_draw_list) const -> void
{
	if (m_drops[0].empty()) return;

	const bool  light_theme = luminance(g_theme.window) > K_LIGHT_THEME_LUMINANCE;
	const Color color       = light_theme ? K_LIGHT_THEME_RAIN : K_DARK_THEME_RAIN;
	const float alpha_boost = light_theme ? K_LIGHT_THEME_ALPHA_BOOST : 1.0f;
	const float angle       = -std::atan(m_slant);
	const Vec2  toward_tail{std::sin(angle), -std::cos(angle)};

	t_draw_list->push_clip(m_area);

	for (const u32 layer : std::views::iota(0u, K_LAYER_COUNT)) {
		const float width = K_LAYERS[layer].width;

		for (const Drop& drop : m_drops[layer]) {
			const float length      = drop.length * m_speed;
			const float half_length = length * 0.5f;
			const Vec2  middle{m_area.x + drop.x + toward_tail.x * half_length, m_area.y + drop.y + toward_tail.y * half_length};
			const Rect  reach{middle.x - half_length, middle.y - half_length, length, length};
			if (!reach.overlaps(m_area)) continue;

			const Rect  streak{middle.x - width * 0.5f, middle.y - half_length, width, length};
			const Color tint = with_alpha(color, to_alpha(std::min(1.0f, drop.alpha * alpha_boost)));
			t_draw_list->add_rotated_image(streak, angle, m_sprite.get(), tint);
		}
	}

	t_draw_list->pop_clip();
}
