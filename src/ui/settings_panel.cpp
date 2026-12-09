#include "ui/settings_panel.h"

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cmath>
#include <ctime>
#include <numbers>
#include <optional>
#include <ranges>
#include <span>
#include <tuple>
#include <type_traits>

#include "core/animation.h"
#include "core/app_identity.h"
#include "core/library.h"
#include "core/profiler.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "os/fonts.h"
#include "os/installation.h"
#include "os/window.h"
#include "render/renderer.h"
#include "ui/controls.h"
#include "ui/text.h"
#include "ui/theme.h"
#include "ui/window_layout.h"

namespace {
constexpr float K_OPEN_EASE_RATE    = 16.0f;
constexpr float K_TOGGLE_EASE_RATE  = 18.0f;
constexpr float K_VALUE_EASE_RATE   = 16.0f;
constexpr float K_RESET_APPEAR_RATE = 20.0f;
constexpr float K_RESET_SPIN_RATE   = 6.0f;

constexpr Vec2  K_PANEL_MAX_SIZE{860.0f, 580.0f};
constexpr Vec2  K_PANEL_MIN_SIZE{580.0f, 380.0f};
constexpr float K_REFERENCE_BODY_PIXEL_HEIGHT      = 24.0f;
constexpr float K_REFERENCE_SECONDARY_PIXEL_HEIGHT = 20.0f;
constexpr float K_PANEL_MARGIN                     = 48.0f;
constexpr float K_PANEL_CLOSED_SCALE               = 0.94f;
constexpr float K_PANEL_RADIUS                     = 8.0f;
constexpr float K_PANEL_BORDER                     = 1.5f;

constexpr float K_HEADER_PADDING_Y        = 14.0f;
constexpr float K_CLOSE_BUTTON_SIZE       = 28.0f;
constexpr float K_CLOSE_BUTTON_MARGIN     = 14.0f;
constexpr float K_CLOSE_ICON_SIZE         = 11.0f;
constexpr float K_LABEL_LINE_GAP          = 2.0f;
constexpr float K_LABEL_CONTROL_GAP       = 16.0f;
constexpr float K_HIGHLIGHT_INSET_X       = 4.0f;
constexpr float K_HIGHLIGHT_INSET_Y       = 3.0f;
constexpr float K_ROW_INSET_X             = 14.0f;
constexpr float K_TWO_LINE_PADDING_Y      = 9.0f;
constexpr float K_SINGLE_ROW_PADDING_Y    = 8.0f;
constexpr float K_CARD_MARGIN_X           = 22.0f;
constexpr float K_CARD_RADIUS             = 6.0f;
constexpr float K_GROUP_GAP               = 6.0f;
constexpr float K_REVEAL_EASE_RATE        = 16.0f;
constexpr float K_ROWS_TOP_PADDING        = 2.0f;
constexpr float K_RAIL_WIDTH              = 200.0f;
constexpr float K_RAIL_PADDING            = 12.0f;
constexpr float K_RAIL_SEARCH_GAP         = 12.0f;
constexpr float K_TAB_ICON_INSET          = 10.0f;
constexpr float K_TAB_ICON_SIZE           = 16.0f;
constexpr float K_TAB_ICON_GAP            = 10.0f;
constexpr usize K_GROUP_TITLE_CAPACITY    = 48;
constexpr float K_GROUP_TITLE_TRACKING    = 0.9f;
constexpr float K_TAB_GAP                 = 4.0f;
constexpr float K_TAB_SLIDE_RATE          = 18.0f;
constexpr float K_HOVERED_TAB_FILL        = 0.5f;
constexpr float K_HEADER_SHADOW_HEIGHT    = 14.0f;
constexpr float K_HEADER_SHADOW_ALPHA     = 0.35f;
constexpr float K_HEADER_SHADOW_TRAVEL    = 24.0f;
constexpr float K_CARD_FILL               = 0.04f;
constexpr float K_PANEL_DIM               = 0.45f;
constexpr float K_RAIL_FILL               = 0.015f;
constexpr float K_CARD_BORDER             = 0.08f;
constexpr float K_ACTIVE_TAB_FILL         = 0.08f;
constexpr float K_FOCUS_BORDER            = 1.5f;
constexpr float K_FOCUS_GLOW_BLUR         = 8.0f;
constexpr float K_FOCUS_GLOW_SHARE        = 0.24f;
constexpr float K_SELECT_PADDING          = 10.0f;
constexpr float K_SELECT_CHEVRON_GAP      = 8.0f;
constexpr float K_HOVERED_TAB_BRIGHTENING = 0.5f;
constexpr float K_SCROLLBAR_MARGIN        = 4.0f;

constexpr float K_RESET_BUTTON_SIZE = 28.0f;
constexpr float K_RESET_BUTTON_GAP  = 10.0f;
constexpr float K_RESET_ICON_SIZE   = 18.0f;
constexpr float K_RESET_COLUMN      = K_RESET_BUTTON_GAP + K_RESET_BUTTON_SIZE;

constexpr float            K_SLIDER_BAR_HEIGHT   = 4.0f;
constexpr float            K_SLIDER_WIDTH        = 130.0f;
constexpr float            K_SLIDER_READOUT_GAP  = 10.0f;
constexpr float            K_SLIDER_THUMB_RADIUS = 6.5f;
constexpr float            K_SLIDER_THUMB_GROW   = 1.5f;
constexpr float            K_SLIDER_THUMB_BLUR   = 4.0f;
constexpr float            K_SLIDER_THUMB_SHADOW = 0.35f;
constexpr float            K_SLIDER_TICK_SIZE    = 3.0f;
constexpr float            K_SLIDER_HOVER_RATE   = 14.0f;
constexpr u32              K_AUTO_LOCK_STOPS[]{1, 2, 5, 10, 15, 30, 60, 0};
constexpr u32              K_AUTO_LOCK_STOP_COUNT = static_cast<u32>(std::size(K_AUTO_LOCK_STOPS));
constexpr std::string_view K_SLIDER_READOUT_SAMPLES[]{"100%", "15 min", "1 hour", "Never", "2.00x"};
constexpr Color            K_SLIDER_THUMB_COLOR{255, 255, 255, 255};

constexpr std::string_view K_PANEL_TITLE            = "Settings";
constexpr std::string_view K_SEARCH_HEADING         = "Search results";
constexpr std::string_view K_VERSION_LABEL          = PULSAR_APP_NAME " " PULSAR_VERSION_STRING;
constexpr float            K_SEARCH_INSET           = 11.0f;
constexpr u32              K_SEARCH_MAX_LENGTH      = 48;
constexpr float            K_GROUP_TITLE_TOP_GAP    = 14.0f;
constexpr float            K_GROUP_TITLE_BOTTOM_GAP = 7.0f;
constexpr float            K_KNOB_RING              = 1.5f;

constexpr float K_CONTROL_COLUMN_WIDTH = 170.0f;
constexpr float K_CONTROL_RADIUS       = 4.0f;
constexpr float K_STEPPER_WIDTH        = 96.0f;
constexpr float K_SWATCH_SIZE          = 22.0f;
constexpr float K_SWATCH_RING_GAP      = 2.0f;
constexpr float K_SWATCH_RING          = 1.5f;
constexpr float K_FONT_LIST_WIDTH      = 290.0f;
constexpr u32   K_FONT_SAMPLE_ATLAS    = 256;
constexpr u32   K_FONT_SAMPLE_LOADS    = 3;
constexpr usize K_FONT_SAMPLE_CACHE    = 48;

constexpr u32   K_PATTERN_COLUMNS             = 3;
constexpr float K_PATTERN_SELECT_PADDING      = 10.0f;
constexpr float K_PATTERN_SELECT_CHEVRON_ROOM = 31.0f;
constexpr float K_PATTERN_POPUP_PADDING       = 14.0f;
constexpr float K_PATTERN_POPUP_RADIUS        = 10.0f;
constexpr float K_PATTERN_POPUP_GAP           = 6.0f;
constexpr float K_PATTERN_POPUP_MARGIN        = 8.0f;
constexpr float K_PATTERN_POPUP_RATE          = 22.0f;
constexpr float K_PATTERN_POPUP_RISE          = 6.0f;
constexpr float K_TILE_MIN_WIDTH              = 96.0f;
constexpr float K_TILE_LABEL_MARGIN           = 12.0f;
constexpr float K_TILE_GAP                    = 10.0f;
constexpr float K_TILE_ROW_GAP                = 12.0f;
constexpr float K_TILE_ASPECT                 = 0.56f;
constexpr float K_TILE_RADIUS                 = 8.0f;
constexpr float K_TILE_LABEL_GAP              = 6.0f;
constexpr float K_TILE_RING_GAP               = 2.0f;
constexpr float K_TILE_RING                   = 2.0f;
constexpr float K_TILE_RING_RATE              = 16.0f;

constexpr float K_BANNER_TILE_MIN_WIDTH = 132.0f;
constexpr float K_BANNER_TILE_ASPECT    = 0.5f;
constexpr float K_BANNER_LABEL_GAP      = 12.0f;
constexpr float K_BANNER_ROW_PADDING    = 14.0f;
constexpr float K_BANNER_REMOVE_SIZE    = 22.0f;
constexpr float K_BANNER_REMOVE_ICON    = 10.0f;
constexpr float K_BANNER_REMOVE_INSET   = 6.0f;
constexpr u8    K_BANNER_HOVER_VEIL     = 170;
constexpr Color K_IMAGE_TINT{255, 255, 255, 255};

constexpr std::string_view K_CHOOSE_BANNER_LABEL = "Choose image";
constexpr std::string_view K_CUSTOM_BANNER_TAG   = "CUSTOM";
constexpr float            K_RESET_BUTTON_RADIUS = 4.0f;

constexpr std::string_view K_CLOSE_CHOICE_LABELS[]{"Minimize to tray", "Quit"};
constexpr std::string_view K_CARET_STYLE_LABELS[]{"Bar", "Block", "Underline"};
constexpr std::string_view K_STARTUP_LABELS[]{"Off", "Minimized", "Open"};
constexpr std::string_view K_RANK_BORDER_NAMES[]{K_RANK_BORDER_LABELS[RankBorder::WINGS].name, K_RANK_BORDER_LABELS[RankBorder::HELMET].name, K_RANK_BORDER_LABELS[RankBorder::OFF].name};
constexpr std::string_view K_RANK_EMBLEM_NAMES[]{K_RANK_EMBLEM_LABELS[RankEmblem::CLASSIC].name, K_RANK_EMBLEM_LABELS[RankEmblem::HELMET].name};
constexpr std::string_view K_WEATHER_NAMES[]{K_WEATHER_LABELS[Weather::OFF].name, K_WEATHER_LABELS[Weather::SNOW].name, K_WEATHER_LABELS[Weather::RAIN].name};
const std::string_view     K_RENDERER_LABELS[]{graphics_api_name(GraphicsApi::NATIVE), graphics_api_name(GraphicsApi::OPENGL)};
constexpr float            K_THEME_LIST_WIDTH = 300.0f;

constexpr float K_THEME_DOT_SIZE              = 16.0f;
constexpr float K_THEME_DOT_OVERLAP           = 6.0f;
constexpr float K_THEME_DOT_CUTOUT            = 2.0f;
constexpr float K_CIRCLE_ROUNDNESS            = 1.0f;
constexpr float K_THEME_HOVER_PREVIEW_SECONDS = 1.0f;
constexpr Vec2  K_THEME_PREVIEW_SIZE{K_THEME_DOT_SIZE * 2.0f - K_THEME_DOT_OVERLAP, K_THEME_DOT_SIZE};

// Settings a slider moves count as unchanged until they differ by more than the slider can show.
constexpr float K_SAME_VALUE = 0.001f;

const Settings K_DEFAULT_SETTINGS{};

constexpr EnumArray<ThemeKind, std::string_view> K_THEME_NAMES = [] {
	EnumArray<ThemeKind, std::string_view> names{};
	for (const ThemeKind theme : each<ThemeKind>()) {
		names[theme] = K_THEME_LABELS[theme].name;
	}

	return names;
}();

template <auto MEMBER>
[[nodiscard]] auto at_default(const Settings* t_settings) -> bool
{
	const auto& value    = t_settings->*MEMBER;
	const auto& fallback = K_DEFAULT_SETTINGS.*MEMBER;

	if constexpr (std::is_floating_point_v<std::remove_cvref_t<decltype(value)>>) {
		return std::fabs(value - fallback) < K_SAME_VALUE;
	} else {
		return value == fallback;
	}
}

[[nodiscard]] auto fraction_in(float t_value, float t_min, float t_max) -> float
{
	return std::clamp((t_value - t_min) / (t_max - t_min), 0.0f, 1.0f);
}

[[nodiscard]] auto value_at(float t_fraction, float t_min, float t_max) -> float
{
	return t_min + std::clamp(t_fraction, 0.0f, 1.0f) * (t_max - t_min);
}

[[nodiscard]] auto header_height(const Fonts* t_fonts) -> float
{
	return std::max(K_CLOSE_BUTTON_SIZE, t_fonts->title_strong.line_height()) + K_HEADER_PADDING_Y * 2.0f;
}

[[nodiscard]] auto label_block_height(const Fonts* t_fonts) -> float
{
	return t_fonts->body.line_height() + K_LABEL_LINE_GAP + t_fonts->secondary.line_height();
}

[[nodiscard]] auto row_height(const Fonts* t_fonts) -> float
{
	return label_block_height(t_fonts) + K_TWO_LINE_PADDING_Y * 2.0f;
}

[[nodiscard]] auto group_title_height(const Fonts* t_fonts) -> float
{
	return K_GROUP_TITLE_TOP_GAP + t_fonts->secondary.line_height() + K_GROUP_TITLE_BOTTOM_GAP;
}

[[nodiscard]] auto tab_height(const Fonts* t_fonts) -> float
{
	return std::max(30.0f, t_fonts->body.line_height() + 10.0f);
}

[[nodiscard]] auto control_height(const Fonts* t_fonts) -> float
{
	return std::max(28.0f, t_fonts->body.line_height() + 8.0f);
}

[[nodiscard]] auto single_row_height(const Fonts* t_fonts) -> float
{
	return std::max(control_height(t_fonts), t_fonts->body.line_height()) + K_SINGLE_ROW_PADDING_Y * 2.0f;
}

[[nodiscard]] auto title_baseline(Rect t_row, const Fonts* t_fonts) -> float
{
	return t_row.center().y - label_block_height(t_fonts) * 0.5f + t_fonts->body.ascent;
}

[[nodiscard]] auto description_baseline(Rect t_row, const Fonts* t_fonts) -> float
{
	return t_row.center().y - label_block_height(t_fonts) * 0.5f + t_fonts->body.line_height() + K_LABEL_LINE_GAP + t_fonts->secondary.ascent;
}

[[nodiscard]] auto right_aligned_control(Rect t_row, float t_width, float t_height) -> Rect
{
	return Rect{t_row.right() - K_ROW_INSET_X - t_width, t_row.center().y - t_height * 0.5f, t_width, t_height};
}

[[nodiscard]] auto close_button_rect(Rect t_header) -> Rect
{
	return Rect{t_header.right() - K_CLOSE_BUTTON_MARGIN - K_CLOSE_BUTTON_SIZE, t_header.center().y - K_CLOSE_BUTTON_SIZE * 0.5f, K_CLOSE_BUTTON_SIZE, K_CLOSE_BUTTON_SIZE};
}

[[nodiscard]] auto dropdown_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	return right_aligned_control(t_row, K_CONTROL_COLUMN_WIDTH, control_height(t_fonts));
}

[[nodiscard]] auto pattern_select_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	float widest = 0.0f;
	for (const OptionLabel& label : K_BACKGROUND_LABELS) {
		widest = std::max(widest, text_width(t_fonts->body, label.name));
	}

	return right_aligned_control(t_row, std::ceil(widest + K_PATTERN_SELECT_PADDING + K_PATTERN_SELECT_CHEVRON_ROOM), control_height(t_fonts));
}

[[nodiscard]] auto stepper_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	return right_aligned_control(t_row, K_STEPPER_WIDTH, control_height(t_fonts));
}

[[nodiscard]] auto stepper_minus(Rect t_stepper) -> Rect
{
	return Rect{t_stepper.x, t_stepper.y, t_stepper.h, t_stepper.h};
}

[[nodiscard]] auto stepper_plus(Rect t_stepper) -> Rect
{
	return Rect{t_stepper.right() - t_stepper.h, t_stepper.y, t_stepper.h, t_stepper.h};
}

[[nodiscard]] auto toggle_rect(Rect t_row) -> Rect
{
	return right_aligned_control(t_row, 32.0f, 18.0f);
}

[[nodiscard]] auto swatch_rect(Rect t_row) -> Rect
{
	return right_aligned_control(t_row, K_SWATCH_SIZE, K_SWATCH_SIZE);
}

[[nodiscard]] auto riot_client_button_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	return right_aligned_control(t_row, 96.0f, control_height(t_fonts));
}

[[nodiscard]] auto master_password_button_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	return right_aligned_control(t_row, 140.0f, control_height(t_fonts));
}

[[nodiscard]] auto uppercase_into(std::string_view t_text, char (&t_buffer)[K_GROUP_TITLE_CAPACITY]) -> std::string_view
{
	const std::string_view shown = t_text.substr(0, std::min(t_text.size(), K_GROUP_TITLE_CAPACITY));

	std::ranges::transform(shown, t_buffer, [](char t_character) { return static_cast<char>(std::toupper(static_cast<unsigned char>(t_character))); });

	return std::string_view{t_buffer, shown.size()};
}

[[nodiscard]] auto slider_readout_room(const Fonts* t_fonts) -> float
{
	float widest = 0.0f;

	for (const std::string_view sample : K_SLIDER_READOUT_SAMPLES) {
		widest = std::max(widest, text_width(t_fonts->secondary, sample));
	}

	return std::ceil(K_SLIDER_READOUT_GAP + widest);
}

[[nodiscard]] auto slider_control_rect(Rect t_row, const Fonts* t_fonts) -> Rect
{
	const Rect control = right_aligned_control(t_row, K_SLIDER_WIDTH + slider_readout_room(t_fonts), control_height(t_fonts));

	return Rect{control.x, control.y, K_SLIDER_WIDTH, control.h};
}

[[nodiscard]] auto reset_button_rect(Rect t_control, Rect t_row) -> Rect
{
	return Rect{t_control.x - K_RESET_COLUMN, t_row.center().y - K_RESET_BUTTON_SIZE * 0.5f, K_RESET_BUTTON_SIZE, K_RESET_BUTTON_SIZE};
}

[[nodiscard]] auto label_right_edge(Rect t_control) -> float
{
	return t_control.x - K_RESET_COLUMN - K_LABEL_CONTROL_GAP;
}

[[nodiscard]] auto inline_slider_rect(Rect t_row, Rect t_control, float t_left, const Fonts* t_fonts) -> Rect
{
	const float height = control_height(t_fonts);
	const float right  = t_control.x - K_RESET_COLUMN - K_LABEL_CONTROL_GAP - slider_readout_room(t_fonts);
	const float width  = std::clamp(right - t_left, 0.0f, K_SLIDER_WIDTH);

	return Rect{right - width, t_row.center().y - height * 0.5f, width, height};
}

[[nodiscard]] auto slider_fraction_at(Rect t_slider, float t_x) -> float
{
	return t_slider.w > 0.0f ? std::clamp((t_x - t_slider.x) / t_slider.w, 0.0f, 1.0f) : 0.0f;
}

[[nodiscard]] auto circle_at(Vec2 t_center, float t_radius) -> Rect
{
	return Rect{t_center.x - t_radius, t_center.y - t_radius, t_radius * 2.0f, t_radius * 2.0f};
}

auto draw_row_label(DrawList* t_draw_list, const Fonts* t_fonts, Rect t_row, const char* t_title, const char* t_description, float t_right_edge, u8 t_alpha) -> void
{
	const Font& title = t_fonts->body;
	const float x     = t_row.x + K_ROW_INSET_X;
	const float room  = t_right_edge - x;

	if (*t_description == '\0') {
		const Vec2 centered_baseline{x, title.centered_baseline(t_row)};
		draw_text_truncated(t_draw_list, title, centered_baseline, t_title, room, faded(g_theme.text, t_alpha));
		return;
	}

	const Vec2 title_at{x, title_baseline(t_row, t_fonts)};
	const Vec2 description_at{x, description_baseline(t_row, t_fonts)};

	draw_text_truncated(t_draw_list, title, title_at, t_title, room, faded(g_theme.text, t_alpha));
	draw_text_truncated(t_draw_list, t_fonts->secondary, description_at, t_description, room, faded(g_theme.text_dim, t_alpha));
}

[[nodiscard]] auto accent_for_theme(ThemeKind t_from, Color t_accent, ThemeKind t_to) -> Color
{
	const bool follows_theme = t_accent == theme_preset(t_from).default_accent;
	return follows_theme ? theme_preset(t_to).default_accent : t_accent;
}

auto draw_knob(DrawList* t_draw_list, Rect t_knob, Color t_fill, u8 t_alpha) -> void
{
	const Color ring = faded(contrasting_outline(t_fill), t_alpha);
	t_draw_list->add_bordered_rect(t_knob, rounded(t_knob.w * 0.5f), faded(t_fill, t_alpha), ring, K_KNOB_RING);
}

auto draw_toggle(DrawList* t_draw_list, Rect t_toggle, float t_on, Color t_accent, u8 t_alpha) -> void
{
	const Color track = mix(g_theme.track, t_accent, t_on);
	t_draw_list->add_rounded_rect(t_toggle, rounded(t_toggle.h * 0.5f), faded(track, t_alpha));

	const float knob_size = t_toggle.h - 6.0f;
	const Rect  knob{t_toggle.x + 3.0f + (t_toggle.w - t_toggle.h) * t_on, t_toggle.y + 3.0f, knob_size, knob_size};
	draw_knob(t_draw_list, knob, contrasting_text(track), t_alpha);
}

auto draw_inset_control(DrawList* t_draw_list, Rect t_rect, Color t_border, u8 t_alpha) -> void
{
	t_draw_list->add_bordered_rect(t_rect, rounded(K_CONTROL_RADIUS), faded(g_theme.field, t_alpha), faded(t_border, t_alpha), 1.0f);
}

struct SliderLook {
	std::string_view readout;
	float            fraction;
	float            hover;
	Color            accent;
	u32              steps;
};

auto draw_slider(DrawList* t_draw_list, const Font& t_font, Rect t_slider, const SliderLook& t_look, u8 t_alpha) -> void
{
	const float          hover = t_look.hover;
	const Rect           bar{t_slider.x, snapped_to_pixel(t_slider.center().y - K_SLIDER_BAR_HEIGHT * 0.5f), t_slider.w, K_SLIDER_BAR_HEIGHT};
	const Rect           filled{bar.x, bar.y, bar.w * std::clamp(t_look.fraction, 0.0f, 1.0f), bar.h};
	const Vec2           thumb{filled.right(), bar.center().y};
	const float          radius = K_SLIDER_THUMB_RADIUS + K_SLIDER_THUMB_GROW * hover;
	const Rect           knob   = circle_at(thumb, radius);
	const Vec2           readout_at{bar.right() + K_SLIDER_READOUT_GAP, t_font.centered_baseline(t_slider)};
	const auto           hover_alpha = static_cast<u8>(t_alpha * hover);
	const RoundnessScope circles{K_CIRCLE_ROUNDNESS};

	t_draw_list->add_rounded_rect(bar, rounded(bar.h * 0.5f), faded(g_theme.control, t_alpha));

	if (filled.w > 0.0f) {
		t_draw_list->add_rounded_rect(filled, rounded(bar.h * 0.5f), faded(t_look.accent, t_alpha));
	}

	if (t_look.steps > 1 && hover_alpha > 0) {
		for (const u32 i : std::views::iota(1u, t_look.steps)) {
			const float x    = bar.x + bar.w * static_cast<float>(i) / static_cast<float>(t_look.steps);
			const Color tick = x <= filled.right() ? with_alpha(contrasting_text(t_look.accent), 150) : g_theme.text_faint;
			const Rect  dot  = circle_at(Vec2{x, thumb.y}, K_SLIDER_TICK_SIZE * 0.5f);

			t_draw_list->add_rounded_rect(dot, rounded(K_SLIDER_TICK_SIZE * 0.5f), faded(tick, hover_alpha));
		}
	}

	t_draw_list->add_shadow(knob, radius, K_SLIDER_THUMB_BLUR, faded(with_alpha(g_theme.shadow, to_alpha(K_SLIDER_THUMB_SHADOW)), t_alpha));
	draw_knob(t_draw_list, knob, K_SLIDER_THUMB_COLOR, t_alpha);
	draw_text(t_draw_list, t_font, readout_at, t_look.readout, faded(mix(g_theme.text_dim, g_theme.text, hover), t_alpha));
}

auto draw_select(DrawList* t_draw_list, const Font& t_font, Rect t_rect, std::string_view t_label, bool t_open, bool t_hovered, Color t_accent, u8 t_alpha) -> void
{
	constexpr Vec2 CHEVRON_SIZE{9.0f, 5.0f};

	const float chrome      = K_SELECT_PADDING * 2.0f + K_SELECT_CHEVRON_GAP + CHEVRON_SIZE.x;
	const float label_width = std::min(text_width(t_font, t_label), std::max(0.0f, t_rect.w - chrome));
	const float pill_width  = std::ceil(label_width + chrome);
	const Rect  pill{t_rect.right() - pill_width, t_rect.y, pill_width, t_rect.h};
	const Rect  chevron{pill.right() - K_SELECT_PADDING - CHEVRON_SIZE.x, pill.center().y - CHEVRON_SIZE.y * 0.5f, CHEVRON_SIZE.x, CHEVRON_SIZE.y};
	const Vec2  label_baseline{pill.x + K_SELECT_PADDING, t_font.centered_baseline(pill)};
	const Color fill          = t_open || t_hovered ? g_theme.control_hover : g_theme.control;
	const Color chevron_color = t_open || t_hovered ? g_theme.text_dim : g_theme.text_faint;

	t_draw_list->add_rounded_rect(pill, rounded(K_CONTROL_RADIUS), faded(fill, t_alpha));

	if (t_open) {
		t_draw_list->add_rounded_outline(pill, rounded(K_CONTROL_RADIUS), 1.0f, faded(t_accent, t_alpha));
	}

	draw_text_truncated(t_draw_list, t_font, label_baseline, t_label, std::ceil(label_width), faded(g_theme.text, t_alpha));
	controls::draw_chevron(t_draw_list, chevron, t_open, faded(chevron_color, t_alpha));
}

auto draw_stepper(DrawList* t_draw_list, const Font& t_font, Rect t_stepper, float t_value, u8 t_alpha) -> void
{
	constexpr float GLYPH_HALF      = 4.5f;
	constexpr float GLYPH_THICKNESS = 1.5f;

	const Vec2  minus = stepper_minus(t_stepper).center();
	const Vec2  plus  = stepper_plus(t_stepper).center();
	const Color glyph = faded(g_theme.text_dim, t_alpha);

	const Vec2 minus_left{minus.x - GLYPH_HALF, minus.y};
	const Vec2 minus_right{minus.x + GLYPH_HALF, minus.y};
	const Vec2 plus_left{plus.x - GLYPH_HALF, plus.y};
	const Vec2 plus_right{plus.x + GLYPH_HALF, plus.y};
	const Vec2 plus_top{plus.x, plus.y - GLYPH_HALF};
	const Vec2 plus_bottom{plus.x, plus.y + GLYPH_HALF};

	draw_inset_control(t_draw_list, t_stepper, g_theme.separator, t_alpha);
	t_draw_list->add_line(minus_left, minus_right, GLYPH_THICKNESS, glyph);
	t_draw_list->add_line(plus_left, plus_right, GLYPH_THICKNESS, glyph);
	t_draw_list->add_line(plus_top, plus_bottom, GLYPH_THICKNESS, glyph);

	char                   buffer[8];
	const std::string_view value = format_into(buffer, "{}", std::lround(t_value));

	draw_text_centered(t_draw_list, t_font, t_stepper, value, faded(g_theme.text, t_alpha));
}

auto draw_reset_button(DrawList* t_draw_list, const Texture* t_icon, Rect t_button, float t_visible, float t_spin, bool t_hovered, u8 t_alpha) -> void
{
	if (t_visible <= 0.01f) return;

	const auto alpha = static_cast<u8>(t_alpha * t_visible);

	if (t_hovered) {
		t_draw_list->add_rounded_rect(t_button, rounded(K_RESET_BUTTON_RADIUS), faded(g_theme.control_hover, alpha));
	}

	const Rect  icon  = t_button.centered(K_RESET_ICON_SIZE, K_RESET_ICON_SIZE);
	const float angle = -t_spin * 2.0f * std::numbers::pi_v<float>;
	const Color tint  = t_hovered ? g_theme.text : g_theme.text_dim;

	t_draw_list->add_rotated_image(icon, angle, t_icon, faded(tint, alpha));
}

[[nodiscard]] auto auto_lock_stop(u32 t_minutes) -> u32
{
	if (t_minutes == 0) return K_AUTO_LOCK_STOP_COUNT - 1;

	const auto distance = [t_minutes](u32 t_stop) {
		const u32 stop = K_AUTO_LOCK_STOPS[t_stop];
		return t_minutes > stop ? t_minutes - stop : stop - t_minutes;
	};

	const auto timed_stops = std::views::iota(0u, K_AUTO_LOCK_STOP_COUNT - 1);

	return std::ranges::min(timed_stops, {}, distance);
}

[[nodiscard]] auto auto_lock_label(u32 t_minutes, char (&t_buffer)[16]) -> std::string_view
{
	if (t_minutes == 0) return "Never";
	if (t_minutes == 60) return "1 hour";

	return format_into(t_buffer, "{} min", t_minutes);
}

[[nodiscard]] auto matches_every_word(std::string_view t_query, std::span<const std::string_view> t_fields) -> bool
{
	usize start = 0;

	while (start < t_query.size()) {
		const usize            end  = std::min(t_query.find(' ', start), t_query.size());
		const std::string_view word = t_query.substr(start, end - start);
		start                       = end + 1;

		if (word.empty()) continue;

		const bool found = std::ranges::any_of(t_fields, [word](std::string_view t_field) { return find_ignoring_case(t_field, word) != std::string_view::npos; });
		if (!found) return false;
	}

	return true;
}

auto draw_theme_preview(DrawList* t_draw_list, Rect t_preview, ThemeKind t_kind, Color t_backdrop, u8 t_alpha) -> void
{
	const RoundnessScope circles{K_CIRCLE_ROUNDNESS};

	const Theme& preset = theme_preset(t_kind);
	const float  radius = K_THEME_DOT_SIZE * 0.5f;
	const Rect   background_dot{t_preview.x, t_preview.center().y - radius, K_THEME_DOT_SIZE, K_THEME_DOT_SIZE};
	const Rect   accent_dot{t_preview.right() - K_THEME_DOT_SIZE, background_dot.y, K_THEME_DOT_SIZE, K_THEME_DOT_SIZE};

	t_draw_list->add_bordered_rect(background_dot, rounded(radius), faded(preset.window, t_alpha), faded(preset.border, t_alpha), 1.0f);
	t_draw_list->add_rounded_rect(accent_dot.inset(-K_THEME_DOT_CUTOUT), rounded(radius + K_THEME_DOT_CUTOUT), faded(t_backdrop, t_alpha));
	t_draw_list->add_rounded_rect(accent_dot, rounded(radius), faded(preset.default_accent, t_alpha));
}
}

const EnumArray<SettingsPanel::SettingsTab, std::string_view> SettingsPanel::K_TAB_NAMES{{"Appearance", "Behavior", "Accounts", "Privacy", "Security", "Debug"}};
const EnumArray<SettingsPanel::SettingsTab, Asset>            SettingsPanel::K_TAB_ICONS{{Asset::ICON_IMAGE, Asset::ICON_SETTINGS, Asset::ICON_ACCOUNT, Asset::ICON_EYE_HIDDEN, Asset::ICON_LOCK, Asset::ICON_FILE}};

const EnumArray<SettingsPanel::SettingsGroup, SettingsPanel::GroupSpec> SettingsPanel::K_GROUPS{{
	{SettingsTab::APPEARANCE, "Look"},
	{SettingsTab::APPEARANCE, "Background"},
	{SettingsTab::APPEARANCE, "Game banners"},
	{SettingsTab::APPEARANCE, "Text"},
	{SettingsTab::APPEARANCE, "Cursor"},
	{SettingsTab::APPEARANCE, "Glass"},
	{SettingsTab::BEHAVIOR, "Motion"},
	{SettingsTab::BEHAVIOR, "General"},
	{SettingsTab::BEHAVIOR, "Riot Client"},
	{SettingsTab::ACCOUNTS, "Ranks"},
	{SettingsTab::ACCOUNTS, "Adding accounts"},
	{SettingsTab::PRIVACY, "Protection"},
	{SettingsTab::SECURITY, "Vault"},
	{SettingsTab::DEBUG, "Diagnostics"},
}};

const SettingsPanel::RowSpec SettingsPanel::K_ROW_SPECS[]{
	{&Rows::theme, SettingsGroup::LOOK, "Theme", "", "dark light mode palette colour colors interface"},
	{&Rows::accent, SettingsGroup::LOOK, "Accent color", "", "colour highlight buttons"},
	{&Rows::corner_roundness, SettingsGroup::LOOK, "Corner roundness", "", "radius rounded corners"},
	{&Rows::background, SettingsGroup::BACKGROUND, "Pattern", "",
     "background backdrop texture dots grid lines polka topography starfield stars scanlines crosshatch wallpaper "
     "strength intensity opacity subtle"},
	{&Rows::background_light, SettingsGroup::BACKGROUND, "Soft light", "", "background backdrop glow gradient top light depth strength intensity"},
	{&Rows::background_grain, SettingsGroup::BACKGROUND, "Grain", "", "background backdrop noise film texture strength intensity"},
	{&Rows::weather, SettingsGroup::BACKGROUND, "Weather", "Snow or rain falling behind your games. Uses a bit more power.", "snow rain winter snowfall rainfall storm seasonal christmas effect"},
	{&Rows::snow_speed, SettingsGroup::BACKGROUND, "Speed", "", "snow weather fall falling speed fast slow"},
	{&Rows::snow_angle, SettingsGroup::BACKGROUND, "Direction", "", "snow weather wind direction angle lean slant drift"},
	{&Rows::rain_speed, SettingsGroup::BACKGROUND, "Speed", "", "rain weather fall falling speed fast slow"},
	{&Rows::rain_angle, SettingsGroup::BACKGROUND, "Direction", "", "rain weather wind direction angle lean slant"},
	{&Rows::banners, SettingsGroup::BANNERS, "Banners", "Use your own PNG or JPEG behind any game.", "banner image picture wallpaper custom png jpeg jpg art background game"},
	{&Rows::font, SettingsGroup::TEXT, "Font", "", "typeface family text"},
	{&Rows::font_size, SettingsGroup::TEXT, "Font size", "", "text scale zoom bigger interface"},
	{&Rows::secondary_font_size, SettingsGroup::TEXT, "Small text size", "", "secondary font labels hints scale smaller"},
	{&Rows::caret_style, SettingsGroup::CURSOR, "Cursor style", "", "caret text typing shape bar beam line block underline"},
	{&Rows::caret_trail, SettingsGroup::CURSOR, "Cursor trail", "", "caret typing smooth smear glide hop neovide kitty strength length"},
	{&Rows::glass, SettingsGroup::GLASS, "Frosted glass", "", "blur popups menus translucent transparent acrylic vibrancy frost background strength tint opacity"},
	{&Rows::glass_tint, SettingsGroup::GLASS, "Tint", "", "glass tint popups menus opacity darkness transparency see through"},
	{&Rows::animations, SettingsGroup::MOTION, "Animations", "", "motion effects reduce animate popups speed fast slow"},
	{&Rows::notifications, SettingsGroup::GENERAL, "Notifications", "", "toast popup alert confirmation messages"},
	{&Rows::start_with_system, SettingsGroup::GENERAL, "Start with Windows", "", "startup boot sign in login launch automatically autostart run minimized tray open hidden"},
	{&Rows::close_to_tray, SettingsGroup::GENERAL, "When closing", "", "close to tray minimize quit exit background system tray hide"},
	{&Rows::renderer, SettingsGroup::GENERAL, "Renderer", "Restart Pulsar to switch.", "graphics gpu direct3d directx metal opengl driver"},
	{&Rows::riot_client, SettingsGroup::RIOT_CLIENT, "Location", "Found automatically when you log in.", "riot client path folder install location exe riotclientservices browse locate find launcher"},
	{&Rows::launch_game, SettingsGroup::RIOT_CLIENT, "Launch game after login", "Presses Play once you're signed in.", "auto play autoplay start game launch automatically play button"},
	{&Rows::hide_riot_client, SettingsGroup::RIOT_CLIENT, "Hide Riot Client during login", "Signs in out of sight. Shows the client if it needs you.", "invisible background stealth focus steal hidden window minimized quiet"},
	{&Rows::look_up_ranks, SettingsGroup::RANKS, "Ranks and icons", "Looks up each Riot ID on OP.GG for its icon, level and rank.", "opgg op.gg profile icon level rank tier lp lookup online stats"},
	{&Rows::rank_emblem, SettingsGroup::RANKS, "Rank emblem", "The art used for each rank.", "emblem helmet classic crest icon tier badge art style"},
	{&Rows::rank_border, SettingsGroup::RANKS, "Rank border", "Frames each profile icon with its rank.", "wings frame border emblem crest avatar profile icon tier decoration"},
	{&Rows::ask_for_riot_id, SettingsGroup::ADDING_ACCOUNTS, "Ask for a Riot ID", "New accounts start with the Riot ID and region fields.", "riot id name tag region new add account form"},
	{&Rows::hide_from_capture, SettingsGroup::PROTECTION, "Hide from screen capture", "Hide Pulsar from screenshares, recordings and screenshots.", "stream record share obs discord"},
	{&Rows::block_overlay_injection, SettingsGroup::PROTECTION, "Block overlay injection", "Block overlays and keyloggers. Restart to apply.", "security inject dll"},
	{&Rows::auto_lock, SettingsGroup::VAULT, "Auto-lock", "Lock the vault after being idle.", "timeout idle inactive away"},
	{&Rows::master_password, SettingsGroup::VAULT, "Master password", "Encrypts saved passwords.", "change reset vault encryption"},
	{&Rows::live_view, SettingsGroup::DIAGNOSTICS, "Live view of hidden client", "Mirrors the hidden Riot Client in a corner while logging in.", "debug preview mirror watch see hidden riot client login window"},
	{&Rows::diagnostic_log, SettingsGroup::DIAGNOSTICS, "Diagnostic log", "Writes what Pulsar does to its logs folder, for bug reports.", "debug logging log file trace troubleshoot report bug"},
};

const EnumArray<SettingsPanel::SliderKind, SettingsPanel::SliderSpec> SettingsPanel::K_SLIDERS{{
	{
		.row   = &Rows::corner_roundness,
		.place = SliderPlace::OWN_ROW,
		.value = &Settings::corner_roundness,
		.min   = K_CORNER_ROUNDNESS_MIN,
		.max   = K_CORNER_ROUNDNESS_MAX,
		.shown = nullptr,
	},
	{
		.row   = &Rows::background,
		.place = SliderPlace::INLINE,
		.value = &Settings::background_intensity,
		.min   = 0.0f,
		.max   = 1.0f,
		.shown = [](const Settings* t_settings) { return t_settings->background_style != BackgroundStyle::NONE; },
	},
	{
		.row   = &Rows::background_light,
		.place = SliderPlace::INLINE,
		.value = &Settings::background_light_intensity,
		.min   = 0.0f,
		.max   = 1.0f,
		.shown = [](const Settings* t_settings) { return t_settings->background_light; },
	},
	{
		.row   = &Rows::background_grain,
		.place = SliderPlace::INLINE,
		.value = &Settings::background_grain_intensity,
		.min   = 0.0f,
		.max   = 1.0f,
		.shown = [](const Settings* t_settings) { return t_settings->background_grain; },
	},
	{
		.row   = &Rows::snow_speed,
		.place = SliderPlace::OPTION_ROW,
		.value = &Settings::snow_speed,
		.min   = K_WEATHER_SPEED_MIN,
		.max   = K_WEATHER_SPEED_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->weather == Weather::SNOW; },
	},
	{
		.row   = &Rows::snow_angle,
		.place = SliderPlace::OPTION_ROW,
		.value = &Settings::snow_angle,
		.min   = K_WEATHER_ANGLE_MIN,
		.max   = K_WEATHER_ANGLE_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->weather == Weather::SNOW; },
	},
	{
		.row   = &Rows::rain_speed,
		.place = SliderPlace::OPTION_ROW,
		.value = &Settings::rain_speed,
		.min   = K_WEATHER_SPEED_MIN,
		.max   = K_WEATHER_SPEED_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->weather == Weather::RAIN; },
	},
	{
		.row   = &Rows::rain_angle,
		.place = SliderPlace::OPTION_ROW,
		.value = &Settings::rain_angle,
		.min   = K_WEATHER_ANGLE_MIN,
		.max   = K_WEATHER_ANGLE_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->weather == Weather::RAIN; },
	},
	{
		.row   = &Rows::caret_trail,
		.place = SliderPlace::INLINE,
		.value = &Settings::caret_trail_strength,
		.min   = 0.0f,
		.max   = 1.0f,
		.shown = [](const Settings* t_settings) { return t_settings->caret_trail; },
	},
	{
		.row   = &Rows::glass,
		.place = SliderPlace::INLINE,
		.value = &Settings::glass_blur,
		.min   = 0.0f,
		.max   = 1.0f,
		.shown = [](const Settings* t_settings) { return t_settings->glass; },
	},
	{
		.row   = &Rows::glass_tint,
		.place = SliderPlace::OPTION_ROW,
		.value = &Settings::glass_tint,
		.min   = K_GLASS_TINT_MIN,
		.max   = K_GLASS_TINT_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->glass; },
	},
	{
		.row   = &Rows::animations,
		.place = SliderPlace::BESIDE_TOGGLE,
		.value = &Settings::animation_speed,
		.min   = K_ANIMATION_SPEED_MIN,
		.max   = K_ANIMATION_SPEED_MAX,
		.shown = [](const Settings* t_settings) { return t_settings->animations_enabled; },
	},
	{
		.row   = &Rows::auto_lock,
		.place = SliderPlace::OWN_ROW,
		.value = nullptr,
		.min   = 0.0f,
		.max   = 0.0f,
		.shown = nullptr,
	},
}};

const EnumArray<SettingsPanel::ChoiceKind, SettingsPanel::ChoiceSpec> SettingsPanel::K_CHOICES{{
	{
		.row    = &Rows::caret_style,
		.labels = K_CARET_STYLE_LABELS,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->caret_style); },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->caret_style = enum_at<CaretStyle>(t_segment); },
	},
	{
		.row    = &Rows::start_with_system,
		.labels = K_STARTUP_LABELS,
		.chosen = [](const Settings* t_settings) -> u32 {
			if (!t_settings->start_with_system) return 0;
			return t_settings->start_minimized ? 1 : 2;
		},
		.choose =
			[](Settings* t_settings, u32 t_segment) {
				t_settings->start_with_system = t_segment > 0;
				t_settings->start_minimized   = t_segment > 0 ? t_segment == 1 : t_settings->start_minimized;
			},
	},
	{
		.row    = &Rows::close_to_tray,
		.labels = K_CLOSE_CHOICE_LABELS,
		.chosen = [](const Settings* t_settings) -> u32 { return t_settings->close_to_tray ? 0 : 1; },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->close_to_tray = t_segment == 0; },
	},
	{
		.row    = &Rows::renderer,
		.labels = K_RENDERER_LABELS,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->renderer); },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->renderer = enum_at<GraphicsApi>(t_segment); },
	},
	{
		.row    = &Rows::rank_border,
		.labels = K_RANK_BORDER_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->rank_border); },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->rank_border = enum_at<RankBorder>(t_segment); },
	},
	{
		.row    = &Rows::rank_emblem,
		.labels = K_RANK_EMBLEM_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->rank_emblem); },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->rank_emblem = enum_at<RankEmblem>(t_segment); },
	},
	{
		.row    = &Rows::weather,
		.labels = K_WEATHER_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->weather); },
		.choose = [](Settings* t_settings, u32 t_segment) { t_settings->weather = enum_at<Weather>(t_segment); },
	},
}};

template <auto MEMBER>
auto SettingsPanel::restore_default(SettingsPanel* t_panel) -> void
{
	t_panel->m_settings->*MEMBER = K_DEFAULT_SETTINGS.*MEMBER;
}

const EnumArray<SettingsPanel::ResettableSetting, SettingsPanel::ResetSpec> SettingsPanel::K_RESETS{{
	{&Rows::theme, ResetAnchor::DROPDOWN, at_default<&Settings::theme>, [](SettingsPanel* t_panel) { t_panel->select_theme(K_DEFAULT_SETTINGS.theme); }},
	{&Rows::font, ResetAnchor::DROPDOWN, [](const Settings* t_settings) { return std::string_view{t_settings->font_name} == K_DEFAULT_SETTINGS.font_name; }, [](SettingsPanel* t_panel) { t_panel->restore_font(); }},
	{&Rows::font_size, ResetAnchor::STEPPER, at_default<&Settings::font_size>, [](SettingsPanel* t_panel) { t_panel->restore_font_size(&Settings::font_size); }},
	{&Rows::secondary_font_size, ResetAnchor::STEPPER, at_default<&Settings::secondary_font_size>, [](SettingsPanel* t_panel) { t_panel->restore_font_size(&Settings::secondary_font_size); }},
	{&Rows::accent, ResetAnchor::SWATCH, [](const Settings* t_settings) { return t_settings->accent == theme_preset(t_settings->theme).default_accent; },
     [](SettingsPanel* t_panel) {
		 t_panel->m_settings->accent = theme_preset(t_panel->m_settings->theme).default_accent;
		 t_panel->m_color_picker.close();
	 }},
	{&Rows::corner_roundness, ResetAnchor::SLIDER, at_default<&Settings::corner_roundness>, restore_default<&Settings::corner_roundness>},
	{&Rows::background, ResetAnchor::PATTERN_SELECT, at_default<&Settings::background_style>, restore_default<&Settings::background_style>},
	{&Rows::background, ResetAnchor::SLIDER, at_default<&Settings::background_intensity>, restore_default<&Settings::background_intensity>},
	{&Rows::background_light, ResetAnchor::TOGGLE, at_default<&Settings::background_light>, restore_default<&Settings::background_light>},
	{&Rows::background_light, ResetAnchor::SLIDER, at_default<&Settings::background_light_intensity>, restore_default<&Settings::background_light_intensity>},
	{&Rows::background_grain, ResetAnchor::TOGGLE, at_default<&Settings::background_grain>, restore_default<&Settings::background_grain>},
	{&Rows::background_grain, ResetAnchor::SLIDER, at_default<&Settings::background_grain_intensity>, restore_default<&Settings::background_grain_intensity>},
	{&Rows::weather, ResetAnchor::DROPDOWN, at_default<&Settings::weather>, restore_default<&Settings::weather>},
	{&Rows::snow_speed, ResetAnchor::SLIDER, at_default<&Settings::snow_speed>, restore_default<&Settings::snow_speed>},
	{&Rows::snow_angle, ResetAnchor::SLIDER, at_default<&Settings::snow_angle>, restore_default<&Settings::snow_angle>},
	{&Rows::rain_speed, ResetAnchor::SLIDER, at_default<&Settings::rain_speed>, restore_default<&Settings::rain_speed>},
	{&Rows::rain_angle, ResetAnchor::SLIDER, at_default<&Settings::rain_angle>, restore_default<&Settings::rain_angle>},
	{&Rows::caret_style, ResetAnchor::DROPDOWN, at_default<&Settings::caret_style>, restore_default<&Settings::caret_style>},
	{&Rows::caret_trail, ResetAnchor::TOGGLE, at_default<&Settings::caret_trail>, restore_default<&Settings::caret_trail>},
	{&Rows::caret_trail, ResetAnchor::SLIDER, at_default<&Settings::caret_trail_strength>, restore_default<&Settings::caret_trail_strength>},
	{&Rows::glass, ResetAnchor::TOGGLE, at_default<&Settings::glass>, restore_default<&Settings::glass>},
	{&Rows::glass, ResetAnchor::SLIDER, at_default<&Settings::glass_blur>, restore_default<&Settings::glass_blur>},
	{&Rows::glass_tint, ResetAnchor::SLIDER, at_default<&Settings::glass_tint>, restore_default<&Settings::glass_tint>},
	{&Rows::animations, ResetAnchor::TOGGLE, at_default<&Settings::animations_enabled>, restore_default<&Settings::animations_enabled>},
	{&Rows::animations, ResetAnchor::SLIDER, at_default<&Settings::animation_speed>, restore_default<&Settings::animation_speed>},
	{&Rows::notifications, ResetAnchor::TOGGLE, at_default<&Settings::show_notifications>, restore_default<&Settings::show_notifications>},
	{&Rows::start_with_system, ResetAnchor::DROPDOWN, [](const Settings* t_settings) { return at_default<&Settings::start_with_system>(t_settings) && at_default<&Settings::start_minimized>(t_settings); },
     [](SettingsPanel* t_panel) {
		 restore_default<&Settings::start_with_system>(t_panel);
		 restore_default<&Settings::start_minimized>(t_panel);
	 }},
	{&Rows::close_to_tray, ResetAnchor::DROPDOWN, at_default<&Settings::close_to_tray>, restore_default<&Settings::close_to_tray>},
	{&Rows::renderer, ResetAnchor::DROPDOWN, at_default<&Settings::renderer>, restore_default<&Settings::renderer>},
	{&Rows::riot_client, ResetAnchor::BROWSE_BUTTON, [](const Settings* t_settings) { return t_settings->riot_client_path[0] == '\0'; },
     [](SettingsPanel* t_panel) {
		 t_panel->m_settings->riot_client_path[0] = '\0';
		 t_panel->m_commands->push(Command{.type = CommandType::SAVE_CHANGES});
	 }},
	{&Rows::launch_game, ResetAnchor::TOGGLE, at_default<&Settings::launch_game_after_login>, restore_default<&Settings::launch_game_after_login>},
	{&Rows::hide_riot_client, ResetAnchor::TOGGLE, at_default<&Settings::hide_riot_client_during_login>, restore_default<&Settings::hide_riot_client_during_login>},
	{&Rows::look_up_ranks, ResetAnchor::TOGGLE, at_default<&Settings::look_up_ranks>, restore_default<&Settings::look_up_ranks>},
	{&Rows::rank_border, ResetAnchor::DROPDOWN, at_default<&Settings::rank_border>, restore_default<&Settings::rank_border>},
	{&Rows::rank_emblem, ResetAnchor::DROPDOWN, at_default<&Settings::rank_emblem>, restore_default<&Settings::rank_emblem>},
	{&Rows::ask_for_riot_id, ResetAnchor::TOGGLE, at_default<&Settings::ask_for_riot_id>, restore_default<&Settings::ask_for_riot_id>},
	{&Rows::hide_from_capture, ResetAnchor::TOGGLE, at_default<&Settings::hide_from_capture>, restore_default<&Settings::hide_from_capture>},
	{&Rows::block_overlay_injection, ResetAnchor::TOGGLE, at_default<&Settings::block_overlay_injection>, restore_default<&Settings::block_overlay_injection>},
	{&Rows::auto_lock, ResetAnchor::SLIDER, at_default<&Settings::auto_lock_minutes>, restore_default<&Settings::auto_lock_minutes>},
	{&Rows::live_view, ResetAnchor::TOGGLE, at_default<&Settings::show_live_view_of_hidden_client>, restore_default<&Settings::show_live_view_of_hidden_client>},
	{&Rows::diagnostic_log, ResetAnchor::TOGGLE, at_default<&Settings::write_diagnostic_log>, restore_default<&Settings::write_diagnostic_log>},
}};

SettingsPanel::SettingsPanel(Settings* t_settings, const Library* t_library, Fonts* t_fonts, Renderer* t_renderer, const os::Window* t_window, const Assets* t_assets, CommandQueue* t_commands)
	: m_settings(t_settings)
	, m_library(t_library)
	, m_fonts(t_fonts)
	, m_renderer(t_renderer)
	, m_window(t_window)
	, m_assets(t_assets)
	, m_commands(t_commands)
	, m_font_list(t_fonts,
                  t_assets,
                  t_settings,
                  ListPopupOptions{
					  .search_placeholder = "Search fonts...",
					  .empty_message      = "No fonts match your search",
					  .min_width          = K_FONT_LIST_WIDTH,
					  .item_font          = [this](u32 t_item) { return font_sample(t_item); },
				  })
	, m_theme_list(t_fonts,
                   t_assets,
                   t_settings,
                   ListPopupOptions{
					   .search_placeholder    = "Search themes",
					   .empty_message         = "No themes match your search",
					   .min_width             = K_THEME_LIST_WIDTH,
					   .preview_size          = K_THEME_PREVIEW_SIZE,
					   .draw_preview          = [](DrawList* t_draw_list, Rect t_preview, u32 t_theme, Color t_backdrop, u8 t_alpha) { draw_theme_preview(t_draw_list, t_preview, enum_at<ThemeKind>(t_theme), t_backdrop, t_alpha); },
					   .hover_preview_seconds = K_THEME_HOVER_PREVIEW_SECONDS,
				   })
	, m_color_picker(t_fonts, t_assets)
	, m_choice_list(t_fonts, t_assets, t_settings, ListPopupOptions{})
{
	m_search.set_max_length(K_SEARCH_MAX_LENGTH);
	m_search.m_placeholder = "Search settings";

	sync_with_settings();
	start_font_scan();
}

auto SettingsPanel::sync_with_settings() -> void
{
	refresh_font_label();

	m_font_size_shown           = m_settings->font_size;
	m_secondary_font_size_shown = m_settings->secondary_font_size;
	m_accent_shown[0]           = m_settings->accent.r;
	m_accent_shown[1]           = m_settings->accent.g;
	m_accent_shown[2]           = m_settings->accent.b;

	for (const SliderKind slider : each<SliderKind>()) {
		m_slider_shown[slider]  = slider_value(slider);
		m_slider_reveal[slider] = slider_offered(slider) ? 1.0f : 0.0f;
	}

	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		m_toggles_shown[i] = m_settings->*K_TOGGLES[i].value ? 1.0f : 0.0f;
	}

	for (const BackgroundStyle style : each<BackgroundStyle>()) {
		m_pattern_ring[style] = style == m_settings->background_style ? 1.0f : 0.0f;
	}
}

auto SettingsPanel::restore_committed_previews(Settings* t_settings) const -> void
{
	if (m_theme_before_preview) {
		t_settings->theme  = m_theme_before_preview->theme;
		t_settings->accent = m_theme_before_preview->accent;
	}
}

auto SettingsPanel::open() -> void
{
	m_open = true;
	settle_resets();
	m_search.set_focused(false);
	clear_search();

	start_font_scan();
	refresh_font_label();
}

auto SettingsPanel::close() -> void
{
	m_open = false;
	m_search.set_focused(false);
	for (Draggable& drag : m_slider_drags) {
		drag.end();
	}
	m_font_list.close();
	m_theme_list.close();
	m_choice_list.close();
	m_color_picker.close();
	m_pattern_open = false;
	m_tooltip.reset();
}

auto SettingsPanel::layout() const -> SettingsPanel::Layout
{
	const Vec2  window     = m_window->size();
	const float size_scale = std::max({1.0f, m_fonts->body.pixel_height / K_REFERENCE_BODY_PIXEL_HEIGHT, m_fonts->secondary.pixel_height / K_REFERENCE_SECONDARY_PIXEL_HEIGHT});
	const Vec2  max_size{K_PANEL_MAX_SIZE.x * size_scale, K_PANEL_MAX_SIZE.y * size_scale};

	float width  = std::min(max_size.x, std::max(0.0f, window.x - K_PANEL_MARGIN * 2.0f));
	float height = std::min(max_size.y, std::max(0.0f, window.y - K_PANEL_MARGIN * 2.0f));

	const float aspect = max_size.x / max_size.y;
	if (width / height > aspect) {
		width = height * aspect;
	} else {
		height = width / aspect;
	}

	Layout result{};
	result.docked = width < K_PANEL_MIN_SIZE.x * size_scale || height < K_PANEL_MIN_SIZE.y * size_scale;
	result.panel  = result.docked ? content_rect(m_window->size()).inset(0.0f, 1.0f) : Rect{0.0f, 0.0f, window.x, window.y}.centered(width, height);
	result.inner  = result.panel.inset(K_PANEL_BORDER);

	const Rect  inner   = result.inner;
	const float content = std::min(inner.right(), inner.x + K_RAIL_WIDTH + 1.0f);

	result.rail        = Rect{inner.x, inner.y, content - 1.0f - inner.x, inner.h};
	result.header      = Rect{content, inner.y, inner.right() - content, header_height(m_fonts)};
	result.rows_region = Rect{content, result.header.bottom(), result.header.w, std::max(0.0f, inner.bottom() - result.header.bottom())};

	return result;
}

auto SettingsPanel::rows(const Layout& t_layout) const -> SettingsPanel::Rows
{
	const Rect hidden{0.0f, -1.0e6f, 0.0f, 0.0f};
	const Rect region = t_layout.rows_region;

	Rect        cursor{region.x + K_CARD_MARGIN_X, region.y + K_ROWS_TOP_PADDING - m_rows_scroll.offset(), region.w - K_CARD_MARGIN_X * 2.0f, 1.0e6f};
	const float top = cursor.y;

	Rows result{};
	for (const SettingsGroup group : each<SettingsGroup>()) {
		result.cards[group]        = hidden;
		result.group_titles[group] = hidden;
	}

	std::optional<SettingsGroup> open_group;
	float                        card_top = 0.0f;

	const auto close_card = [&]() {
		if (open_group) {
			result.cards[*open_group] = Rect{cursor.x, card_top, cursor.w, cursor.y - card_top};
		}
	};

	for (const RowSpec& spec : K_ROW_SPECS) {
		const float height = row_extent(spec);

		if (!is_listed(spec) || height <= 0.0f) {
			result.*spec.row = hidden;
			continue;
		}

		if (open_group != spec.group) {
			close_card();

			if (open_group) {
				cursor.split_top(K_GROUP_GAP);
			}

			result.group_titles[spec.group] = cursor.split_top(group_title_height(m_fonts));
			open_group                      = spec.group;
			card_top                        = cursor.y;
		}

		result.*spec.row = cursor.split_top(height);
		result.listed_count += 1;
	}

	close_card();
	result.content_height = cursor.y - top + K_ROWS_TOP_PADDING * 2.0f;
	result.row_width      = cursor.w;

	return result;
}

auto SettingsPanel::spec_of(Rect Rows::* t_row) -> const SettingsPanel::RowSpec&
{
	for (const RowSpec& spec : K_ROW_SPECS) {
		if (spec.row == t_row) return spec;
	}

	return K_ROW_SPECS[0];
}

auto SettingsPanel::is_searching() const -> bool
{
	return !m_search.value().empty();
}

auto SettingsPanel::matches_search(const RowSpec& t_spec) const -> bool
{
	const GroupSpec&       group = K_GROUPS[t_spec.group];
	const std::string_view fields[]{t_spec.title, t_spec.description, t_spec.keywords, K_TAB_NAMES[group.tab], group.title};

	return matches_every_word(m_search.value(), fields);
}

auto SettingsPanel::is_listed(const RowSpec& t_spec) const -> bool
{
	if (t_spec.row == &Rows::start_with_system && !os::installation::is_supported()) return false;

	return is_searching() ? matches_search(t_spec) : K_GROUPS[t_spec.group].tab == m_tab;
}

auto SettingsPanel::row_extent(const RowSpec& t_spec) const -> float
{
	if (t_spec.row == &Rows::banners) return banners_height();

	const float height = *t_spec.description == '\0' ? single_row_height(m_fonts) : row_height(m_fonts);

	const std::optional<SliderKind> slider = slider_on(t_spec.row);

	return is_option_row(t_spec.row) ? height * m_slider_reveal[*slider] : height;
}

auto SettingsPanel::slider_on(Rect Rows::* t_row) -> std::optional<SettingsPanel::SliderKind>
{
	for (const SliderKind slider : each<SliderKind>()) {
		if (K_SLIDERS[slider].row == t_row) return slider;
	}

	return std::nullopt;
}

auto SettingsPanel::is_option_row(Rect Rows::* t_row) -> bool
{
	const std::optional<SliderKind> slider = slider_on(t_row);

	return slider && K_SLIDERS[*slider].place == SliderPlace::OPTION_ROW;
}

auto SettingsPanel::slider_offered(SliderKind t_slider) const -> bool
{
	const SliderSpec& spec = K_SLIDERS[t_slider];

	return spec.shown == nullptr || spec.shown(m_settings);
}

auto SettingsPanel::inline_slider_left(Rect t_row) const -> float
{
	float widest = 0.0f;

	for (const SliderSpec& slider : K_SLIDERS) {
		if (slider.place != SliderPlace::OWN_ROW) {
			widest = std::max(widest, text_width(m_fonts->body, spec_of(slider.row).title));
		}
	}

	return snapped_to_pixel(t_row.x + K_ROW_INSET_X + widest + K_LABEL_CONTROL_GAP + K_RESET_COLUMN);
}

auto SettingsPanel::slider_rect(const Rows& t_rows, SliderKind t_slider) const -> Rect
{
	const SliderSpec& spec = K_SLIDERS[t_slider];
	const Rect        row  = t_rows.*spec.row;

	switch (spec.place) {
		using enum SliderPlace;

		case OWN_ROW: {
			return slider_control_rect(row, m_fonts);
		}

		case INLINE:
		case OPTION_ROW: {
			return inline_slider_rect(row, pattern_select_rect(row, m_fonts), inline_slider_left(row), m_fonts);
		}

		case BESIDE_TOGGLE: {
			return inline_slider_rect(row, toggle_rect(row), inline_slider_left(row), m_fonts);
		}
	}

	return Rect{};
}

auto SettingsPanel::slider_hit_rect(const Rows& t_rows, SliderKind t_slider) const -> Rect
{
	const Rect row    = t_rows.*K_SLIDERS[t_slider].row;
	const Rect slider = slider_rect(t_rows, t_slider);

	return Rect{slider.x, row.y, slider.w, row.h};
}

// Auto-lock's value is the stop it sits at.
auto SettingsPanel::slider_value(SliderKind t_slider) const -> float
{
	if (t_slider == SliderKind::AUTO_LOCK) return static_cast<float>(auto_lock_stop(m_settings->auto_lock_minutes));

	return m_settings->*K_SLIDERS[t_slider].value;
}

auto SettingsPanel::slider_fraction(SliderKind t_slider) const -> float
{
	const float shown = m_slider_shown[t_slider];
	if (t_slider == SliderKind::AUTO_LOCK) return shown / static_cast<float>(K_AUTO_LOCK_STOP_COUNT - 1);

	const SliderSpec& spec = K_SLIDERS[t_slider];
	return fraction_in(shown, spec.min, spec.max);
}

auto SettingsPanel::slider_readout(SliderKind t_slider, char (&t_buffer)[16]) const -> std::string_view
{
	if (t_slider == SliderKind::AUTO_LOCK) return auto_lock_label(m_settings->auto_lock_minutes, t_buffer);

	const float shown = m_slider_shown[t_slider];
	if (t_slider == SliderKind::ANIMATION_SPEED || t_slider == SliderKind::SNOW_SPEED || t_slider == SliderKind::RAIN_SPEED) return format_into(t_buffer, "{:.2f}x", shown);
	if (t_slider == SliderKind::SNOW_ANGLE || t_slider == SliderKind::RAIN_ANGLE) return format_into(t_buffer, "{}\u00B0", std::lround(shown));

	return format_into(t_buffer, "{:.0f}%", shown * 100.0f);
}

auto SettingsPanel::slider_at(const Layout& t_layout, const Rows& t_rows, Vec2 t_point) const -> std::optional<SettingsPanel::SliderKind>
{
	for (const SliderKind slider : each<SliderKind>()) {
		if (m_slider_reveal[slider] > 0.5f && hits(t_layout, t_rows.*K_SLIDERS[slider].row, slider_hit_rect(t_rows, slider), t_point)) {
			return slider;
		}
	}

	return std::nullopt;
}

auto SettingsPanel::apply_slider(SliderKind t_slider, float t_fraction) -> void
{
	if (t_slider == SliderKind::AUTO_LOCK) {
		const auto stop               = static_cast<u32>(std::lround(t_fraction * static_cast<float>(K_AUTO_LOCK_STOP_COUNT - 1)));
		m_settings->auto_lock_minutes = K_AUTO_LOCK_STOPS[std::min(stop, K_AUTO_LOCK_STOP_COUNT - 1)];
		return;
	}

	const SliderSpec& spec  = K_SLIDERS[t_slider];
	m_settings->*spec.value = value_at(t_fraction, spec.min, spec.max);

	if (t_slider == SliderKind::ANIMATION_SPEED) {
		animation::set_speed(m_settings->animation_speed);
	}
}

auto SettingsPanel::open_choice_list(ChoiceKind t_choice) -> void
{
	const ChoiceSpec& spec = K_CHOICES[t_choice];

	m_color_picker.close();
	m_open_choice = t_choice;
	m_choice_list.open(spec.labels, spec.chosen(m_settings));
}

auto SettingsPanel::choose_option(u32 t_option) -> void
{
	if (m_open_choice) {
		K_CHOICES[*m_open_choice].choose(m_settings, t_option);
	}
}

auto SettingsPanel::pattern_tile_size() const -> Vec2
{
	const Font& secondary = m_fonts->secondary;
	float       width     = K_TILE_MIN_WIDTH;

	for (const OptionLabel& label : K_BACKGROUND_LABELS) {
		width = std::max(width, std::ceil(text_width(secondary, label.name) + K_TILE_LABEL_MARGIN));
	}

	return Vec2{width, std::round(width * K_TILE_ASPECT) + K_TILE_LABEL_GAP + secondary.line_height()};
}

auto SettingsPanel::pattern_popup_rect(const Rows& t_rows) const -> Rect
{
	const Vec2  tile   = pattern_tile_size();
	const auto  count  = static_cast<u32>(K_ENUM_COUNT<BackgroundStyle>);
	const u32   lines  = (count + K_PATTERN_COLUMNS - 1) / K_PATTERN_COLUMNS;
	const float width  = K_PATTERN_POPUP_PADDING * 2.0f + static_cast<float>(K_PATTERN_COLUMNS) * tile.x + static_cast<float>(K_PATTERN_COLUMNS - 1) * K_TILE_GAP;
	const float height = K_PATTERN_POPUP_PADDING * 2.0f + static_cast<float>(lines) * tile.y + static_cast<float>(lines - 1) * K_TILE_ROW_GAP;
	const Rect  anchor = pattern_select_rect(t_rows.background, m_fonts);
	const Rect  bounds = content_rect(m_window->size()).inset(K_PATTERN_POPUP_MARGIN);

	float y = anchor.bottom() + K_PATTERN_POPUP_GAP;
	if (y + height > bounds.bottom()) {
		y = anchor.y - K_PATTERN_POPUP_GAP - height;
	}

	const float x = std::clamp(anchor.right() - width, bounds.x, std::max(bounds.x, bounds.right() - width));
	y             = std::clamp(y, bounds.y, std::max(bounds.y, bounds.bottom() - height));

	return Rect{snapped_to_pixel(x), snapped_to_pixel(y), width, height};
}

auto SettingsPanel::pattern_tile(Rect t_popup, BackgroundStyle t_style) const -> Rect
{
	const Vec2 tile   = pattern_tile_size();
	const u32  index  = enum_index(t_style);
	const auto column = static_cast<float>(index % K_PATTERN_COLUMNS);
	const auto line   = static_cast<float>(index / K_PATTERN_COLUMNS);

	return Rect{t_popup.x + K_PATTERN_POPUP_PADDING + column * (tile.x + K_TILE_GAP), t_popup.y + K_PATTERN_POPUP_PADDING + line * (tile.y + K_TILE_ROW_GAP), tile.x, tile.y};
}

auto SettingsPanel::pattern_at(Rect t_popup, Vec2 t_point) const -> std::optional<BackgroundStyle>
{
	for (const BackgroundStyle style : each<BackgroundStyle>()) {
		if (pattern_tile(t_popup, style).contains(t_point)) return style;
	}

	return std::nullopt;
}

auto SettingsPanel::search_rect(const Layout& t_layout) const -> Rect
{
	const Rect& rail   = t_layout.rail;
	const float height = std::max(26.0f, m_fonts->secondary.line_height() + 9.0f);

	return Rect{rail.x + K_RAIL_PADDING, t_layout.header.bottom(), std::max(0.0f, rail.w - K_RAIL_PADDING * 2.0f), height};
}

auto SettingsPanel::refresh_search() -> void
{
	const std::string_view query = m_search.value();
	if (query == std::string_view{m_applied_query}) return;

	copy_to(query, m_applied_query);
	m_rows_scroll = Scrollable{};
	m_color_picker.close();
	m_pattern_open = false;
	m_tooltip.reset();
}

auto SettingsPanel::clear_search() -> void
{
	m_search.set_value("");
	refresh_search();
}

auto SettingsPanel::focus_search() -> void
{
	m_search.set_focused(true);
	m_search.apply(TextEdit::SELECT_ALL);
}

auto SettingsPanel::tab_rect(const Layout& t_layout, SettingsTab t_tab) const -> Rect
{
	const float height = tab_height(m_fonts);
	const Rect& rail   = t_layout.rail;

	const float top = search_rect(t_layout).bottom() + K_RAIL_SEARCH_GAP;

	return Rect{rail.x + K_RAIL_PADDING, top + static_cast<float>(enum_index(t_tab)) * height, rail.w - K_RAIL_PADDING * 2.0f, height};
}

auto SettingsPanel::tab_at(const Layout& t_layout, Vec2 t_point) const -> std::optional<SettingsPanel::SettingsTab>
{
	for (const SettingsTab tab : each<SettingsTab>()) {
		if (tab_rect(t_layout, tab).contains(t_point)) return tab;
	}

	return std::nullopt;
}

auto SettingsPanel::select_tab(SettingsTab t_tab) -> void
{
	if (t_tab == m_tab) return;

	m_tab         = t_tab;
	m_rows_scroll = Scrollable{};
	m_color_picker.close();
	m_pattern_open = false;
	m_tooltip.reset();
}

auto SettingsPanel::rows_scroll(const Layout& t_layout, const Rows& t_rows) const -> ScrollGeometry
{
	const Rect  region        = t_layout.rows_region;
	const float bottom_margin = t_layout.docked ? K_SCROLLBAR_MARGIN : std::max(K_SCROLLBAR_MARGIN, K_PANEL_RADIUS * controls::K_POPUP_ROUNDNESS * 0.75f);
	const Rect  track{region.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN, region.y + K_SCROLLBAR_MARGIN, K_SCROLLBAR_WIDTH, std::max(0.0f, region.h - K_SCROLLBAR_MARGIN - bottom_margin)};

	return ScrollGeometry{track, t_rows.content_height, region.h};
}

auto SettingsPanel::is_on_screen(const Layout& t_layout, Rect t_row) const -> bool
{
	return t_row.overlaps_vertically(t_layout.rows_region);
}

auto SettingsPanel::hits(const Layout& t_layout, Rect t_row, Rect t_control, Vec2 t_point) const -> bool
{
	return is_on_screen(t_layout, t_row) && t_layout.rows_region.contains(t_point) && t_control.contains(t_point);
}

auto SettingsPanel::open_list() -> ListPopup*
{
	if (m_font_list.m_open) return &m_font_list;
	if (m_theme_list.m_open) return &m_theme_list;
	if (m_choice_list.m_open) return &m_choice_list;

	return nullptr;
}

auto SettingsPanel::open_list() const -> const ListPopup*
{
	if (m_font_list.m_open) return &m_font_list;
	if (m_theme_list.m_open) return &m_theme_list;
	if (m_choice_list.m_open) return &m_choice_list;

	return nullptr;
}

auto SettingsPanel::has_popup_open() const -> bool
{
	return m_color_picker.m_open || m_pattern_open || open_list() != nullptr;
}

auto SettingsPanel::is_row_hovered(const Layout& t_layout, Rect t_row) const -> bool
{
	return is_blocking() && !has_popup_open() && t_layout.rows_region.contains(m_mouse) && is_on_screen(t_layout, t_row) && t_row.inset(K_HIGHLIGHT_INSET_X, K_HIGHLIGHT_INSET_Y).contains(m_mouse);
}

auto SettingsPanel::banner_rows_width() const -> float
{
	return std::max(0.0f, layout().rows_region.w - K_CARD_MARGIN_X * 2.0f - K_ROW_INSET_X * 2.0f);
}

auto SettingsPanel::banner_tile(Rect t_row, u32 t_game) const -> Rect
{
	const float width   = banner_rows_width();
	const u32   fitting = static_cast<u32>((width + K_TILE_GAP) / (K_BANNER_TILE_MIN_WIDTH + K_TILE_GAP));
	const u32   columns = std::max(fitting, 1u);
	const float tile_w  = std::floor((width - K_TILE_GAP * static_cast<float>(columns - 1)) / static_cast<float>(columns));
	const float tile_h  = std::round(tile_w * K_BANNER_TILE_ASPECT) + K_TILE_LABEL_GAP + m_fonts->secondary.line_height();
	const float top     = t_row.y + K_BANNER_ROW_PADDING + label_block_height(m_fonts) + K_BANNER_LABEL_GAP;
	const auto  column  = static_cast<float>(t_game % columns);
	const auto  line    = static_cast<float>(t_game / columns);

	return Rect{t_row.x + K_ROW_INSET_X + column * (tile_w + K_TILE_GAP), top + line * (tile_h + K_TILE_ROW_GAP), tile_w, tile_h};
}

auto SettingsPanel::banners_height() const -> float
{
	if (m_library->game_count == 0) return 0.0f;

	const Rect last = banner_tile(Rect{}, m_library->game_count - 1);

	return last.bottom() + K_BANNER_ROW_PADDING;
}

auto SettingsPanel::banner_remove_rect(Rect t_tile) const -> Rect
{
	return Rect{t_tile.right() - K_BANNER_REMOVE_INSET - K_BANNER_REMOVE_SIZE, t_tile.y + K_BANNER_REMOVE_INSET, K_BANNER_REMOVE_SIZE, K_BANNER_REMOVE_SIZE};
}

auto SettingsPanel::banner_at(const Layout& t_layout, const Rows& t_rows, Vec2 t_point) const -> std::optional<SettingsPanel::BannerHit>
{
	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		const Rect tile = banner_tile(t_rows.banners, game);
		if (!hits(t_layout, t_rows.banners, tile, t_point)) continue;

		const bool remove = m_library->games[game].custom_banner && banner_remove_rect(tile).contains(t_point);
		return BannerHit{game, remove};
	}

	return std::nullopt;
}

auto SettingsPanel::reset_control(const Rows& t_rows, ResettableSetting t_setting) const -> Rect
{
	const ResetSpec& spec = K_RESETS[t_setting];
	const Rect       row  = t_rows.*spec.row;

	switch (spec.anchor) {
		using enum ResetAnchor;

		case DROPDOWN: {
			return dropdown_rect(row, m_fonts);
		}

		case PATTERN_SELECT: {
			return pattern_select_rect(row, m_fonts);
		}

		case STEPPER: {
			return stepper_rect(row, m_fonts);
		}

		case SWATCH: {
			return swatch_rect(row).inset(-(K_SWATCH_RING_GAP + K_SWATCH_RING));
		}

		case SLIDER: {
			const std::optional<SliderKind> slider = slider_on(spec.row);
			return slider ? slider_rect(t_rows, *slider) : Rect{};
		}

		case TOGGLE: {
			return toggle_rect(row);
		}

		case BROWSE_BUTTON: {
			return riot_client_button_rect(row, m_fonts);
		}
	}

	return Rect{};
}

auto SettingsPanel::reset_button(const Rows& t_rows, ResettableSetting t_setting) const -> Rect
{
	return reset_button_rect(reset_control(t_rows, t_setting), t_rows.*K_RESETS[t_setting].row);
}

auto SettingsPanel::reset_slider(ResettableSetting t_setting) const -> std::optional<SettingsPanel::SliderKind>
{
	const ResetSpec& spec = K_RESETS[t_setting];

	return spec.anchor == ResetAnchor::SLIDER ? slider_on(spec.row) : std::nullopt;
}

// Resets for sliders that share a row with another control only show while the pointer is on that row, so a row never shows two at rest.
auto SettingsPanel::shows_reset_on_hover(ResettableSetting t_setting) const -> bool
{
	const std::optional<SliderKind> slider = reset_slider(t_setting);

	return slider && (K_SLIDERS[*slider].place == SliderPlace::INLINE || K_SLIDERS[*slider].place == SliderPlace::BESIDE_TOGGLE);
}

auto SettingsPanel::settle_resets() -> void
{
	for (const ResettableSetting setting : each<ResettableSetting>()) {
		if (!shows_reset_on_hover(setting)) {
			m_reset_visible[setting] = can_reset(setting) ? 1.0f : 0.0f;
		}
	}
}

auto SettingsPanel::can_reset(ResettableSetting t_setting) const -> bool
{
	if (K_RESETS[t_setting].is_default(m_settings)) return false;

	const std::optional<SliderKind> slider = reset_slider(t_setting);

	return !slider || m_slider_reveal[*slider] > 0.5f;
}

auto SettingsPanel::reset_to_default(ResettableSetting t_setting) -> void
{
	m_reset_spin[t_setting] = 1.0f;
	K_RESETS[t_setting].restore(this);

	animation::set_enabled(m_settings->animations_enabled);
	animation::set_speed(m_settings->animation_speed);
}

auto SettingsPanel::load_fonts(std::string_view t_file) -> bool
{
	return m_fonts->load(m_renderer, t_file, m_settings->font_size, m_settings->secondary_font_size, m_window->m_dpi_scale);
}

auto SettingsPanel::open_font_list() -> void
{
	m_color_picker.close();
	m_font_samples.clear();
	take_font_scan(true);
	m_font_names.assign(m_installed_fonts.names.begin(), m_installed_fonts.names.end());
	m_font_list.open(m_font_names, m_installed_fonts.index_of_file(m_settings->font_name));
}

auto SettingsPanel::font_sample(u32 t_item) -> const Font*
{
	if (const auto found = m_font_samples.find(t_item); found != m_font_samples.end()) {
		found->second.used = true;
		return found->second.loaded ? &found->second.font : nullptr;
	}

	if (t_item >= m_installed_fonts.files.size()) return nullptr;

	if (m_font_sample_loads == K_FONT_SAMPLE_LOADS) {
		animation::request_frame();
		return nullptr;
	}

	m_font_sample_loads += 1;

	const Font&       body   = m_fonts->body;
	const std::string path   = os::system_font_path(m_installed_fonts.files[t_item]);
	FontSample&       sample = m_font_samples[t_item];

	sample.used   = true;
	sample.loaded = !path.empty() && sample.font.load(m_renderer, path.c_str(), body.pixel_height, body.bake_scale, K_FONT_SAMPLE_ATLAS);

	return sample.loaded ? &sample.font : nullptr;
}

auto SettingsPanel::trim_font_samples() -> void
{
	m_font_sample_loads = 0;

	if (!m_font_list.m_open || m_font_samples.size() > K_FONT_SAMPLE_CACHE) {
		std::erase_if(m_font_samples, [](const auto& t_entry) { return !t_entry.second.used; });
	}

	for (auto& [item, sample] : m_font_samples) {
		sample.used = false;
	}
}

auto SettingsPanel::open_theme_list() -> void
{
	m_color_picker.close();
	m_theme_before_preview = ThemeChoice{m_settings->theme, m_settings->accent};
	m_theme_list.open(K_THEME_NAMES.items, enum_index(m_settings->theme));
}

auto SettingsPanel::choose_font(u32 t_index) -> void
{
	const std::string& file = m_installed_fonts.files[t_index];
	if (!load_fonts(file)) return;

	copy_to(file, m_settings->font_name);
	refresh_font_label();
}

auto SettingsPanel::restore_font() -> void
{
	if (!load_fonts(K_DEFAULT_SETTINGS.font_name)) return;

	copy_to(K_DEFAULT_SETTINGS.font_name, m_settings->font_name);
	refresh_font_label();
}

auto SettingsPanel::restore_font_size(float Settings::* t_size) -> void
{
	m_settings->*t_size = K_DEFAULT_SETTINGS.*t_size;
	load_fonts(m_settings->font_name);
}

// Listing every installed font takes a moment on macOS, so it happens off the UI thread: once at startup and again whenever settings opens, which picks up fonts installed since.
auto SettingsPanel::start_font_scan() -> void
{
	if (m_font_scan.valid()) return;

	m_font_scan = std::async(std::launch::async, installed_fonts);
}

auto SettingsPanel::take_font_scan(bool t_wait) -> void
{
	if (!m_font_scan.valid()) return;
	if (!t_wait && m_font_scan.wait_for(std::chrono::seconds(0)) != std::future_status::ready) return;

	m_installed_fonts = m_font_scan.get();
	refresh_font_label();
}

auto SettingsPanel::refresh_font_label() -> void
{
	const std::string_view file = m_settings->font_name;

	if (const std::optional<u32> index = m_installed_fonts.index_of_file(file)) {
		m_font_label = m_installed_fonts.names[*index];
		return;
	}

	const usize name_start = file.find_last_of("\\/") + 1;
	m_font_label           = file.substr(name_start, file.rfind('.') - name_start);
}

auto SettingsPanel::show_theme(ThemeChoice t_choice) -> void
{
	m_settings->theme  = t_choice.theme;
	m_settings->accent = t_choice.accent;
	m_color_picker.close();
	fade_to_theme(t_choice.theme);
}

auto SettingsPanel::select_theme(ThemeKind t_theme) -> void
{
	m_theme_before_preview.reset();
	show_theme(ThemeChoice{t_theme, accent_for_theme(m_settings->theme, m_settings->accent, t_theme)});
}

auto SettingsPanel::choose_theme(ThemeKind t_theme) -> void
{
	const ThemeChoice original = m_theme_before_preview.value_or(ThemeChoice{m_settings->theme, m_settings->accent});
	const Color       accent   = accent_for_theme(original.theme, original.accent, t_theme);

	m_theme_before_preview.reset();
	show_theme(ThemeChoice{t_theme, accent});
}

auto SettingsPanel::update_theme_preview() -> void
{
	if (!m_theme_before_preview) return;

	const ThemeChoice original = *m_theme_before_preview;
	ThemeChoice       shown    = original;

	if (!m_theme_list.m_open) {
		m_theme_before_preview.reset();
	} else if (const std::optional<u32> previewed = m_theme_list.previewed_item()) {
		const auto kind = enum_at<ThemeKind>(*previewed);
		if (kind != original.theme) {
			shown = ThemeChoice{kind, accent_for_theme(original.theme, original.accent, kind)};
		}
	}

	if (shown != ThemeChoice{m_settings->theme, m_settings->accent}) {
		show_theme(shown);
	}
}

auto SettingsPanel::choose_background(BackgroundStyle t_style) -> void
{
	m_pattern_open               = false;
	m_settings->background_style = t_style;
}

auto SettingsPanel::pull_picked_color() -> void
{
	if (m_color_picker.take_changed()) {
		m_settings->accent = m_color_picker.m_color;
	}
}

auto SettingsPanel::step_font_size(Rect t_stepper, float* t_value, float t_min, float t_max, Vec2 t_point) -> void
{
	if (stepper_minus(t_stepper).contains(t_point)) {
		*t_value = std::max(t_min, *t_value - 1.0f);
		load_fonts(m_settings->font_name);
	} else if (stepper_plus(t_stepper).contains(t_point)) {
		*t_value = std::min(t_max, *t_value + 1.0f);
		load_fonts(m_settings->font_name);
	}
}

auto SettingsPanel::update(float t_delta_seconds) -> void
{
	trim_font_samples();

	if (m_font_scan.valid()) {
		take_font_scan(false);
		animation::request_frame();
	}

	const float scale_travel = m_window->size().x * 0.5f * (1.0f - K_PANEL_CLOSED_SCALE);
	m_open_amount            = animation::ease_toward(m_open_amount, m_open ? 1.0f : 0.0f, K_OPEN_EASE_RATE, t_delta_seconds, animation::K_SETTLED_PIXELS / scale_travel);

	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		const float target = m_settings->*K_TOGGLES[i].value ? 1.0f : 0.0f;
		m_toggles_shown[i] = animation::ease_toward(m_toggles_shown[i], target, K_TOGGLE_EASE_RATE, t_delta_seconds);
	}

	const auto ease_value = [t_delta_seconds](float t_shown, float t_actual) { return animation::ease_toward(t_shown, t_actual, K_VALUE_EASE_RATE, t_delta_seconds); };

	m_font_size_shown           = ease_value(m_font_size_shown, m_settings->font_size);
	m_secondary_font_size_shown = ease_value(m_secondary_font_size_shown, m_settings->secondary_font_size);

	for (const SliderKind slider : each<SliderKind>()) {
		const float actual = slider_value(slider);

		m_slider_shown[slider]  = m_slider_drags[slider].m_pressed ? actual : ease_value(m_slider_shown[slider], actual);
		m_slider_reveal[slider] = animation::ease_toward(m_slider_reveal[slider], slider_offered(slider) ? 1.0f : 0.0f, K_REVEAL_EASE_RATE, t_delta_seconds);
	}

	for (const BackgroundStyle style : each<BackgroundStyle>()) {
		const float target    = style == m_settings->background_style ? 1.0f : 0.0f;
		m_pattern_ring[style] = animation::ease_toward(m_pattern_ring[style], target, K_TILE_RING_RATE, t_delta_seconds);
	}

	m_pattern_open_amount = animation::ease_toward(m_pattern_open_amount, m_pattern_open ? 1.0f : 0.0f, K_PATTERN_POPUP_RATE, t_delta_seconds);

	set_corner_roundness(m_slider_shown[SliderKind::CORNER_ROUNDNESS]);

	const u8 accent[3]{m_settings->accent.r, m_settings->accent.g, m_settings->accent.b};
	for (const u32 channel : std::views::iota(0u, 3u)) {
		m_accent_shown[channel] = ease_value(m_accent_shown[channel], accent[channel]);
	}

	m_tab_indicator = animation::ease_toward(m_tab_indicator, static_cast<float>(enum_index(m_tab)), K_TAB_SLIDE_RATE, t_delta_seconds, animation::K_SETTLED_PIXELS / tab_height(m_fonts));

	m_search.update(t_delta_seconds);
	refresh_search();

	m_color_picker.update(t_delta_seconds);
	pull_picked_color();

	update_hover_hints(t_delta_seconds);

	const Rows current_rows = rows(layout());
	const Rect popup_bounds = content_rect(m_window->size());

	const Rect choice_anchor = m_open_choice ? dropdown_rect(current_rows.*K_CHOICES[*m_open_choice].row, m_fonts) : Rect{};

	m_font_list.update(t_delta_seconds, dropdown_rect(current_rows.font, m_fonts), popup_bounds);
	m_theme_list.update(t_delta_seconds, dropdown_rect(current_rows.theme, m_fonts), popup_bounds);
	m_choice_list.update(t_delta_seconds, choice_anchor, popup_bounds);
	update_theme_preview();

	m_rows_scroll.update(t_delta_seconds);
	m_tooltip.update(t_delta_seconds);
}

auto SettingsPanel::update_hover_hints(float t_delta_seconds) -> void
{
	const Layout current      = layout();
	const Rows   current_rows = rows(current);
	const bool   pointer_live = is_blocking() && !has_popup_open() && current.rows_region.contains(m_mouse);

	const Rect close_button = close_button_rect(current.header);
	if (is_blocking() && !has_popup_open() && close_button.contains(m_mouse)) {
		m_tooltip.request("Close", close_button);
	}

	if (const std::optional<BannerHit> banner = pointer_live ? banner_at(current, current_rows, m_mouse) : std::nullopt; banner && banner->remove) {
		m_tooltip.request("Use default banner", banner_remove_rect(banner_tile(current_rows.banners, banner->game)));
	}

	if (const std::optional<ColorPickerHint> hint = m_color_picker.hint(m_mouse)) {
		m_tooltip.request(hint->text, hint->anchor);
	}

	for (const SliderKind slider : each<SliderKind>()) {
		const bool over    = pointer_live && m_slider_reveal[slider] > 0.5f && hits(current, current_rows.*K_SLIDERS[slider].row, slider_hit_rect(current_rows, slider), m_mouse);
		const bool engaged = m_slider_drags[slider].m_pressed || over;

		m_slider_hover[slider] = animation::ease_toward(m_slider_hover[slider], engaged ? 1.0f : 0.0f, K_SLIDER_HOVER_RATE, t_delta_seconds);
	}

	for (const ResettableSetting setting : each<ResettableSetting>()) {
		const bool resettable = can_reset(setting);
		const Rect row        = current_rows.*K_RESETS[setting].row;
		const bool shown      = shows_reset_on_hover(setting) ? pointer_live && resettable && is_row_hovered(current, Rect{row.x, row.y, current_rows.row_width, row.h}) : resettable;

		m_reset_visible[setting] = animation::ease_toward(m_reset_visible[setting], shown ? 1.0f : 0.0f, K_RESET_APPEAR_RATE, t_delta_seconds);
		m_reset_spin[setting]    = animation::ease_toward(m_reset_spin[setting], 0.0f, K_RESET_SPIN_RATE, t_delta_seconds);

		const Rect button = reset_button(current_rows, setting);
		if (pointer_live && resettable && is_on_screen(current, row) && button.contains(m_mouse)) {
			m_tooltip.request("Reset to default", button);
		}
	}
}

auto SettingsPanel::on_pointer_down(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	if (ListPopup* list = open_list()) {
		list->on_pointer_down(t_point);
		return true;
	}

	if (m_pattern_open) return true;

	const Layout current    = layout();
	const Rect   search     = search_rect(current);
	const bool   over_clear = is_searching() && controls::search_clear_rect(search).contains(t_point);

	if (search.contains(t_point) && !over_clear) {
		m_color_picker.close();
		m_search.set_focused(true);
		m_search.on_pointer_down(m_fonts->secondary, controls::search_text_rect(search, K_SEARCH_INSET), t_point.x);
		return true;
	}

	if (!over_clear) {
		m_search.set_focused(false);
	}

	const Rows current_rows = rows(current);

	if (m_rows_scroll.on_pointer_down(t_point, rows_scroll(current, current_rows))) return true;

	if (m_color_picker.on_pointer_down(t_point)) {
		pull_picked_color();
		return true;
	}

	if (const std::optional<SliderKind> slider = slider_at(current, current_rows, t_point)) {
		m_slider_drags[*slider].begin(t_point);
		apply_slider(*slider, slider_fraction_at(slider_rect(current_rows, *slider), t_point.x));
	}

	return true;
}

auto SettingsPanel::on_pointer_move(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	if (ListPopup* list = open_list()) {
		list->on_pointer_move(t_point);
		return true;
	}

	const Layout current      = layout();
	const Rows   current_rows = rows(current);

	m_rows_scroll.on_pointer_move(t_point.y, rows_scroll(current, current_rows));

	m_color_picker.on_pointer_move(t_point);
	pull_picked_color();

	for (const SliderKind slider : each<SliderKind>()) {
		if (!m_slider_drags[slider].m_pressed) continue;

		m_slider_drags[slider].update(t_point);
		apply_slider(slider, slider_fraction_at(slider_rect(current_rows, slider), t_point.x));
	}

	if (m_search.m_selecting) {
		m_search.on_pointer_move(m_fonts->secondary, controls::search_text_rect(search_rect(current), K_SEARCH_INSET), t_point.x);
	}

	return true;
}

auto SettingsPanel::on_pointer_up(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	if (m_font_list.m_open) {
		if (const std::optional<u32> chosen = m_font_list.on_pointer_up(t_point)) {
			choose_font(*chosen);
		}

		return true;
	}

	if (m_theme_list.m_open) {
		if (const std::optional<u32> chosen = m_theme_list.on_pointer_up(t_point)) {
			choose_theme(enum_at<ThemeKind>(*chosen));
		}

		return true;
	}

	if (m_choice_list.m_open) {
		if (const std::optional<u32> chosen = m_choice_list.on_pointer_up(t_point)) {
			choose_option(*chosen);
		}

		return true;
	}

	if (m_color_picker.on_pointer_up(t_point)) {
		pull_picked_color();
		return true;
	}

	const bool ended_drag = m_rows_scroll.m_dragging || std::ranges::any_of(m_slider_drags, &Draggable::m_pressed) || m_search.m_selecting;

	m_rows_scroll.on_pointer_up();
	for (Draggable& drag : m_slider_drags) {
		drag.end();
	}

	m_search.on_pointer_up();

	if (!ended_drag && !m_color_picker.contains(t_point)) {
		handle_click(t_point);
	}

	return true;
}

auto SettingsPanel::handle_click(Vec2 t_point) -> void
{
	const Layout current = layout();

	if (m_pattern_open) {
		const Rect popup = pattern_popup_rect(rows(current));

		if (const std::optional<BackgroundStyle> pattern = pattern_at(popup, t_point)) {
			choose_background(*pattern);
		} else if (!popup.contains(t_point)) {
			m_pattern_open = false;
		}

		return;
	}

	if (close_button_rect(current.header).contains(t_point) || !current.panel.contains(t_point)) {
		close();
		return;
	}

	const Rect search = search_rect(current);
	if (is_searching() && controls::search_clear_rect(search).contains(t_point)) {
		clear_search();
		m_search.set_focused(true);
		return;
	}

	if (search.contains(t_point)) return;

	if (const std::optional<SettingsTab> tab = tab_at(current, t_point)) {
		clear_search();
		select_tab(*tab);
		return;
	}

	if (!current.rows_region.contains(t_point)) return;

	const Rows current_rows = rows(current);

	for (const ResettableSetting setting : each<ResettableSetting>()) {
		if (!has_popup_open() && can_reset(setting) && hits(current, current_rows.*K_RESETS[setting].row, reset_button(current_rows, setting), t_point)) {
			reset_to_default(setting);
			return;
		}
	}

	if (hits(current, current_rows.theme, dropdown_rect(current_rows.theme, m_fonts), t_point)) {
		open_theme_list();
		return;
	}

	if (hits(current, current_rows.font, dropdown_rect(current_rows.font, m_fonts), t_point)) {
		open_font_list();
		return;
	}

	if (hits(current, current_rows.background, pattern_select_rect(current_rows.background, m_fonts), t_point)) {
		m_color_picker.close();
		m_pattern_open = true;
		return;
	}

	for (const ChoiceKind choice : each<ChoiceKind>()) {
		const Rect row = current_rows.*K_CHOICES[choice].row;

		if (hits(current, row, dropdown_rect(row, m_fonts), t_point)) {
			open_choice_list(choice);
			return;
		}
	}

	if (is_on_screen(current, current_rows.font_size)) {
		step_font_size(stepper_rect(current_rows.font_size, m_fonts), &m_settings->font_size, K_FONT_SIZE_MIN, K_FONT_SIZE_MAX, t_point);
	}

	if (is_on_screen(current, current_rows.secondary_font_size)) {
		step_font_size(stepper_rect(current_rows.secondary_font_size, m_fonts), &m_settings->secondary_font_size, K_SECONDARY_FONT_SIZE_MIN, K_SECONDARY_FONT_SIZE_MAX, t_point);
	}

	for (const Toggle& toggle : K_TOGGLES) {
		const Rect row = current_rows.*toggle.row;

		if (hits(current, row, toggle_rect(row), t_point)) {
			m_settings->*toggle.value = !(m_settings->*toggle.value);
			animation::set_enabled(m_settings->animations_enabled);
		}
	}

	const Rect swatch = swatch_rect(current_rows.accent);
	if (hits(current, current_rows.accent, swatch, t_point)) {
		if (m_color_picker.m_open) {
			m_color_picker.close();
		} else {
			m_color_picker.open(m_settings->accent, swatch, content_rect(m_window->size()));
		}

		return;
	}

	if (m_color_picker.m_open) {
		m_color_picker.close();
		return;
	}

	if (const std::optional<BannerHit> banner = banner_at(current, current_rows, t_point)) {
		const CommandType type = banner->remove ? CommandType::REMOVE_BANNER_IMAGE : CommandType::CHOOSE_BANNER_IMAGE;
		m_commands->push(Command{.type = type, .game = banner->game});
		return;
	}

	const Rect browse_client = riot_client_button_rect(current_rows.riot_client, m_fonts);
	if (hits(current, current_rows.riot_client, browse_client, t_point)) {
		m_commands->push(Command{.type = CommandType::LOCATE_RIOT_CLIENT});
		return;
	}

	const Rect reset_password = master_password_button_rect(current_rows.master_password, m_fonts);
	if (hits(current, current_rows.master_password, reset_password, t_point)) {
		m_commands->push(Command{.type = CommandType::REQUEST_NEW_MASTER_PASSWORD});
		close();
	}
}

auto SettingsPanel::on_right_click(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	ListPopup* list = open_list();

	if (list == nullptr && m_color_picker.contains(t_point)) {
		if (TextInput* field = m_color_picker.on_right_click(t_point)) {
			m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = field});
		}

		return true;
	}

	const Rect search = search_rect(layout());
	if (list == nullptr && search.contains(t_point)) {
		m_search.set_focused(true);
		m_search.on_right_click(m_fonts->secondary, controls::search_text_rect(search, K_SEARCH_INSET), t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_search});
		return true;
	}

	if (TextInput* list_search = list != nullptr ? list->on_right_click(t_point) : nullptr) {
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = list_search});
	}

	return true;
}

auto SettingsPanel::on_scroll(Vec2 t_point, float t_wheel_delta) -> bool
{
	if (!is_blocking()) return false;

	if (ListPopup* list = open_list()) {
		list->on_scroll(t_wheel_delta);
		return true;
	}

	if (m_pattern_open) return true;

	const Layout current      = layout();
	const Rows   current_rows = rows(current);

	if (os::modifiers().shortcut && hits(current, current_rows.theme, dropdown_rect(current_rows.theme, m_fonts), t_point)) {
		m_theme_wheel += t_wheel_delta;

		while (std::fabs(m_theme_wheel) >= 1.0f) {
			const float notch     = m_theme_wheel > 0.0f ? 1.0f : -1.0f;
			const i32   direction = notch > 0.0f ? -1 : 1;
			select_theme(stepped(m_settings->theme, direction));
			m_theme_wheel -= notch;
		}

		return true;
	}

	m_rows_scroll.on_scroll(t_wheel_delta, rows_scroll(current, current_rows));

	return true;
}

auto SettingsPanel::on_key_down(os::Key t_key) -> bool
{
	if (!is_blocking()) return false;

	if (m_font_list.m_open) {
		if (const std::optional<u32> chosen = m_font_list.on_key_down(t_key)) {
			choose_font(*chosen);
		}
	} else if (m_theme_list.m_open) {
		if (const std::optional<u32> chosen = m_theme_list.on_key_down(t_key)) {
			choose_theme(enum_at<ThemeKind>(*chosen));
		}
	} else if (m_choice_list.m_open) {
		if (const std::optional<u32> chosen = m_choice_list.on_key_down(t_key)) {
			choose_option(*chosen);
		}
	} else if (m_pattern_open) {
		m_pattern_open = t_key != os::Key::ESCAPE;
	} else if (m_color_picker.on_key_down(t_key)) {
		pull_picked_color();
	} else if (t_key == os::Key::ESCAPE && is_searching()) {
		clear_search();
	} else if (t_key == os::Key::ESCAPE && m_search.m_focused) {
		m_search.set_focused(false);
	} else if (t_key == os::Key::ESCAPE) {
		close();
	} else if (t_key == os::Key::TAB && os::modifiers().control) {
		const i32 direction = os::modifiers().shift ? -1 : 1;
		clear_search();
		select_tab(stepped(m_tab, direction));
	} else if (t_key == os::Key::F && os::modifiers().shortcut) {
		focus_search();
	} else if (m_search.m_focused) {
		m_search.on_key_down(t_key);
	}

	return true;
}

auto SettingsPanel::on_char(u32 t_character) -> bool
{
	if (!is_blocking()) return false;

	if (ListPopup* list = open_list()) {
		list->on_char(t_character);
		return true;
	}

	if (m_color_picker.on_char(t_character)) {
		pull_picked_color();
		return true;
	}

	const bool printable = t_character >= 32 && t_character != 127;
	if (printable && !m_search.m_focused && search_rect(layout()).w > 0.0f) {
		m_search.set_focused(true);
	}

	if (m_search.m_focused) {
		m_search.on_char(t_character);
	}

	return true;
}

auto SettingsPanel::cursor() const -> CursorKind
{
	if (!is_blocking()) return CursorKind::ARROW;
	if (const ListPopup* list = open_list()) return list->cursor(m_mouse);

	if (m_pattern_open) {
		return pattern_at(pattern_popup_rect(rows(layout())), m_mouse) ? CursorKind::HAND : CursorKind::ARROW;
	}

	const bool dragging = m_rows_scroll.m_dragging || m_color_picker.is_dragging() || std::ranges::any_of(m_slider_drags, &Draggable::m_pressed);
	if (dragging) return CursorKind::DRAG;
	if (m_search.m_selecting) return CursorKind::I_BEAM;

	if (m_color_picker.m_open) {
		const CursorKind picker = m_color_picker.cursor(m_mouse);
		if (picker != CursorKind::ARROW) return picker;
	}

	const Layout current = layout();
	if (close_button_rect(current.header).contains(m_mouse)) return CursorKind::HAND;

	const Rect search = search_rect(current);
	if (is_searching() && controls::search_clear_rect(search).contains(m_mouse)) return CursorKind::HAND;
	if (search.contains(m_mouse)) return CursorKind::I_BEAM;

	if (tab_at(current, m_mouse)) return CursorKind::HAND;
	if (!current.rows_region.contains(m_mouse)) return CursorKind::ARROW;

	const Rows current_rows = rows(current);

	for (const ResettableSetting setting : each<ResettableSetting>()) {
		if (can_reset(setting) && hits(current, current_rows.*K_RESETS[setting].row, reset_button(current_rows, setting), m_mouse)) {
			return CursorKind::HAND;
		}
	}

	if (slider_at(current, current_rows, m_mouse)) return CursorKind::HAND;
	if (banner_at(current, current_rows, m_mouse)) return CursorKind::HAND;

	for (const ChoiceKind choice : each<ChoiceKind>()) {
		const Rect row = current_rows.*K_CHOICES[choice].row;
		if (hits(current, row, dropdown_rect(row, m_fonts), m_mouse)) return CursorKind::HAND;
	}

	const Rect font_size      = stepper_rect(current_rows.font_size, m_fonts);
	const Rect secondary_size = stepper_rect(current_rows.secondary_font_size, m_fonts);

	const struct {
		Rect row;
		Rect control;
	} clickable[]{
		{current_rows.theme, dropdown_rect(current_rows.theme, m_fonts)},
		{current_rows.font, dropdown_rect(current_rows.font, m_fonts)},
		{current_rows.background, pattern_select_rect(current_rows.background, m_fonts)},
		{current_rows.font_size, stepper_minus(font_size)},
		{current_rows.font_size, stepper_plus(font_size)},
		{current_rows.secondary_font_size, stepper_minus(secondary_size)},
		{current_rows.secondary_font_size, stepper_plus(secondary_size)},
		{current_rows.accent, swatch_rect(current_rows.accent)},
		{current_rows.riot_client, riot_client_button_rect(current_rows.riot_client, m_fonts)},
		{current_rows.master_password, master_password_button_rect(current_rows.master_password, m_fonts)},
	};

	for (const auto& target : clickable) {
		if (hits(current, target.row, target.control, m_mouse)) return CursorKind::HAND;
	}

	for (const Toggle& toggle : K_TOGGLES) {
		const Rect row = current_rows.*toggle.row;
		if (hits(current, row, toggle_rect(row), m_mouse)) return CursorKind::HAND;
	}

	return m_rows_scroll.is_over_track(m_mouse, rows_scroll(current, current_rows)) ? CursorKind::HAND : CursorKind::ARROW;
}

auto SettingsPanel::draw_chrome(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	{
		const RoundnessScope corners{controls::K_POPUP_ROUNDNESS};
		const float          radius = t_layout.docked ? 0.0f : K_PANEL_RADIUS;
		const float          inner  = std::max(0.0f, radius - K_PANEL_BORDER);

		controls::draw_glass(t_draw_list, t_layout.panel, rounded(radius), controls::GlassSurface::SHEET, t_alpha, false);
		t_draw_list->add_rounded_rect(t_layout.panel, rounded(radius), faded(with_alpha(g_theme.window, to_alpha(K_PANEL_DIM)), t_alpha));
		t_draw_list->add_rounded_rect(t_layout.rail, rounded(inner, 0.0f, 0.0f, inner), faded(with_alpha(g_theme.text, to_alpha(K_RAIL_FILL)), t_alpha));

		if (!t_layout.docked) {
			t_draw_list->add_rounded_outline(t_layout.panel, rounded(radius), K_PANEL_BORDER, faded(g_theme.border, t_alpha));
		}
	}

	const Font&            title         = m_fonts->title_strong;
	const Rect             header        = t_layout.header;
	const Rect             close_button  = close_button_rect(header);
	const bool             close_hovered = close_button.contains(m_mouse);
	const float            heading_x     = header.x + K_CARD_MARGIN_X;
	const std::string_view heading       = is_searching() ? K_SEARCH_HEADING : K_TAB_NAMES[m_tab];

	if (close_hovered) {
		t_draw_list->add_rounded_rect(close_button, rounded(K_CONTROL_RADIUS), faded(g_theme.control_hover, t_alpha));
	}

	controls::draw_x(t_draw_list, close_button.centered(K_CLOSE_ICON_SIZE, K_CLOSE_ICON_SIZE), faded(close_hovered ? g_theme.text : g_theme.text_faint, t_alpha));
	draw_text(t_draw_list, title, Vec2{t_layout.rail.x + K_RAIL_PADDING, title.centered_baseline(header)}, K_PANEL_TITLE, faded(g_theme.text, t_alpha));
	draw_text_truncated(t_draw_list, title, Vec2{heading_x, title.centered_baseline(header)}, heading, std::max(0.0f, close_button.x - K_CLOSE_BUTTON_MARGIN - heading_x), faded(g_theme.text, t_alpha));
}

auto SettingsPanel::draw_rail(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const Font& label_font   = m_fonts->body;
	const Color accent       = m_settings->accent;
	const bool  pointer_live = is_blocking() && !has_popup_open();
	const bool  searching    = is_searching();
	const float height       = tab_height(m_fonts);

	const Rect edge{t_layout.rail.right(), t_layout.rail.y, 1.0f, t_layout.rail.h};
	t_draw_list->add_rect(edge, faded(g_theme.separator, t_alpha));

	const Font& caption = m_fonts->caption;
	const Vec2  version_at{t_layout.rail.x + K_RAIL_PADDING, t_layout.rail.bottom() - K_RAIL_PADDING - caption.descent};
	draw_text(t_draw_list, caption, version_at, K_VERSION_LABEL, faded(g_theme.text_faint, t_alpha));

	for (const SettingsTab tab : each<SettingsTab>()) {
		const Rect item      = tab_rect(t_layout, tab);
		const bool is_active = tab == m_tab && !searching;

		if (!is_active && pointer_live && item.contains(m_mouse)) {
			const Color hover = faded(controls::glass_highlight(K_HOVERED_TAB_FILL), t_alpha);
			t_draw_list->add_rounded_rect(item.inset(0.0f, K_TAB_GAP * 0.5f), rounded(K_CONTROL_RADIUS), hover);
		}
	}

	if (!searching) {
		const Rect  first_tab = tab_rect(t_layout, SettingsTab::APPEARANCE);
		const Rect  active{first_tab.x, snapped_to_pixel(first_tab.y + m_tab_indicator * height), first_tab.w, height};
		const Color tint = with_alpha(g_theme.text, to_alpha(K_ACTIVE_TAB_FILL));
		t_draw_list->add_rounded_rect(active.inset(0.0f, K_TAB_GAP * 0.5f), rounded(K_CONTROL_RADIUS), faded(tint, t_alpha));
	}

	for (const SettingsTab tab : each<SettingsTab>()) {
		const Rect item    = tab_rect(t_layout, tab);
		const bool active  = tab == m_tab && !searching;
		const bool hovered = pointer_live && item.contains(m_mouse);

		Color label = g_theme.text_dim;
		Color icon  = g_theme.text_faint;
		if (active) {
			label = g_theme.text;
			icon  = accent;
		} else if (hovered) {
			label = mix(g_theme.text_dim, g_theme.text, K_HOVERED_TAB_BRIGHTENING);
			icon  = g_theme.text_dim;
		}

		const Rect  glyph{item.x + K_TAB_ICON_INSET, snapped_to_pixel(item.center().y - K_TAB_ICON_SIZE * 0.5f), K_TAB_ICON_SIZE, K_TAB_ICON_SIZE};
		const Vec2  label_baseline{glyph.right() + K_TAB_ICON_GAP, label_font.centered_baseline(item)};
		const float label_room = std::max(0.0f, item.right() - K_TAB_ICON_INSET - label_baseline.x);

		t_draw_list->add_image(glyph, m_assets->texture(K_TAB_ICONS[tab]), faded(icon, t_alpha));
		draw_text_truncated(t_draw_list, active ? m_fonts->body_strong : label_font, label_baseline, K_TAB_NAMES[tab], label_room, faded(label, t_alpha));
	}
}

auto SettingsPanel::renderer_note(char (&t_buffer)[96]) const -> const char*
{
	const GraphicsApi running   = m_renderer->m_api;
	const GraphicsApi requested = m_renderer->m_requested_api;
	const GraphicsApi chosen    = m_settings->renderer;

	if (running != requested && chosen == requested) {
		std::ignore = format_into(t_buffer, "{} isn't available, so Pulsar uses {}.", graphics_api_name(requested), graphics_api_name(running));
	} else if (chosen != running) {
		std::ignore = format_into(t_buffer, "Restart Pulsar to switch to {}.", graphics_api_name(chosen));
	} else {
		return spec_of(&Rows::renderer).description;
	}

	return t_buffer;
}

auto SettingsPanel::draw_label(DrawList* t_draw_list, const Rows& t_rows, Rect Rows::* t_row, Rect t_control, u8 t_alpha) const -> void
{
	const RowSpec& spec = spec_of(t_row);
	const Rect     row  = t_rows.*t_row;
	char           note[96];
	const char*    description = t_row == &Rows::renderer ? renderer_note(note) : spec.description;

	draw_row_label(t_draw_list, m_fonts, row, spec.title, description, label_right_edge(t_control), t_alpha);
}

auto SettingsPanel::draw_dropdown_row(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, Rect Rows::* t_row, std::string_view t_value, bool t_open, u8 t_alpha) const -> void
{
	const Rect row = t_rows.*t_row;
	if (!is_on_screen(t_layout, row)) return;

	const Rect button  = dropdown_rect(row, m_fonts);
	const bool hovered = !has_popup_open() && hits(t_layout, row, button, m_mouse);

	draw_label(t_draw_list, t_rows, t_row, button, t_alpha);
	draw_select(t_draw_list, m_fonts->body, button, t_value, t_open, hovered, m_settings->accent, t_alpha);
}

auto SettingsPanel::draw_appearance(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Color accent = m_settings->accent;

	draw_dropdown_row(t_draw_list, t_layout, t_rows, &Rows::theme, K_THEME_LABELS[m_settings->theme].name, m_theme_list.m_open, t_alpha);
	draw_dropdown_row(t_draw_list, t_layout, t_rows, &Rows::font, m_font_label, m_font_list.m_open, t_alpha);

	if (is_on_screen(t_layout, t_rows.font_size)) {
		const Rect stepper = stepper_rect(t_rows.font_size, m_fonts);
		draw_label(t_draw_list, t_rows, &Rows::font_size, stepper, t_alpha);
		draw_stepper(t_draw_list, m_fonts->body, stepper, m_font_size_shown, t_alpha);
	}

	if (is_on_screen(t_layout, t_rows.secondary_font_size)) {
		const Rect stepper = stepper_rect(t_rows.secondary_font_size, m_fonts);
		draw_label(t_draw_list, t_rows, &Rows::secondary_font_size, stepper, t_alpha);
		draw_stepper(t_draw_list, m_fonts->body, stepper, m_secondary_font_size_shown, t_alpha);
	}

	if (is_on_screen(t_layout, t_rows.accent)) {
		const Rect  swatch     = swatch_rect(t_rows.accent);
		const Rect  ring       = swatch.inset(-(K_SWATCH_RING_GAP + K_SWATCH_RING));
		const bool  hovered    = !has_popup_open() && hits(t_layout, t_rows.accent, ring, m_mouse);
		const Color ring_color = m_color_picker.m_open ? accent : (hovered ? g_theme.text_dim : g_theme.border);
		const Color shown{static_cast<u8>(std::lround(m_accent_shown[0])), static_cast<u8>(std::lround(m_accent_shown[1])), static_cast<u8>(std::lround(m_accent_shown[2])), accent.a};

		draw_label(t_draw_list, t_rows, &Rows::accent, ring, t_alpha);

		const RoundnessScope circles{K_CIRCLE_ROUNDNESS};
		t_draw_list->add_rounded_outline(ring, rounded(ring.w * 0.5f), K_SWATCH_RING, faded(ring_color, t_alpha));
		t_draw_list->add_rounded_rect(swatch, rounded(swatch.w * 0.5f), faded(shown, t_alpha));
	}
}

auto SettingsPanel::draw_pattern_row(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect row = t_rows.background;
	if (!is_on_screen(t_layout, row)) return;

	const Rect     button  = pattern_select_rect(row, m_fonts);
	const bool     hovered = !has_popup_open() && hits(t_layout, row, button, m_mouse);
	const RowSpec& spec    = spec_of(&Rows::background);

	const float label_right = inline_slider_left(row) - K_RESET_COLUMN - K_LABEL_CONTROL_GAP;

	draw_row_label(t_draw_list, m_fonts, row, spec.title, spec.description, label_right, t_alpha);
	draw_select(t_draw_list, m_fonts->body, button, K_BACKGROUND_LABELS[m_settings->background_style].name, m_pattern_open, hovered, m_settings->accent, t_alpha);
}

auto SettingsPanel::draw_pattern_popup(DrawList* t_draw_list, const Rows& t_rows, u8 t_alpha) const -> void
{
	if (m_pattern_open_amount <= 0.01f) return;

	const Font& secondary = m_fonts->secondary;
	const float amount    = m_pattern_open_amount;
	const auto  alpha     = static_cast<u8>(t_alpha * amount);
	const Rect  resting   = pattern_popup_rect(t_rows);
	const Rect  popup{resting.x, snapped_to_pixel(resting.y - K_PATTERN_POPUP_RISE * (1.0f - amount)), resting.w, resting.h};
	const float preview_height = std::round(pattern_tile_size().x * K_TILE_ASPECT);

	{
		const RoundnessScope corners{controls::K_POPUP_ROUNDNESS};

		controls::draw_popup_shadow(t_draw_list, popup, K_PATTERN_POPUP_RADIUS, amount);
		controls::draw_glass(t_draw_list, popup, rounded(K_PATTERN_POPUP_RADIUS), controls::GlassSurface::MENU, alpha);
	}

	for (const BackgroundStyle style : each<BackgroundStyle>()) {
		const Rect  cell = pattern_tile(popup, style);
		const Rect  preview{cell.x, cell.y, cell.w, preview_height};
		const float ring    = m_pattern_ring[style];
		const bool  hovered = m_pattern_open && pattern_tile(resting, style).contains(m_mouse);

		if (ring > 0.01f) {
			const float outer      = K_TILE_RING_GAP + K_TILE_RING;
			const Color ring_color = faded(m_settings->accent, static_cast<u8>(alpha * ring));

			t_draw_list->add_rounded_outline(preview.inset(-outer), rounded(K_TILE_RADIUS + outer), K_TILE_RING, ring_color);
		}

		const Color frame = hovered ? g_theme.border : g_theme.separator;

		t_draw_list->add_rounded_rect(preview, rounded(K_TILE_RADIUS), faded(frame, alpha));
		t_draw_list->add_pattern_swatch(preview.inset(1.0f), rounded(K_TILE_RADIUS - 1.0f), faded(g_theme.window, alpha), style);

		const std::string_view name   = K_BACKGROUND_LABELS[style].name;
		const Color            label  = hovered ? g_theme.text : mix(g_theme.text_dim, g_theme.text, ring);
		const float            name_x = snapped_to_pixel(preview.center().x - text_width(secondary, name) * 0.5f);
		const Vec2             name_baseline{name_x, preview.bottom() + K_TILE_LABEL_GAP + secondary.ascent};

		draw_text(t_draw_list, secondary, name_baseline, name, faded(label, alpha));
	}
}

auto SettingsPanel::draw_choice(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, ChoiceKind t_choice, u8 t_alpha) const -> void
{
	const ChoiceSpec&      spec   = K_CHOICES[t_choice];
	const std::string_view chosen = spec.labels[spec.chosen(m_settings)];
	const bool             open   = m_choice_list.m_open && m_open_choice == t_choice;

	draw_dropdown_row(t_draw_list, t_layout, t_rows, spec.row, chosen, open, t_alpha);
}

auto SettingsPanel::draw_sliders(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const auto  last_stop    = static_cast<float>(K_AUTO_LOCK_STOP_COUNT - 1);
	const float never_amount = std::clamp(m_slider_shown[SliderKind::AUTO_LOCK] - (last_stop - 1.0f), 0.0f, 1.0f);
	char        readout[16];

	for (const SliderKind slider : each<SliderKind>()) {
		const SliderSpec& spec       = K_SLIDERS[slider];
		const Rect        row        = t_rows.*spec.row;
		const float       visibility = m_slider_reveal[slider];
		const auto        alpha      = static_cast<u8>(t_alpha * visibility * visibility);
		if (!is_on_screen(t_layout, row) || alpha == 0) continue;

		const bool auto_lock = slider == SliderKind::AUTO_LOCK;
		const Rect bounds    = slider_rect(t_rows, slider);

		const bool has_no_other_label = spec.place == SliderPlace::OWN_ROW || spec.place == SliderPlace::OPTION_ROW;

		if (has_no_other_label) {
			draw_label(t_draw_list, t_rows, spec.row, bounds, alpha);
		}

		const SliderLook look{
			.readout  = slider_readout(slider, readout),
			.fraction = slider_fraction(slider),
			.hover    = m_slider_hover[slider],
			.accent   = auto_lock ? mix(m_settings->accent, g_theme.text_faint, never_amount) : m_settings->accent,
			.steps    = auto_lock ? K_AUTO_LOCK_STOP_COUNT - 1 : 0,
		};

		draw_slider(t_draw_list, m_fonts->secondary, bounds, look, alpha);
	}
}

auto SettingsPanel::draw_search(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const Rect search = search_rect(t_layout);
	if (search.w <= 0.0f) return;

	const Color accent  = m_settings->accent;
	const bool  focused = m_search.m_focused;
	const Color border  = focused ? accent : with_alpha(g_theme.text, to_alpha(K_CARD_BORDER));

	if (focused) {
		t_draw_list->add_shadow(search, K_CONTROL_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha));
	}

	t_draw_list->add_rounded_rect(search, rounded(K_CONTROL_RADIUS), faded(g_theme.field, t_alpha));
	t_draw_list->add_rounded_outline(search, rounded(K_CONTROL_RADIUS), focused ? K_FOCUS_BORDER : 1.0f, faded(border, t_alpha));
	controls::draw_search_contents(t_draw_list, m_fonts->secondary, search, K_SEARCH_INSET, &m_search, m_mouse, accent, t_alpha, controls::PlaceholderPlacement::LEADING);
}

auto SettingsPanel::draw_cards(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Color card_border = with_alpha(g_theme.text, to_alpha(K_CARD_BORDER));

	for (const Rect& card : t_rows.cards) {
		if (!is_on_screen(t_layout, card)) continue;

		t_draw_list->add_rounded_rect(card, rounded(K_CARD_RADIUS), faded(with_alpha(g_theme.text, to_alpha(K_CARD_FILL)), t_alpha));
		t_draw_list->add_rounded_outline(card, rounded(K_CARD_RADIUS), 1.0f, faded(card_border, t_alpha));
	}

	std::optional<SettingsGroup> group;

	for (const RowSpec& spec : K_ROW_SPECS) {
		const Rect row = t_rows.*spec.row;
		if (row.h <= 0.0f) continue;

		const bool first = group != spec.group;
		group            = spec.group;

		if (first || is_option_row(spec.row) || !is_on_screen(t_layout, row)) continue;

		t_draw_list->add_rect(Rect{row.x + 1.0f, row.y, t_rows.row_width - 2.0f, 1.0f}, faded(card_border, t_alpha));
	}
}

auto SettingsPanel::draw_captions(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Font& caption = m_fonts->caption_strong;

	for (const SettingsGroup group : each<SettingsGroup>()) {
		const Rect title = t_rows.group_titles[group];
		if (!is_on_screen(t_layout, title)) continue;

		char       caps[K_GROUP_TITLE_CAPACITY];
		const Vec2 title_baseline{title.x + K_ROW_INSET_X * 0.5f, title.bottom() - K_GROUP_TITLE_BOTTOM_GAP - caption.descent};
		draw_tracked_text(t_draw_list, caption, title_baseline, uppercase_into(K_GROUPS[group].title, caps), K_GROUP_TITLE_TRACKING, faded(g_theme.text_faint, t_alpha));
	}
}

auto SettingsPanel::draw_no_results(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	draw_text_centered(t_draw_list, m_fonts->secondary, t_layout.rows_region, "No settings match your search", faded(g_theme.text_dim, t_alpha));
}

auto SettingsPanel::draw_toggles(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		const Toggle& toggle = K_TOGGLES[i];
		const Rect    row    = t_rows.*toggle.row;
		if (!is_on_screen(t_layout, row)) continue;

		const Rect control = toggle_rect(row);
		draw_label(t_draw_list, t_rows, toggle.row, control, t_alpha);
		draw_toggle(t_draw_list, control, m_toggles_shown[i], m_settings->accent, t_alpha);
	}
}

auto SettingsPanel::draw_riot_client(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect row = t_rows.riot_client;
	if (!is_on_screen(t_layout, row)) return;

	const RowSpec& spec        = spec_of(&Rows::riot_client);
	const char*    description = m_settings->riot_client_path[0] != '\0' ? m_settings->riot_client_path : spec.description;
	const Rect     button      = riot_client_button_rect(row, m_fonts);

	draw_row_label(t_draw_list, m_fonts, row, spec.title, description, label_right_edge(button), t_alpha);
	controls::draw_button(t_draw_list, m_fonts->body, button, "Browse", controls::ButtonStyle::NEUTRAL, m_settings->accent, true, !has_popup_open() && hits(t_layout, row, button, m_mouse), t_alpha);
}

auto SettingsPanel::draw_master_password(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect row = t_rows.master_password;
	if (!is_on_screen(t_layout, row)) return;

	const Rect button = master_password_button_rect(row, m_fonts);
	draw_label(t_draw_list, t_rows, &Rows::master_password, button, t_alpha);

	controls::draw_button(t_draw_list, m_fonts->body, button, "Reset password", controls::ButtonStyle::NEUTRAL, m_settings->accent, true, !has_popup_open() && hits(t_layout, row, button, m_mouse), t_alpha);
}

auto SettingsPanel::draw_reset_buttons(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const bool pointer_live = !has_popup_open() && t_layout.rows_region.contains(m_mouse);

	for (const ResettableSetting setting : each<ResettableSetting>()) {
		if (!is_on_screen(t_layout, t_rows.*K_RESETS[setting].row)) continue;

		const Rect button = reset_button(t_rows, setting);
		draw_reset_button(t_draw_list, m_assets->texture(Asset::ICON_RESET), button, m_reset_visible[setting], m_reset_spin[setting], pointer_live && button.contains(m_mouse), t_alpha);
	}
}

auto SettingsPanel::draw_banners(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect row = t_rows.banners;
	if (!is_on_screen(t_layout, row)) return;

	const Font&                    secondary = m_fonts->secondary;
	const Font&                    caption   = m_fonts->caption;
	const RowSpec&                 spec      = spec_of(&Rows::banners);
	const Rect                     label{row.x, row.y + K_BANNER_ROW_PADDING, row.w, label_block_height(m_fonts)};
	const std::optional<BannerHit> hovered = has_popup_open() ? std::nullopt : banner_at(t_layout, t_rows, m_mouse);
	const float                    tag_w   = text_width(caption, K_CUSTOM_BANNER_TAG);

	draw_row_label(t_draw_list, m_fonts, label, spec.title, spec.description, row.right() - K_ROW_INSET_X, t_alpha);

	for (const u32 index : std::views::iota(0u, m_library->game_count)) {
		const Game& game = m_library->games[index];
		const Rect  tile = banner_tile(row, index);
		const Rect  preview{tile.x, tile.y, tile.w, std::round(tile.w * K_BANNER_TILE_ASPECT)};
		const Rect  image   = preview.inset(1.0f);
		const bool  lit     = hovered && hovered->game == index;
		const bool  removal = lit && hovered->remove;

		t_draw_list->add_rounded_rect(preview, rounded(K_TILE_RADIUS), faded(lit ? g_theme.border : g_theme.separator, t_alpha));

		if (game.banner != nullptr) {
			const UvRect crop = cover_uv_from(image.w / image.h, game.banner->aspect(), game.banner_focus_y);
			t_draw_list->add_image(image, game.banner, faded(K_IMAGE_TINT, t_alpha), rounded(K_TILE_RADIUS - 1.0f), crop);
		}

		if (lit && !removal) {
			t_draw_list->add_rounded_rect(image, rounded(K_TILE_RADIUS - 1.0f), faded(with_alpha(g_theme.window, K_BANNER_HOVER_VEIL), t_alpha));
			draw_text_centered(t_draw_list, secondary, preview, K_CHOOSE_BANNER_LABEL, faded(g_theme.text, t_alpha));
		}

		if (lit && game.custom_banner) {
			const Rect remove = banner_remove_rect(tile);

			controls::draw_glass_control(t_draw_list, remove, K_CONTROL_RADIUS, removal, t_alpha);
			t_draw_list->add_image(remove.centered(K_BANNER_REMOVE_ICON, K_BANNER_REMOVE_ICON), m_assets->texture(Asset::ICON_CLOSE), faded(removal ? g_theme.text : g_theme.text_dim, t_alpha));
		}

		const float title_y   = preview.bottom() + K_TILE_LABEL_GAP + secondary.ascent;
		const float tag_room  = game.custom_banner ? tag_w + K_TILE_LABEL_GAP : 0.0f;
		const Color title_ink = lit ? g_theme.text : g_theme.text_dim;

		draw_text_truncated(t_draw_list, secondary, Vec2{tile.x, title_y}, game.title, std::max(0.0f, tile.w - tag_room), faded(title_ink, t_alpha));

		if (game.custom_banner) {
			draw_text(t_draw_list, caption, Vec2{tile.right() - tag_w, title_y}, K_CUSTOM_BANNER_TAG, faded(m_settings->accent, t_alpha));
		}
	}
}

auto SettingsPanel::draw(DrawList* t_draw_list) -> void
{
	PULSAR_PROFILE_SCOPE("SettingsPanel.Draw");

	if (m_open_amount <= 0.001f) return;

	const auto           alpha        = to_alpha(m_open_amount);
	const Layout         current      = layout();
	const Rows           current_rows = rows(current);
	const ScrollGeometry scroll       = rows_scroll(current, current_rows);

	if (!current.docked) {
		const Vec2 window = m_window->size();
		controls::draw_popup_backdrop(t_draw_list, Rect{0.0f, 0.0f, window.x, window.y}, m_open_amount);
	}

	const float scale = current.docked ? 1.0f : K_PANEL_CLOSED_SCALE + (1.0f - K_PANEL_CLOSED_SCALE) * m_open_amount;
	t_draw_list->push_scale(current.panel.center(), scale);

	draw_chrome(t_draw_list, current, alpha);
	draw_search(t_draw_list, current, alpha);
	draw_rail(t_draw_list, current, alpha);

	const Rect region = current.rows_region;

	t_draw_list->push_clip(region);
	draw_cards(t_draw_list, current, current_rows, alpha);
	draw_captions(t_draw_list, current, current_rows, alpha);
	draw_appearance(t_draw_list, current, current_rows, alpha);
	draw_pattern_row(t_draw_list, current, current_rows, alpha);

	for (const ChoiceKind choice : each<ChoiceKind>()) {
		draw_choice(t_draw_list, current, current_rows, choice, alpha);
	}

	draw_toggles(t_draw_list, current, current_rows, alpha);
	draw_riot_client(t_draw_list, current, current_rows, alpha);
	draw_master_password(t_draw_list, current, current_rows, alpha);
	draw_banners(t_draw_list, current, current_rows, alpha);
	draw_sliders(t_draw_list, current, current_rows, alpha);
	draw_reset_buttons(t_draw_list, current, current_rows, alpha);

	if (is_searching() && current_rows.listed_count == 0) {
		draw_no_results(t_draw_list, current, alpha);
	}

	t_draw_list->pop_clip();

	const float header_shadow = std::clamp(m_rows_scroll.offset() / K_HEADER_SHADOW_TRAVEL, 0.0f, 1.0f);

	if (header_shadow > 0.0f) {
		const Color shadow = faded(g_theme.shadow, static_cast<u8>(alpha * K_HEADER_SHADOW_ALPHA * header_shadow));
		t_draw_list->add_gradient(Rect{region.x, region.y, region.w, K_HEADER_SHADOW_HEIGHT}, shadow, shadow, faded(shadow, 0), faded(shadow, 0));
	}

	m_rows_scroll.draw(t_draw_list, scroll, m_mouse, alpha);

	if (is_on_screen(current, current_rows.accent)) {
		m_color_picker.draw(t_draw_list, m_mouse);
	}

	draw_pattern_popup(t_draw_list, current_rows, alpha);

	m_font_list.draw(t_draw_list, m_mouse);
	m_theme_list.draw(t_draw_list, m_mouse);
	m_choice_list.draw(t_draw_list, m_mouse);

	m_tooltip.draw(t_draw_list, m_fonts, current.panel, alpha);

	t_draw_list->pop_scale();
}
