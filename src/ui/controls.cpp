#include "ui/controls.h"

#include <algorithm>
#include <cmath>
#include <ctime>
#include <numbers>
#include <ranges>
#include <span>

#include "core/animation.h"
#include "core/library.h"
#include "core/settings.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "ui/text.h"
#include "ui/text_input.h"
#include "ui/theme.h"

namespace {
constexpr float K_BUTTON_RADIUS          = 8.0f;
constexpr float K_CIRCLE_ROUNDNESS       = 1.0f;
constexpr u8    K_GLASS_HIGHLIGHT_ALPHA  = 10;
constexpr float K_GLASS_ROW_ALPHA        = 26.0f;
constexpr float K_BLURRED_SCRIM_SHARE    = 0.5f;
constexpr float K_FIELD_BORDER           = 1.5f;
constexpr float K_DANGER_FILL_STRENGTH   = 0.22f;
constexpr float K_DANGER_HOVER_STRENGTH  = 0.38f;
constexpr float K_DANGER_LABEL_SOFTENING = 0.25f;
constexpr float K_COUNTDOWN_GAP          = 2.5f;
constexpr float K_COUNTDOWN_THICKNESS    = 1.5f;
constexpr float K_KEYCAP_PADDING         = 5.0f;
constexpr float K_KEYCAP_RADIUS          = 4.0f;
constexpr float K_KEYCAP_LIP             = 1.0f;
constexpr float K_KEYCAP_GAP             = 3.0f;
constexpr float K_ARROW_KEYS_GAP         = 3.0f;
constexpr Vec2  K_ARROW_SIZE{7.0f, 4.0f};
constexpr u8    K_GLASS_RIM_ALPHA       = 46;
constexpr u8    K_GLASS_RIM_HOVER_ALPHA = 90;
constexpr float K_TOOL_RADIUS           = 8.0f;
constexpr float K_TOOL_PADDING_LEFT     = 9.0f;
constexpr float K_TOOL_PADDING_RIGHT    = 12.0f;
constexpr float K_TOOL_ICON_SIZE        = 15.0f;
constexpr float K_TOOL_ICON_GAP         = 6.0f;
constexpr float K_SYNC_RADIUS           = 8.0f;
constexpr float K_SYNC_PADDING_LEFT     = 8.0f;
constexpr float K_SYNC_PADDING_RIGHT    = 10.0f;
constexpr float K_SYNC_ICON_SIZE        = 16.0f;
constexpr float K_SYNC_ICON_GAP         = 7.0f;
constexpr float K_SYNC_TURN_RATE        = 1.2f;
constexpr float K_SYNC_SETTLE_RATE      = 10.0f;
constexpr float K_SEARCH_ICON_SIZE      = 13.0f;
constexpr float K_SEARCH_ICON_GAP       = 7.0f;
constexpr float K_SEARCH_CLEAR_MARGIN   = 8.0f;
constexpr float K_REGION_CHIP_PADDING   = 6.0f;
constexpr u8    K_REGION_CHIP_ALPHA     = 22;
constexpr float K_DETAIL_DOT_SIZE       = 3.0f;
constexpr float K_DETAIL_DOT_GAP        = 7.0f;

constexpr float K_DASH_THICKNESS     = 1.5f;
constexpr float K_MARQUEE_RADIUS     = 6.0f;
constexpr float K_MARQUEE_DASH       = 6.0f;
constexpr float K_MARQUEE_GAP        = 4.0f;
constexpr float K_MARQUEE_FILL_ALPHA = 26.0f;
constexpr float K_MARQUEE_EDGE_ALPHA = 230.0f;
constexpr float K_MESSAGE_LINE_GAP   = 4.0f;
constexpr float K_MESSAGE_MARGIN     = 16.0f;

constexpr float K_GLASS_BLUR_REFERENCE = 0.5f;

// Each GlassSurface's blur as a Gaussian sigma in logical pixels at 50% Blur, and how opaque its tint is at the default Tint.
struct GlassLook {
	float spread;
	float tint;
};

constexpr EnumArray<controls::GlassSurface, GlassLook> K_GLASS_LOOKS{{
	{.spread = 4.0f, .tint = 0.64f},
	{.spread = 9.0f, .tint = 0.5f},
	{.spread = 6.0f, .tint = 0.64f},
	{.spread = 9.0f, .tint = 0.64f},
	{.spread = 9.0f, .tint = 0.90f},
	{.spread = 14.0f, .tint = 0.0f},
}};

bool  g_glass_available  = false;
bool  g_glass_blurs      = false;
float g_glass_tint       = K_GLASS_TINT_DEFAULT;
float g_glass_blur_scale = 1.0f;

struct ButtonLook {
	Color fill;
	Color hover_fill;
	Color label;
};

[[nodiscard]] auto button_look(controls::ButtonStyle t_style, Color t_accent) -> ButtonLook
{
	switch (t_style) {
		using enum controls::ButtonStyle;

		case NEUTRAL: {
			return ButtonLook{g_theme.control, g_theme.control_hover, g_theme.text};
		}

		case ACCENT: {
			return ButtonLook{t_accent, lightened(t_accent, 20), contrasting_text(t_accent)};
		}

		case DANGER: {
			return ButtonLook{mix(g_theme.control, g_theme.error, K_DANGER_FILL_STRENGTH), mix(g_theme.control, g_theme.error, K_DANGER_HOVER_STRENGTH), mix(g_theme.error, g_theme.text, K_DANGER_LABEL_SOFTENING)};
		}

		case GHOST: {
			return ButtonLook{with_alpha(g_theme.control, 0), g_theme.control_hover, g_theme.text_dim};
		}

		case DANGER_CONFIRM: {
			return ButtonLook{g_theme.error, lightened(g_theme.error, 15), contrasting_text(g_theme.error)};
		}
	}

	return ButtonLook{};
}

// Strokes are stretched by half their thickness at both ends so the corners of an outline close up.
auto stroke_closed(DrawList* t_draw_list, std::span<const Vec2> t_points, float t_thickness, Color t_color) -> void
{
	for (const usize i : std::views::iota(usize{0}, t_points.size())) {
		const Vec2  from   = t_points[i];
		const Vec2  to     = t_points[(i + 1) % t_points.size()];
		const float length = std::hypot(to.x - from.x, to.y - from.y);
		if (length <= 0.0f) continue;

		const float half_thickness = t_thickness * 0.5f;
		const Vec2  reach{(to.x - from.x) / length * half_thickness, (to.y - from.y) / length * half_thickness};
		const Vec2  start{from.x - reach.x, from.y - reach.y};
		const Vec2  end{to.x + reach.x, to.y + reach.y};
		t_draw_list->add_line(start, end, t_thickness, t_color);
	}
}

[[nodiscard]] auto disabled_button_look() -> ButtonLook
{
	return ButtonLook{g_theme.control, g_theme.control, g_theme.text_faint};
}

auto draw_outline_countdown(DrawList* t_draw_list, Rect t_shape, float t_shape_radius, float t_remaining, Color t_color) -> void
{
	const float radius = std::min(t_shape_radius, std::min(t_shape.w, t_shape.h) * 0.5f) + K_COUNTDOWN_GAP;

	t_draw_list->add_outline_countdown(t_shape.inset(-K_COUNTDOWN_GAP), radius, t_remaining, K_COUNTDOWN_THICKNESS, t_color);
}

[[nodiscard]] auto glass_look(controls::GlassSurface t_surface) -> GlassLook
{
	return K_GLASS_LOOKS[t_surface];
}

// The Blur setting scales every surface's blur from its 50% value, so 100% doubles it.
[[nodiscard]] auto glass_spread(controls::GlassSurface t_surface) -> float
{
	return glass_look(t_surface).spread * g_glass_blur_scale;
}

// The Tint setting scales how much of each surface is see-through from its default, so every surface keeps its place against the others and 100% is solid everywhere.
[[nodiscard]] auto glass_tint(controls::GlassSurface t_surface) -> u8
{
	const float clear = (1.0f - glass_look(t_surface).tint) * (1.0f - g_glass_tint) / (1.0f - K_GLASS_TINT_DEFAULT);

	return to_alpha(std::clamp(1.0f - clear, 0.0f, 1.0f));
}
}

auto controls::confirm_red() -> Color
{
	const Color error = g_theme.error;
	const float cool  = std::min(error.g, error.b);

	return Color{static_cast<u8>(std::min(255, error.r + 12)), static_cast<u8>(cool * 0.62f), static_cast<u8>(cool * 0.85f), 255};
}

auto controls::draw_x(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void
{
	const Vec2  center    = t_rect.center();
	const float arm       = std::min(t_rect.w, t_rect.h) * 0.24f;
	const float thickness = std::max(2.0f, t_rect.h * 0.09f);
	const Vec2  top_left{center.x - arm, center.y - arm};
	const Vec2  top_right{center.x + arm, center.y - arm};
	const Vec2  bottom_left{center.x - arm, center.y + arm};
	const Vec2  bottom_right{center.x + arm, center.y + arm};

	t_draw_list->add_line(top_left, bottom_right, thickness, t_color);
	t_draw_list->add_line(bottom_left, top_right, thickness, t_color);
}

auto controls::draw_check(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, Color t_color) -> void
{
	// The icon's glyph fills half of its canvas, so it is drawn larger to match the old line-drawn check.
	constexpr float ICON_SCALE = 1.4f;

	const float size = std::min(t_rect.w, t_rect.h) * ICON_SCALE;
	t_draw_list->add_image(t_rect.centered(size, size), t_assets->texture(Asset::ICON_CHECK), t_color);
}

auto controls::draw_chevron(DrawList* t_draw_list, Rect t_rect, bool t_points_up, Color t_color) -> void
{
	const Vec2  center      = t_rect.center();
	const float half_width  = t_rect.w * 0.5f;
	const float half_height = t_points_up ? -t_rect.h * 0.5f : t_rect.h * 0.5f;
	const Vec2  tip{center.x, center.y + half_height};
	const Vec2  left{center.x - half_width, center.y - half_height};
	const Vec2  right{center.x + half_width, center.y - half_height};

	t_draw_list->add_line(left, tip, 1.5f, t_color);
	t_draw_list->add_line(tip, right, 1.5f, t_color);
}

auto controls::draw_lock(DrawList* t_draw_list, Rect t_rect, Color t_color, Color t_backdrop, bool t_open) -> void
{
	const float stroke = std::max(1.5f, t_rect.w * 0.11f);
	const float lift   = t_open ? t_rect.h * 0.12f : 0.0f;
	const Rect  shackle{t_rect.x + t_rect.w * 0.24f, t_rect.y + t_rect.h * 0.04f - lift, t_rect.w * 0.52f, t_rect.h * 0.6f};
	const Rect  body{t_rect.x + t_rect.w * 0.1f, t_rect.y + t_rect.h * 0.42f, t_rect.w * 0.8f, t_rect.h * 0.54f};
	const float shackle_radius = shackle.w * 0.5f;
	const float body_radius    = t_rect.w * 0.16f;
	const float keyhole        = stroke * 0.9f;
	const auto  radii          = [](float t_radius) { return CornerRadii{t_radius, t_radius, t_radius, t_radius}; };

	t_draw_list->add_rounded_rect(shackle, radii(shackle_radius), t_color);
	t_draw_list->add_rounded_rect(shackle.inset(stroke), radii(shackle_radius - stroke), t_backdrop);

	if (t_open) {
		const float gap_top = shackle.y + shackle_radius;
		const Rect  gap{shackle.right() - stroke - 0.5f, gap_top, stroke + 1.0f, shackle.bottom() - gap_top};
		t_draw_list->add_rect(gap, t_backdrop);
	}

	t_draw_list->add_rounded_rect(body, radii(body_radius), t_color);
	t_draw_list->add_rounded_rect(body.inset(stroke), radii(std::max(0.0f, body_radius - stroke)), t_backdrop);
	t_draw_list->add_rounded_rect(body.centered(keyhole, keyhole), radii(keyhole * 0.5f), t_color);
}

auto controls::keycap_width(const Font& t_font, std::string_view t_label) -> float
{
	return std::ceil(text_width(t_font, t_label) + K_KEYCAP_PADDING * 2.0f);
}

auto controls::keycap_height(const Font& t_font) -> float
{
	return std::ceil(t_font.line_height() + K_KEYCAP_LIP + 2.0f);
}

auto controls::draw_keycap_frame(DrawList* t_draw_list, Rect t_cap, Color t_backdrop, u8 t_alpha) -> void
{
	const Rect face{t_cap.x + 1.0f, t_cap.y + 1.0f, t_cap.w - 2.0f, t_cap.h - 2.0f - K_KEYCAP_LIP};

	t_draw_list->add_rounded_rect(t_cap, rounded(K_KEYCAP_RADIUS), faded(g_theme.border, t_alpha));
	t_draw_list->add_rounded_rect(face, rounded(K_KEYCAP_RADIUS - 1.0f), faded(t_backdrop, t_alpha));
}

auto controls::draw_mouse_keycap(DrawList* t_draw_list, Rect t_cap, Color t_backdrop, u8 t_alpha) -> void
{
	draw_keycap_frame(t_draw_list, t_cap, t_backdrop, t_alpha);

	const float height  = std::round((t_cap.h - K_KEYCAP_LIP) * 0.6f);
	const float width   = std::round(height * 0.7f);
	const float mouse_x = snapped_to_pixel(t_cap.center().x - width * 0.5f);
	const float mouse_y = snapped_to_pixel(t_cap.y + (t_cap.h - K_KEYCAP_LIP - height) * 0.5f);
	const Rect  mouse{mouse_x, mouse_y, width, height};
	const Rect  hollow = mouse.inset(1.0f);
	const Rect  wheel{mouse.center().x - 0.5f, mouse.y + 2.0f, 1.0f, std::round(height * 0.25f)};
	const Color color = faded(keycap_label_color(), t_alpha);

	t_draw_list->add_rounded_rect(mouse, rounded(width * 0.5f), color);
	t_draw_list->add_rounded_rect(hollow, rounded(hollow.w * 0.5f), faded(t_backdrop, t_alpha));
	t_draw_list->add_rect(wheel, color);
}

auto controls::keycap_label_color() -> Color
{
	return mix(g_theme.text_faint, g_theme.text_dim, 0.5f);
}

auto controls::draw_keycap(DrawList* t_draw_list, const Font& t_font, Rect t_cap, std::string_view t_label, Color t_backdrop, u8 t_alpha) -> void
{
	const Rect  face{t_cap.x, t_cap.y, t_cap.w, t_cap.h - K_KEYCAP_LIP};
	const Color label = faded(keycap_label_color(), t_alpha);

	draw_keycap_frame(t_draw_list, t_cap, t_backdrop, t_alpha);
	draw_text_centered(t_draw_list, t_font, face, t_label, label);
}

auto controls::arrow_keys_width(float t_cap) -> float
{
	return t_cap * 2.0f + K_ARROW_KEYS_GAP;
}

auto controls::draw_arrow_keys(DrawList* t_draw_list, Vec2 t_top_left, float t_cap, u8 t_alpha) -> float
{
	const Color ink = faded(keycap_label_color(), t_alpha);
	float       x   = t_top_left.x;

	for (const bool up : {true, false}) {
		const Rect key{snapped_to_pixel(x), snapped_to_pixel(t_top_left.y), t_cap, t_cap};
		const Rect chevron{key.center().x - K_ARROW_SIZE.x * 0.5f, key.center().y - K_ARROW_SIZE.y * 0.5f - 0.5f, K_ARROW_SIZE.x, K_ARROW_SIZE.y};

		draw_keycap_frame(t_draw_list, key, g_theme.field, t_alpha);
		draw_chevron(t_draw_list, chevron, up, ink);
		x += t_cap + K_ARROW_KEYS_GAP;
	}

	return arrow_keys_width(t_cap);
}

auto controls::shortcut_width(const Font& t_font, std::string_view t_combo) -> float
{
	float width = 0.0f;

	for (usize start = 0; start < t_combo.size();) {
		const usize end = std::min(t_combo.find('+', start + 1), t_combo.size());
		width += keycap_width(t_font, t_combo.substr(start, end - start)) + (start > 0 ? K_KEYCAP_GAP : 0.0f);
		start = end + 1;
	}

	return width;
}

auto controls::draw_shortcut(DrawList* t_draw_list, const Font& t_font, Vec2 t_right_center, std::string_view t_combo, Color t_backdrop, u8 t_alpha) -> void
{
	const float height = keycap_height(t_font);
	const float top    = snapped_to_pixel(t_right_center.y - height * 0.5f);
	float       x      = t_right_center.x - shortcut_width(t_font, t_combo);

	for (usize start = 0; start < t_combo.size();) {
		const usize            end   = std::min(t_combo.find('+', start + 1), t_combo.size());
		const std::string_view key   = t_combo.substr(start, end - start);
		const float            width = keycap_width(t_font, key);
		const Rect             cap{snapped_to_pixel(x), top, width, height};

		draw_keycap(t_draw_list, t_font, cap, key, t_backdrop, t_alpha);
		x += width + K_KEYCAP_GAP;
		start = end + 1;
	}
}

auto controls::draw_magnifier(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void
{
	constexpr u32 LENS_SEGMENTS = 20;

	const float size      = std::min(t_rect.w, t_rect.h);
	const float thickness = std::max(1.5f, size * 0.11f);
	const float radius    = size * 0.34f;
	const Vec2  center{t_rect.x + radius + thickness * 0.5f, t_rect.y + radius + thickness * 0.5f};

	Vec2 previous{center.x + radius, center.y};
	for (const u32 i : std::views::iota(1u, LENS_SEGMENTS + 1)) {
		const float angle = static_cast<float>(i) / LENS_SEGMENTS * 2.0f * std::numbers::pi_v<float>;
		const Vec2  point{center.x + radius * std::cos(angle), center.y + radius * std::sin(angle)};

		t_draw_list->add_line(previous, point, thickness, t_color);
		previous = point;
	}

	const float handle_start = radius * std::numbers::sqrt2_v<float> * 0.5f;
	const Vec2  handle_from{center.x + handle_start, center.y + handle_start};
	const Vec2  handle_to{t_rect.x + size, t_rect.y + size};
	t_draw_list->add_line(handle_from, handle_to, thickness, t_color);
}

auto controls::caution_color() -> Color
{
	return luminance(g_theme.surface) > 0.3f ? Color{176, 112, 16, 255} : Color{240, 190, 90, 255};
}

auto controls::contrasting_theme_text(Color t_background) -> Color
{
	const bool window_is_darker = luminance(g_theme.window) < luminance(g_theme.text);
	const bool light_background = luminance(t_background) > 0.35f;

	return light_background == window_is_darker ? g_theme.window : g_theme.text;
}

auto controls::draw_caps_lock(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void
{
	const float size      = std::min(t_rect.w, t_rect.h);
	const float unit      = size / 24.0f;
	const float thickness = std::max(1.25f, size * 0.09f);
	const auto  at        = [&](float t_x, float t_y) { return Vec2{t_rect.x + t_x * unit, t_rect.y + t_y * unit}; };

	const Vec2  arrow[]{at(9.0f, 11.5f), at(5.0f, 11.5f), at(12.0f, 4.0f), at(19.0f, 11.5f), at(15.0f, 11.5f), at(15.0f, 16.0f), at(9.0f, 16.0f)};
	const float bar_overhang = thickness * 0.5f / unit;
	const Vec2  bar_left     = at(9.0f - bar_overhang, 20.0f);
	const Vec2  bar_right    = at(15.0f + bar_overhang, 20.0f);

	stroke_closed(t_draw_list, arrow, thickness, t_color);
	t_draw_list->add_line(bar_left, bar_right, thickness, t_color);
}

auto controls::draw_alert(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void
{
	constexpr u32 RING_SEGMENTS = 24;

	const float size      = std::min(t_rect.w, t_rect.h);
	const float thickness = std::max(1.25f, size * 0.09f);
	const float radius    = size * 0.5f - thickness * 0.5f;
	const Vec2  center    = t_rect.center();

	Vec2 ring[RING_SEGMENTS]{};
	for (const u32 i : std::views::iota(0u, RING_SEGMENTS)) {
		const float angle = static_cast<float>(i) / RING_SEGMENTS * 2.0f * std::numbers::pi_v<float>;
		ring[i]           = Vec2{center.x + radius * std::cos(angle), center.y + radius * std::sin(angle)};
	}

	const Vec2 stem_top{center.x, center.y - radius * 0.5f};
	const Vec2 stem_bottom{center.x, center.y + radius * 0.12f};
	const Rect dot{center.x - thickness * 0.5f, center.y + radius * 0.38f, thickness, thickness};

	stroke_closed(t_draw_list, ring, thickness, t_color);
	t_draw_list->add_line(stem_top, stem_bottom, thickness, t_color);
	t_draw_list->add_rect(dot, t_color);
}

auto controls::notice_width(const Font& t_font, std::string_view t_text) -> float
{
	return std::round(t_font.line_height() * 0.9f) + 6.0f + text_width(t_font, t_text);
}

auto controls::draw_notice(DrawList* t_draw_list, const Font& t_font, Vec2 t_top_left, NoticeKind t_kind, std::string_view t_text, Color t_color) -> void
{
	const float line = t_font.line_height();
	const float size = std::round(line * 0.9f);
	const Rect  icon{t_top_left.x, std::round(t_top_left.y + (line - size) * 0.5f), size, size};

	if (t_kind == NoticeKind::CAPS_LOCK) {
		draw_caps_lock(t_draw_list, icon, t_color);
	} else {
		draw_alert(t_draw_list, icon.inset(size * 0.06f), t_color);
	}

	const Vec2 text_baseline{icon.right() + 6.0f, t_top_left.y + t_font.ascent};
	draw_text(t_draw_list, t_font, text_baseline, t_text, t_color);
}

auto controls::draw_eye(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, bool t_revealed, Color t_color) -> void
{
	const Asset eye = t_revealed ? Asset::ICON_EYE_VISIBLE : Asset::ICON_EYE_HIDDEN;
	t_draw_list->add_image(t_rect, t_assets->texture(eye), t_color);
}

auto controls::draw_favorite(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, bool t_filled, Color t_color) -> void
{
	if (t_filled) {
		constexpr u32   STAR_POINTS = 5;
		constexpr float INNER_RATIO = 0.5f;

		// Sized to sit under the icon's outline, which is drawn on top and keeps the edge crisp.
		const float size = std::min(t_rect.w, t_rect.h);
		const Vec2  center{t_rect.x + t_rect.w * 0.5f, t_rect.y + t_rect.h * 0.53f};
		const float outer = size * 0.31f;
		const float inner = outer * INNER_RATIO;

		const auto corner = [&](u32 t_index) {
			const float radius = t_index % 2 == 0 ? outer : inner;
			const float angle  = -std::numbers::pi_v<float> * 0.5f + t_index * std::numbers::pi_v<float> / STAR_POINTS;

			return Vec2{center.x + radius * std::cos(angle), center.y + radius * std::sin(angle)};
		};

		for (const u32 i : std::views::iota(0u, STAR_POINTS * 2)) {
			t_draw_list->add_triangle(center, corner(i), corner(i + 1), t_color);
		}
	}

	t_draw_list->add_image(t_rect, t_assets->texture(Asset::ICON_FAVORITE), t_color);
}

auto controls::draw_lift(DrawList* t_draw_list, Rect t_rect, float t_radius, Color t_glow, u8 t_alpha) -> void
{
	constexpr float SPREAD   = 9.0f;
	constexpr float STRENGTH = 70.0f;

	const Color glow = with_alpha(t_glow, static_cast<u8>(STRENGTH * t_alpha / 255.0f));
	t_draw_list->add_shadow(t_rect, t_radius, SPREAD, glow);
}

auto controls::draw_circular_hover(DrawList* t_draw_list, Rect t_rect, Color t_glow, Color t_fill, u8 t_alpha) -> void
{
	const RoundnessScope circle{K_CIRCLE_ROUNDNESS};

	draw_lift(t_draw_list, t_rect, t_rect.w * 0.5f, t_glow, t_alpha);
	t_draw_list->add_rounded_rect(t_rect, rounded(t_rect.w * 0.5f), faded(t_fill, t_alpha));
}

auto controls::draw_panel_shadow(DrawList* t_draw_list, Rect t_panel, float t_radius, float t_amount) -> void
{
	constexpr float BLUR     = 22.0f;
	constexpr float DROP     = 8.0f;
	constexpr float STRENGTH = 120.0f;

	const Rect shadow{t_panel.x, t_panel.y + DROP, t_panel.w, t_panel.h};
	t_draw_list->add_shadow(shadow, t_radius, BLUR, with_alpha(g_theme.shadow, static_cast<u8>(STRENGTH * t_amount)));
}

auto controls::draw_popup_shadow(DrawList* t_draw_list, Rect t_popup, float t_radius, float t_amount) -> void
{
	constexpr float BLUR     = 10.0f;
	constexpr float DROP     = 3.0f;
	constexpr float STRENGTH = 90.0f;

	const Rect shadow{t_popup.x, t_popup.y + DROP, t_popup.w, t_popup.h};
	t_draw_list->add_shadow(shadow, t_radius, BLUR, with_alpha(g_theme.shadow, static_cast<u8>(STRENGTH * t_amount)));
}

auto controls::draw_glass_control(DrawList* t_draw_list, Rect t_rect, float t_radius, bool t_lit, u8 t_alpha) -> void
{
	const CornerRadii radii = rounded(t_radius);
	const Color       rim   = with_alpha(g_theme.text, t_lit ? K_GLASS_RIM_HOVER_ALPHA : K_GLASS_RIM_ALPHA);

	draw_glass(t_draw_list, t_rect, radii, GlassSurface::SOFT, t_alpha, false);

	if (t_lit) {
		t_draw_list->add_rounded_rect(t_rect, radii, faded(glass_highlight(), t_alpha));
	}

	t_draw_list->add_rounded_outline(t_rect, radii, 1.0f, faded(rim, t_alpha));
}

auto controls::tool_button_width(const Font& t_font, std::string_view t_label) -> float
{
	return std::ceil(K_TOOL_PADDING_LEFT + K_TOOL_ICON_SIZE + K_TOOL_ICON_GAP + text_width(t_font, t_label) + K_TOOL_PADDING_RIGHT);
}

auto controls::draw_tool_button(DrawList* t_draw_list, const Font& t_font, Rect t_button, const Texture* t_icon, std::string_view t_label, bool t_lit, u8 t_alpha) -> void
{
	const float icon_y = snapped_to_pixel(t_button.center().y - K_TOOL_ICON_SIZE * 0.5f);
	const Rect  icon{t_button.x + K_TOOL_PADDING_LEFT, icon_y, K_TOOL_ICON_SIZE, K_TOOL_ICON_SIZE};
	const Vec2  label_baseline{icon.right() + K_TOOL_ICON_GAP, t_font.centered_baseline(t_button)};
	const Color ink = faded(g_theme.text, t_alpha);

	draw_glass_control(t_draw_list, t_button, K_TOOL_RADIUS, t_lit, t_alpha);
	t_draw_list->add_image(icon, t_icon, ink);
	draw_text(t_draw_list, t_font, label_baseline, t_label, ink);
}

auto controls::SyncSpin::update(bool t_busy, float t_delta_seconds) -> void
{
	if (t_busy) {
		turn = std::fmod(turn + K_SYNC_TURN_RATE * t_delta_seconds, 1.0f);
		animation::request_frame();
		return;
	}

	if (turn == 0.0f) return;

	turn = animation::ease_toward(turn, 1.0f, K_SYNC_SETTLE_RATE, t_delta_seconds);
	if (turn >= 1.0f) {
		turn = 0.0f;
	}
}

auto controls::sync_pill_label(i64 t_updated_at, char (&t_buffer)[48]) -> std::string_view
{
	if (t_updated_at == 0) return K_UPDATE_RANKS_LABEL;

	char relative[32];
	return format_into(t_buffer, "Updated {}", short_relative_time(t_updated_at, std::time(nullptr), relative));
}

auto controls::sync_pill_width(const Font& t_font, std::string_view t_resting_label) -> float
{
	const float widest = std::max({text_width(t_font, t_resting_label), text_width(t_font, K_UPDATE_RANKS_LABEL), text_width(t_font, K_UPDATING_RANKS_LABEL)});

	return std::ceil(K_SYNC_PADDING_LEFT + K_SYNC_ICON_SIZE + K_SYNC_ICON_GAP + widest + K_SYNC_PADDING_RIGHT);
}

auto controls::draw_sync_pill(DrawList* t_draw_list, const Assets* t_assets, const Font& t_font, Rect t_pill, const SyncPill& t_state, Color t_accent, u8 t_alpha) -> void
{
	const bool  lit    = t_state.hovered && !t_state.busy;
	const bool  glass  = t_state.surface == SyncPillSurface::GLASS;
	const float icon_y = snapped_to_pixel(t_pill.center().y - K_SYNC_ICON_SIZE * 0.5f);
	const Rect  icon{t_pill.x + K_SYNC_PADDING_LEFT, icon_y, K_SYNC_ICON_SIZE, K_SYNC_ICON_SIZE};
	const Vec2  label_baseline{icon.right() + K_SYNC_ICON_GAP, t_font.centered_baseline(t_pill)};
	const Color ink   = glass || lit ? g_theme.text : g_theme.text_dim;
	const Color spin  = t_state.busy ? t_accent : ink;
	const float angle = t_state.turn * 2.0f * std::numbers::pi_v<float>;

	std::string_view label = t_state.resting_label;
	if (t_state.busy) {
		label = K_UPDATING_RANKS_LABEL;
	} else if (lit) {
		label = K_UPDATE_RANKS_LABEL;
	}

	if (glass) {
		draw_glass_control(t_draw_list, t_pill, K_SYNC_RADIUS, lit, t_alpha);
	} else if (lit) {
		t_draw_list->add_rounded_rect(t_pill, rounded(K_SYNC_RADIUS), faded(g_theme.control, t_alpha));
		t_draw_list->add_rounded_outline(t_pill, rounded(K_SYNC_RADIUS), 1.0f, faded(g_theme.control_hover, t_alpha));
	} else {
		t_draw_list->add_rounded_outline(t_pill, rounded(K_SYNC_RADIUS), 1.0f, faded(g_theme.border, t_alpha));
	}

	t_draw_list->add_rotated_image(icon, angle, t_assets->texture(Asset::ICON_SYNC), faded(spin, t_alpha));
	draw_text(t_draw_list, t_font, label_baseline, label, faded(ink, t_alpha));
}

auto controls::draw_field(DrawList* t_draw_list, Rect t_rect, float t_radius, Color t_border, Color t_fill, u8 t_alpha) -> void
{
	const RoundnessScope corners{user_roundness()};

	t_draw_list->add_bordered_rect(t_rect, rounded(t_radius), faded(t_fill, t_alpha), faded(t_border, t_alpha), K_FIELD_BORDER);
}

auto controls::draw_circular_countdown(DrawList* t_draw_list, Rect t_circle, float t_remaining, Color t_color) -> void
{
	draw_outline_countdown(t_draw_list, t_circle, t_circle.w * 0.5f, t_remaining, t_color);
}

auto controls::set_glass(bool t_supported, bool t_enabled, float t_tint, float t_blur) -> void
{
	g_glass_available  = t_supported && t_enabled;
	g_glass_blurs      = g_glass_available && t_blur > 0.001f;
	g_glass_tint       = t_tint;
	g_glass_blur_scale = t_blur / K_GLASS_BLUR_REFERENCE;
}

auto controls::glass_highlight(float t_amount) -> Color
{
	return with_alpha(g_theme.text, static_cast<u8>(K_GLASS_ROW_ALPHA * std::clamp(t_amount, 0.0f, 1.0f)));
}

auto controls::draw_popup_backdrop(DrawList* t_draw_list, Rect t_rect, float t_amount) -> void
{
	if (g_glass_blurs) {
		t_draw_list->add_blurred_backdrop(t_rect, rounded(0.0f), glass_spread(GlassSurface::BACKDROP), to_alpha(t_amount));
	}

	const float share = g_glass_blurs ? K_BLURRED_SCRIM_SHARE : 1.0f;
	const Color scrim = faded(g_theme.scrim, to_alpha(t_amount * share));
	t_draw_list->add_rect(t_rect, scrim);
}

auto controls::draw_glass_blur(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha) -> void
{
	if (!g_glass_blurs) return;

	t_draw_list->add_blurred_backdrop(t_rect, t_radii, glass_spread(t_surface), t_alpha);
}

auto controls::draw_glass_tint(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha) -> void
{
	const u8 tint = g_glass_available ? glass_tint(t_surface) : 255;

	t_draw_list->add_rounded_rect(t_rect, t_radii, faded(with_alpha(g_theme.popup, tint), t_alpha));
}

auto controls::draw_glass(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha, bool t_framed) -> void
{
	draw_glass_blur(t_draw_list, t_rect, t_radii, t_surface, t_alpha);
	draw_glass_tint(t_draw_list, t_rect, t_radii, t_surface, t_alpha);

	if (!t_framed) return;

	const float inset = std::max(t_radii.top_left, t_radii.top_right);
	const Rect  highlight{t_rect.x + inset, t_rect.y + 1.0f, std::max(0.0f, t_rect.w - inset * 2.0f), 1.0f};
	const Color shine = faded(Color{255, 255, 255, K_GLASS_HIGHLIGHT_ALPHA}, t_alpha);

	t_draw_list->add_rect(highlight, shine);
	t_draw_list->add_rounded_outline(t_rect, t_radii, 1.0f, faded(g_theme.border, t_alpha));
}

auto controls::draw_button(DrawList* t_draw_list, const Font& t_font, Rect t_rect, std::string_view t_label, ButtonStyle t_style, Color t_accent, bool t_enabled, bool t_hovered, u8 t_alpha) -> void
{
	const RoundnessScope corners{user_roundness()};

	const ButtonLook look   = t_enabled ? button_look(t_style, t_accent) : disabled_button_look();
	const bool       lifted = t_enabled && t_hovered;
	const bool       ghost  = t_style == ButtonStyle::GHOST;

	if (lifted && !ghost) {
		draw_lift(t_draw_list, t_rect, K_BUTTON_RADIUS, look.fill, t_alpha);
	}

	const Color label = ghost && lifted ? g_theme.text : look.label;
	const Color fill  = lifted ? look.hover_fill : look.fill;

	t_draw_list->add_rounded_rect(t_rect, rounded(K_BUTTON_RADIUS), faded(fill, t_alpha));
	draw_text_centered(t_draw_list, t_font, t_rect, t_label, faded(label, t_alpha));
}

auto controls::search_text_rect(Rect t_search, float t_inset) -> Rect
{
	const float left  = t_search.x + t_inset + K_SEARCH_ICON_SIZE + K_SEARCH_ICON_GAP;
	const float right = search_clear_rect(t_search).x - K_SEARCH_ICON_GAP * 0.5f;

	return Rect{left, t_search.y, std::max(0.0f, right - left), t_search.h};
}

auto controls::search_clear_rect(Rect t_search) -> Rect
{
	const float x = t_search.right() - K_SEARCH_CLEAR_MARGIN - K_SEARCH_ICON_SIZE;
	const float y = t_search.center().y - K_SEARCH_ICON_SIZE * 0.5f;

	return Rect{x, y, K_SEARCH_ICON_SIZE, K_SEARCH_ICON_SIZE};
}

auto controls::draw_search_field(DrawList* t_draw_list, const Font& t_font, Rect t_search, float t_inset, TextInput* t_input, Vec2 t_mouse, Color t_accent, u8 t_alpha) -> void
{
	const bool  focused = t_input->m_focused;
	const Color border  = focused ? g_theme.text_dim : g_theme.control;
	const Color fill    = focused ? g_theme.row_hover : g_theme.field;

	draw_field(t_draw_list, t_search, t_search.h * 0.5f, border, fill, t_alpha);
	draw_search_contents(t_draw_list, t_font, t_search, t_inset, t_input, t_mouse, t_accent, t_alpha);
}

auto controls::draw_search_contents(DrawList* t_draw_list, const Font& t_font, Rect t_search, float t_inset, TextInput* t_input, Vec2 t_mouse, Color t_accent, u8 t_alpha, PlaceholderPlacement t_placement) -> void
{
	const bool  has_query = !t_input->value().empty();
	const Color lens      = t_input->m_focused || has_query ? g_theme.text_dim : g_theme.text_faint;
	const float icon_y    = t_search.center().y - K_SEARCH_ICON_SIZE * 0.5f;
	const Rect  icon{t_search.x + t_inset, icon_y, K_SEARCH_ICON_SIZE, K_SEARCH_ICON_SIZE};

	draw_magnifier(t_draw_list, icon, faded(lens, t_alpha));
	const std::optional<Rect> placeholder_box = t_placement == PlaceholderPlacement::CENTERED ? std::optional{t_search} : std::nullopt;
	t_input->draw(t_draw_list, t_font, search_text_rect(t_search, t_inset), faded(g_theme.text, t_alpha), faded(t_accent, t_alpha), placeholder_box);

	if (!has_query) return;

	const Rect  clear = search_clear_rect(t_search);
	const Color cross = clear.contains(t_mouse) ? g_theme.text : g_theme.text_faint;
	draw_x(t_draw_list, clear.inset(1.5f), faded(cross, t_alpha));
}

auto controls::draw_marquee(DrawList* t_draw_list, Rect t_box, Color t_accent, u8 t_alpha) -> void
{
	const float left = snapped_to_pixel(t_box.x);
	const float top  = snapped_to_pixel(t_box.y);
	const Rect  box{left, top, snapped_to_pixel(t_box.right()) - left, snapped_to_pixel(t_box.bottom()) - top};

	const Color fill = with_alpha(t_accent, static_cast<u8>(K_MARQUEE_FILL_ALPHA * t_alpha / 255));
	const Color edge = with_alpha(t_accent, static_cast<u8>(K_MARQUEE_EDGE_ALPHA * t_alpha / 255));

	t_draw_list->add_rounded_rect(box, rounded(K_MARQUEE_RADIUS), fill);
	t_draw_list->add_dashed_outline(box, K_MARQUEE_RADIUS, K_DASH_THICKNESS, K_MARQUEE_DASH, K_MARQUEE_GAP, edge);
}

auto controls::draw_empty_message(DrawList* t_draw_list, const Font& t_title_font, const Font& t_hint_font, Rect t_area, std::string_view t_title, std::string_view t_hint, u8 t_alpha) -> void
{
	const float hint_height = t_hint.empty() ? 0.0f : K_MESSAGE_LINE_GAP + t_hint_font.line_height();
	const float top         = snapped_to_pixel(t_area.center().y - (t_title_font.line_height() + hint_height) * 0.5f);
	const float center_x    = t_area.center().x;
	const float max_width   = std::max(0.0f, t_area.w - K_MESSAGE_MARGIN * 2.0f);
	const float title_width = std::min(text_width(t_title_font, t_title), max_width);
	const Vec2  title_baseline{snapped_to_pixel(center_x - title_width * 0.5f), top + t_title_font.ascent};

	draw_text_truncated(t_draw_list, t_title_font, title_baseline, t_title, max_width, faded(g_theme.text_dim, t_alpha));

	if (t_hint.empty()) return;

	const float hint_width = std::min(text_width(t_hint_font, t_hint), max_width);
	const Vec2  hint_baseline{snapped_to_pixel(center_x - hint_width * 0.5f), top + t_title_font.line_height() + K_MESSAGE_LINE_GAP + t_hint_font.ascent};

	draw_text_truncated(t_draw_list, t_hint_font, hint_baseline, t_hint, max_width, faded(g_theme.text_faint, t_alpha));
}

auto controls::region_chip_width(const Font& t_font, std::string_view t_region) -> float
{
	return t_region.empty() ? 0.0f : text_width(t_font, t_region) + K_REGION_CHIP_PADDING * 2.0f;
}

auto controls::draw_region_chip(DrawList* t_draw_list, const Font& t_font, float t_x, float t_center_y, std::string_view t_region, u8 t_alpha) -> void
{
	const float height = t_font.line_height() + 2.0f;
	const Rect  chip{t_x, t_center_y - height * 0.5f, region_chip_width(t_font, t_region), height};

	const Color fill = faded(with_alpha(g_theme.text, K_REGION_CHIP_ALPHA), t_alpha);

	t_draw_list->add_rounded_rect(chip, rounded(height * 0.5f), fill);
	draw_text_centered(t_draw_list, t_font, chip, t_region, faded(g_theme.text_dim, t_alpha));
}

auto controls::draw_account_details(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, u32 t_game, u8 t_alpha) -> void
{
	const std::string_view note = t_account.note;

	char                   last_used[48];
	const std::string_view when = last_used_label(t_account, t_game, std::time(nullptr), last_used);

	if (note.empty()) {
		draw_text_truncated(t_draw_list, t_font, t_baseline, when, t_max_width, faded(g_theme.text_faint, t_alpha));
		return;
	}

	const float when_width = when.empty() ? 0.0f : text_width(t_font, when) + K_DETAIL_DOT_GAP * 2.0f + K_DETAIL_DOT_SIZE;
	const float note_width = std::min(text_width(t_font, note), std::max(0.0f, t_max_width - when_width));

	draw_text_truncated(t_draw_list, t_font, t_baseline, note, note_width + 0.5f, faded(g_theme.text_dim, t_alpha));

	if (when.empty()) return;

	const float dot_x     = t_baseline.x + note_width + K_DETAIL_DOT_GAP;
	const float dot_y     = t_baseline.y - t_font.ascent * 0.33f - K_DETAIL_DOT_SIZE * 0.5f;
	const float when_x    = dot_x + K_DETAIL_DOT_SIZE + K_DETAIL_DOT_GAP;
	const float when_room = t_baseline.x + t_max_width - when_x;
	const Rect  dot{dot_x, dot_y, K_DETAIL_DOT_SIZE, K_DETAIL_DOT_SIZE};
	const Vec2  when_baseline{when_x, t_baseline.y};

	t_draw_list->add_rounded_rect(dot, rounded(K_DETAIL_DOT_SIZE * 0.5f), faded(g_theme.text_faint, t_alpha));
	draw_text_truncated(t_draw_list, t_font, when_baseline, when, when_room, faded(g_theme.text_faint, t_alpha));
}
