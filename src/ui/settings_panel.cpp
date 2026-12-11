#include "ui/settings_panel.h"

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cmath>
#include <numbers>
#include <ranges>
#include <tuple>
#include <type_traits>
#include <utility>

#include "core/animation.h"
#include "core/app_identity.h"
#include "core/profiler.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "os/fonts.h"
#include "os/installation.h"
#include "os/window.h"
#include "render/renderer.h"
#include "ui/account_badges.h"
#include "ui/controls.h"
#include "ui/library_view.h"
#include "ui/text.h"
#include "ui/theme.h"

namespace {
constexpr float K_OPEN_EASE_RATE      = 16.0f;
constexpr float K_TOGGLE_EASE_RATE    = 18.0f;
constexpr float K_VALUE_EASE_RATE     = 16.0f;
constexpr float K_REVEAL_EASE_RATE    = 16.0f;
constexpr float K_HOVER_EASE_RATE     = 14.0f;
constexpr float K_SELECTION_EASE_RATE = 14.0f;
constexpr float K_SLIDE_EASE_RATE     = 18.0f;
constexpr float K_RESET_APPEAR_RATE   = 20.0f;
constexpr float K_RESET_SPIN_RATE     = 6.0f;
constexpr float K_FLASH_SECONDS       = 1.8f;
constexpr float K_FLASH_HOLD          = 0.35f;
constexpr float K_MOTION_STEP_SECONDS = 1.1f;
constexpr float K_HIDDEN_AMOUNT       = 0.001f;
constexpr float K_HALF_SHOWN          = 0.5f;
constexpr u32   K_FIRST_PRINTABLE     = 32;
constexpr u32   K_DELETE_CHARACTER    = 127;

constexpr float K_RADIUS           = 4.0f;
constexpr float K_RADIUS_LARGE     = 6.0f;
constexpr float K_LIFT             = 0.04f;
constexpr float K_LIFT_STRONG      = 0.08f;
constexpr float K_HAIR             = 0.07f;
constexpr float K_HAIR_STRONG      = 0.12f;
constexpr float K_HAIR_HOVER       = 0.3f;
constexpr float K_CIRCLE_ROUNDNESS = 1.0f;

constexpr float K_NAV_WIDTH           = 236.0f;
constexpr float K_NAV_PADDING_TOP     = 18.0f;
constexpr float K_NAV_PADDING_RIGHT   = 12.0f;
constexpr float K_NAV_PADDING_BOTTOM  = 16.0f;
constexpr float K_NAV_PADDING_LEFT    = 16.0f;
constexpr float K_BACK_HEIGHT         = 28.0f;
constexpr float K_BACK_PADDING_X      = 8.0f;
constexpr float K_BACK_ICON_SIZE      = 14.0f;
constexpr float K_BACK_ICON_GAP       = 7.0f;
constexpr float K_NAV_TITLE_TOP       = 10.0f;
constexpr float K_NAV_TITLE_BOTTOM    = 14.0f;
constexpr float K_SEARCH_HEIGHT       = 34.0f;
constexpr float K_SEARCH_GAP          = 12.0f;
constexpr float K_SEARCH_INSET        = 11.0f;
constexpr u32   K_SEARCH_MAX_LENGTH   = 48;
constexpr float K_FOCUS_GLOW_BLUR     = 10.0f;
constexpr float K_FOCUS_RING_SHARE    = 0.6f;
constexpr float K_FOCUS_GLOW_SHARE    = 0.45f;
constexpr float K_NAV_ITEM_HEIGHT     = 34.0f;
constexpr float K_NAV_ITEM_MIN_HEIGHT = 26.0f;
constexpr float K_NAV_ITEM_GAP        = 2.0f;
constexpr float K_NAV_ITEM_PADDING    = 10.0f;
constexpr float K_NAV_ICON_SIZE       = 16.0f;
constexpr float K_NAV_ICON_GAP        = 11.0f;
constexpr float K_FOOTER_GAP          = 12.0f;
constexpr float K_FOOTER_INSET        = 10.0f;
constexpr float K_FOOTER_LINK_GAP     = 12.0f;

constexpr float K_COLUMN_MAX_WIDTH      = 612.0f;
constexpr float K_COLUMN_PADDING_X      = 44.0f;
constexpr float K_COLUMN_PADDING_SHARE  = 0.06f;
constexpr float K_COLUMN_PADDING_TOP    = 56.0f;
constexpr float K_COLUMN_PADDING_BOTTOM = 90.0f;
constexpr float K_SCROLLBAR_MARGIN      = 4.0f;
constexpr float K_BLURB_GAP             = 6.0f;
constexpr u32   K_MAX_BLURB_LINES       = 3;
constexpr float K_HERO_GAP              = 24.0f;
constexpr float K_HERO_CAPTION_GAP      = 10.0f;
constexpr float K_GROUP_TOP             = 34.0f;
constexpr float K_RESULT_TOP            = 30.0f;
constexpr float K_HEADING_BOTTOM        = 4.0f;
constexpr float K_HEADING_TRACKING      = 1.1f;
constexpr float K_JUMP_MARGIN           = 24.0f;
constexpr u32   K_MAX_QUERY_WORDS       = 8;

constexpr float K_ROW_MIN_HEIGHT     = 64.0f;
constexpr float K_SUB_ROW_MIN_HEIGHT = 50.0f;
constexpr float K_ROW_PADDING_Y      = 12.0f;
constexpr float K_ROW_GAP            = 18.0f;
constexpr float K_CLUSTER_GAP        = 8.0f;
constexpr float K_STACK_GAP          = 14.0f;
constexpr float K_SUB_INDENT         = 18.0f;
constexpr float K_SUB_LINE_X         = 4.0f;
constexpr float K_SUB_LINE_INSET     = 12.0f;
constexpr float K_DESCRIPTION_GAP    = 3.0f;
constexpr float K_FLASH_REACH        = 12.0f;
constexpr float K_FLASH_INSET        = 2.0f;
constexpr float K_FLASH_SHARE        = 0.12f;
constexpr float K_MARK_SHARE         = 0.25f;
constexpr float K_MARK_RADIUS        = 2.0f;
constexpr float K_MARK_PADDING       = 1.0f;
constexpr float K_ABOUT_LOGO_SIZE    = 34.0f;
constexpr float K_ABOUT_GAP          = 14.0f;

constexpr Vec2  K_SWITCH_SIZE{36.0f, 20.0f};
constexpr float K_SWITCH_INSET         = 3.0f;
constexpr float K_SEGMENT_HEIGHT       = 26.0f;
constexpr float K_SEGMENT_PADDING_X    = 12.0f;
constexpr float K_SEGMENT_SQUEEZED_PAD = 4.0f;
constexpr float K_SEGMENT_GAP          = 2.0f;
constexpr float K_SEGMENTED_INSET      = 3.0f;
constexpr float K_SEGMENTED_HEIGHT     = K_SEGMENT_HEIGHT + K_SEGMENTED_INSET * 2.0f;
constexpr float K_SEGMENT_SHADOW_BLUR  = 2.0f;
constexpr float K_SEGMENT_SHADOW_SHARE = 0.18f;
constexpr float K_CHOICE_SHARE         = 0.6f;
constexpr float K_SLIDER_WIDTH         = 180.0f;
constexpr float K_SLIDER_SHARE         = 0.45f;
constexpr float K_SLIDER_HEIGHT        = 18.0f;
constexpr float K_SLIDER_BAR_HEIGHT    = 4.0f;
constexpr float K_SLIDER_READOUT_GAP   = 12.0f;
constexpr float K_SLIDER_READOUT_MIN   = 52.0f;
constexpr float K_SLIDER_THUMB         = 14.0f;
constexpr float K_SLIDER_THUMB_HOVER   = 16.0f;
constexpr float K_SLIDER_THUMB_BLUR    = 4.0f;
constexpr float K_SLIDER_THUMB_SHADOW  = 0.35f;
constexpr Color K_SLIDER_THUMB_COLOR{244, 244, 247, 255};
constexpr float K_STEPPER_BUTTON      = 30.0f;
constexpr float K_STEPPER_VALUE_WIDTH = 44.0f;
constexpr float K_STEPPER_GLYPH_HALF  = 4.5f;
constexpr float K_STEPPER_GLYPH_WIDTH = 1.5f;
constexpr float K_BUTTON_HEIGHT       = 30.0f;
constexpr float K_RESET_SIZE          = 26.0f;
constexpr float K_RESET_ICON_SIZE     = 15.0f;

constexpr float K_TILE_NAME_GAP       = 7.0f;
constexpr float K_TILE_NOTE_GAP       = 2.0f;
constexpr float K_TILE_GAP            = 10.0f;
constexpr u32   K_THEME_COLUMNS       = 5;
constexpr float K_THEME_MIN_WIDTH     = 92.0f;
constexpr float K_THEME_GAP_X         = 12.0f;
constexpr float K_THEME_GAP_Y         = 14.0f;
constexpr float K_THEME_THUMB_HEIGHT  = 70.0f;
constexpr u32   K_PATTERN_COLUMNS     = 5;
constexpr float K_PATTERN_MIN_WIDTH   = 84.0f;
constexpr float K_PATTERN_FACE_HEIGHT = 64.0f;
constexpr u32   K_BANNER_COLUMNS      = 5;
constexpr float K_BANNER_MIN_WIDTH    = 110.0f;
constexpr float K_BANNER_FACE_HEIGHT  = 86.0f;
constexpr u32   K_RANK_COLUMNS        = 3;
constexpr float K_RANK_MIN_WIDTH      = 120.0f;
constexpr float K_RANK_FACE_HEIGHT    = 118.0f;
constexpr float K_RANK_EMBLEM_SIZE    = 70.0f;
constexpr float K_RANK_AVATAR_SIZE    = 56.0f;
constexpr float K_RING_WIDTH          = 1.5f;

constexpr float K_THUMB_RAIL_WIDTH = 13.0f;
constexpr float K_THUMB_RAIL_MIX   = 0.5f;
constexpr Vec2  K_THUMB_TITLE_AT{20.0f, 10.0f};
constexpr float K_THUMB_TITLE_HEIGHT = 5.0f;
constexpr float K_THUMB_TITLE_SHARE  = 0.38f;
constexpr float K_THUMB_TITLE_INK    = 0.8f;
constexpr Vec2  K_THUMB_ACCENT_SIZE{16.0f, 8.0f};
constexpr float K_THUMB_ACCENT_INSET = 8.0f;
constexpr float K_THUMB_CARD_LEFT    = 20.0f;
constexpr float K_THUMB_CARD_TOP     = 22.0f;
constexpr float K_THUMB_CARD_BOTTOM  = 9.0f;
constexpr float K_THUMB_CARD_GAP     = 6.0f;
constexpr float K_THUMB_CARD_ROOM    = 42.0f;
constexpr float K_THUMB_CARD_MIX     = 0.85f;
constexpr float K_THUMB_CARD_EDGE    = 0.08f;
constexpr float K_THUMB_DETAIL_ROUND = 1.0f;
constexpr float K_THUMB_CARD_ROUND   = 2.0f;

constexpr float K_SWATCH_SIZE      = 24.0f;
constexpr float K_SWATCH_GAP       = 9.0f;
constexpr float K_SWATCH_RING_GAP  = 2.0f;
constexpr float K_SWATCH_RING      = 1.5f;
constexpr float K_SWATCH_LABEL_GAP = 4.0f;
constexpr u32   K_RAINBOW_SEGMENTS = 36;
constexpr Color K_ACCENT_PRESETS[]{
	{176, 178, 248, 255},
	{110, 168, 255, 255},
	{72, 200, 190, 255},
	{92, 207, 134, 255},
	{240, 180, 90, 255},
	{239, 107, 107, 255},
	{230, 130, 200, 255},
	{214, 214, 222, 255},
};
constexpr Color K_RAINBOW[]{
	{248, 113, 113, 255},
	{251, 191, 36, 255},
	{74, 222, 128, 255},
	{34, 211, 238, 255},
	{129, 140, 248, 255},
	{232, 121, 249, 255},
};

constexpr float K_FONT_BOX_MAX_HEIGHT = 196.0f;
constexpr float K_FONT_BOX_PADDING    = 4.0f;
constexpr float K_FONT_SEARCH_HEIGHT  = 34.0f;
constexpr float K_FONT_ITEM_HEIGHT    = 38.0f;
constexpr float K_FONT_ITEM_PADDING   = 12.0f;
constexpr float K_FONT_CHECK_SIZE     = 14.0f;
constexpr u32   K_FONT_SAMPLE_ATLAS   = 256;
constexpr u32   K_FONT_SAMPLE_LOADS   = 3;
constexpr usize K_FONT_SAMPLE_CACHE   = 48;

constexpr Vec2  K_CARET_FIELD_SIZE{220.0f, 34.0f};
constexpr float K_CARET_FIELD_GAP        = 14.0f;
constexpr float K_CARET_TYPE_SECONDS     = 0.08f;
constexpr float K_CARET_REST_SECONDS     = 2.2f;
constexpr float K_CARET_SELECTED_SECONDS = 0.6f;
constexpr float K_CARET_CLEARED_SECONDS  = 0.4f;

constexpr float K_GLASS_DEMO_HEIGHT = 92.0f;
constexpr float K_GLASS_PANE_SHARE  = 0.62f;
constexpr float K_GLASS_PANE_HEIGHT = 52.0f;

constexpr float K_MOTION_DEMO_HEIGHT       = 92.0f;
constexpr float K_MOTION_DEMO_INSET        = 24.0f;
constexpr float K_MOTION_DEMO_GAP          = 28.0f;
constexpr float K_MOTION_DEMO_SLIDER_WIDTH = 150.0f;
constexpr u32   K_MOTION_STOP_COUNT        = 4;
constexpr u32   K_MOTION_SEGMENT_STOPS[K_MOTION_STOP_COUNT]{0, 1, 2, 1};
constexpr float K_MOTION_SLIDER_STOPS[K_MOTION_STOP_COUNT]{0.3f, 0.8f, 0.55f, 0.15f};

constexpr float K_BANNER_SHADE_START = 0.3f;
constexpr float K_BANNER_SHADE       = 0.72f;
constexpr float K_BANNER_VEIL        = 0.45f;
constexpr float K_BANNER_PILL_SHARE  = 0.14f;
constexpr Vec2  K_BANNER_PILL_PADDING{9.0f, 5.0f};
constexpr float K_BANNER_PILL_GAP = 6.0f;
constexpr Vec2  K_BANNER_LABEL_INSET{9.0f, 7.0f};
constexpr float K_BANNER_ICON_SIZE  = 14.0f;
constexpr float K_BANNER_ICON_GAP   = 6.0f;
constexpr float K_BANNER_ICON_ROUND = 2.0f;
constexpr float K_BADGE_INSET       = 7.0f;
constexpr Vec2  K_BADGE_PADDING{5.0f, 2.0f};
constexpr float K_BADGE_TRACKING = 0.95f;
constexpr float K_RIOT_PATH_GAP  = 10.0f;
constexpr Color K_WHITE{255, 255, 255, 255};
constexpr Color K_BLACK{0, 0, 0, 255};

constexpr std::string_view K_PAGE_TITLE       = "Settings";
constexpr std::string_view K_BACK_LABEL       = "Library";
constexpr std::string_view K_VERSION_LABEL    = PULSAR_APP_NAME " " PULSAR_VERSION_STRING;
constexpr std::string_view K_UPDATE_LINK      = "Check for updates";
constexpr std::string_view K_HERO_LEFT        = "Preview at real size";
constexpr std::string_view K_HERO_RIGHT       = "Follows every change on this page";
constexpr std::string_view K_THEME_DEFAULT    = "Theme default";
constexpr std::string_view K_FINDING_FONTS    = "Finding fonts\u2026";
constexpr std::string_view K_NO_FONTS         = "No fonts found";
constexpr std::string_view K_NO_FONT_MATCHES  = "No matching fonts";
constexpr std::string_view K_FONT_SEARCH_HINT = "Search fonts";
constexpr std::string_view K_CARET_SAMPLE     = "Hamsters Love Fika";
constexpr std::string_view K_GLASS_DEMO_TITLE = "Frosted glass";
constexpr std::string_view K_REPLACE_LABEL    = "Replace";
constexpr std::string_view K_RESTORE_LABEL    = "Reset";
constexpr std::string_view K_CUSTOM_BADGE     = "CUSTOM";
constexpr std::string_view K_NO_RIOT_CLIENT   = "Not found yet";
constexpr std::string_view K_RESET_TIP        = "Reset to default";
constexpr std::string_view K_ELLIPSIS         = "\u2026";
constexpr std::string_view K_SAMPLE_RIOT_ID   = "Pulsar#EUW";
constexpr std::string_view K_SAMPLE_REGION    = "EUW";
constexpr u32              K_SAMPLE_LEVEL     = 212;
constexpr QueueRank        K_SAMPLE_EMBLEM_RANK{.tier = RankTier::EMERALD, .division = 3};
constexpr QueueRank        K_SAMPLE_BORDER_RANK{.tier = RankTier::DIAMOND, .division = 2};

constexpr u32              K_AUTO_LOCK_STOPS[]{1, 2, 5, 10, 15, 30, 60, 0};
constexpr u32              K_AUTO_LOCK_STOP_COUNT = static_cast<u32>(std::size(K_AUTO_LOCK_STOPS));
constexpr std::string_view K_AUTO_LOCK_LABELS[]{"1m", "2m", "5m", "10m", "15m", "30m", "1h", "Never"};
constexpr std::string_view K_CARET_STYLE_LABELS[]{"Bar", "Block", "Underline"};
constexpr std::string_view K_STARTUP_LABELS[]{"Off", "Minimized", "Open"};
constexpr std::string_view K_CLOSE_LABELS[]{"Keep in tray", "Quit"};
constexpr std::string_view K_WEATHER_NAMES[]{K_WEATHER_LABELS[Weather::OFF].name, K_WEATHER_LABELS[Weather::SNOW].name, K_WEATHER_LABELS[Weather::RAIN].name};
constexpr std::string_view K_RANK_EMBLEM_NAMES[]{K_RANK_EMBLEM_LABELS[RankEmblem::CLASSIC].name, K_RANK_EMBLEM_LABELS[RankEmblem::HELMET].name};
constexpr std::string_view K_RANK_BORDER_NAMES[]{K_RANK_BORDER_LABELS[RankBorder::WINGS].name, K_RANK_BORDER_LABELS[RankBorder::HELMET].name, K_RANK_BORDER_LABELS[RankBorder::OFF].name};
constexpr std::string_view K_RANK_EMBLEM_NOTES[]{"Full emblems", "Helmet crests"};
constexpr std::string_view K_RANK_BORDER_NOTES[]{"Tier wings", "Bare tier ring", "Plain icon"};
constexpr std::string_view K_SLIDER_READOUT_SAMPLES[]{"100%", "150%", "Sharp", "2.00x", "-45\u00B0"};
const std::string_view     K_RENDERER_LABELS[]{graphics_api_name(GraphicsApi::NATIVE), graphics_api_name(GraphicsApi::OPENGL)};

constexpr float K_SAME_VALUE = 0.001f;

const Settings K_DEFAULT_SETTINGS{};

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

[[nodiscard]] auto shows_pattern(const Settings* t_settings) -> bool
{
	return t_settings->background_style != BackgroundStyle::NONE;
}

[[nodiscard]] auto shows_light(const Settings* t_settings) -> bool
{
	return t_settings->background_light;
}

[[nodiscard]] auto shows_grain(const Settings* t_settings) -> bool
{
	return t_settings->background_grain;
}

[[nodiscard]] auto shows_snow(const Settings* t_settings) -> bool
{
	return t_settings->weather == Weather::SNOW;
}

[[nodiscard]] auto shows_rain(const Settings* t_settings) -> bool
{
	return t_settings->weather == Weather::RAIN;
}

[[nodiscard]] auto shows_trail(const Settings* t_settings) -> bool
{
	return t_settings->caret_trail;
}

[[nodiscard]] auto shows_glass(const Settings* t_settings) -> bool
{
	return t_settings->glass;
}

[[nodiscard]] auto shows_animations(const Settings* t_settings) -> bool
{
	return t_settings->animations_enabled;
}

[[nodiscard]] auto shows_ranks(const Settings* t_settings) -> bool
{
	return t_settings->look_up_ranks;
}

[[nodiscard]] auto fraction_in(float t_value, float t_min, float t_max) -> float
{
	return std::clamp((t_value - t_min) / (t_max - t_min), 0.0f, 1.0f);
}

[[nodiscard]] auto value_at(float t_fraction, float t_min, float t_max) -> float
{
	return t_min + std::clamp(t_fraction, 0.0f, 1.0f) * (t_max - t_min);
}

[[nodiscard]] auto scaled_alpha(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * std::clamp(t_amount, 0.0f, 1.0f));
}

[[nodiscard]] auto lift(float t_share) -> Color
{
	return with_alpha(g_theme.text, to_alpha(t_share));
}

[[nodiscard]] auto on_pixels(Rect t_rect) -> Rect
{
	return Rect{snapped_to_pixel(t_rect.x), snapped_to_pixel(t_rect.y), t_rect.w, t_rect.h};
}

[[nodiscard]] auto input_frame_seconds(float t_delta_seconds) -> float
{
	return std::min(t_delta_seconds, animation::K_RESUME_FRAME_SECONDS);
}

[[nodiscard]] auto circle_at(Vec2 t_center, float t_radius) -> Rect
{
	return Rect{t_center.x - t_radius, t_center.y - t_radius, t_radius * 2.0f, t_radius * 2.0f};
}

[[nodiscard]] auto same_rgb(Color t_a, Color t_b) -> bool
{
	return t_a.r == t_b.r && t_a.g == t_b.g && t_a.b == t_b.b;
}

[[nodiscard]] auto accent_for_theme(ThemeKind t_from, Color t_accent, ThemeKind t_to) -> Color
{
	const bool follows_theme = same_rgb(t_accent, theme_preset(t_from).default_accent);
	return follows_theme ? theme_preset(t_to).default_accent : t_accent;
}

[[nodiscard]] auto fit_columns(u32 t_most, float t_min_width, float t_gap, float t_width) -> u32
{
	const auto fitting = static_cast<u32>(std::max(0.0f, (t_width + t_gap) / (t_min_width + t_gap)));
	return std::clamp(fitting, 1u, t_most);
}

[[nodiscard]] auto auto_lock_stop(u32 t_minutes) -> u32
{
	if (t_minutes == 0) return K_AUTO_LOCK_STOP_COUNT - 1;

	const auto distance = [t_minutes](u32 t_stop) {
		const u32 stop = K_AUTO_LOCK_STOPS[t_stop];
		return t_minutes > stop ? t_minutes - stop : stop - t_minutes;
	};

	return std::ranges::min(std::views::iota(0u, K_AUTO_LOCK_STOP_COUNT - 1), {}, distance);
}

[[nodiscard]] auto query_words(std::string_view t_query, std::span<std::string_view> t_words) -> u32
{
	u32   count = 0;
	usize start = 0;

	while (start < t_query.size() && count < t_words.size()) {
		const usize end = std::min(t_query.find(' ', start), t_query.size());

		if (end > start) {
			t_words[count] = t_query.substr(start, end - start);
			count += 1;
		}

		start = end + 1;
	}

	return count;
}

[[nodiscard]] auto is_word_character(char t_character) -> bool
{
	return std::isalnum(static_cast<unsigned char>(t_character)) != 0;
}

[[nodiscard]] auto word_start(std::string_view t_text, std::string_view t_word, usize t_from) -> usize
{
	usize from = t_from;

	while (from < t_text.size()) {
		const usize found = find_ignoring_case(t_text.substr(from), t_word);
		if (found == std::string_view::npos) return std::string_view::npos;

		const usize at = from + found;
		if (at == 0 || !is_word_character(t_text[at - 1])) return at;

		from = at + 1;
	}

	return std::string_view::npos;
}

[[nodiscard]] auto matches_every_word(std::span<const std::string_view> t_words, std::span<const std::string_view> t_fields) -> bool
{
	return std::ranges::all_of(t_words, [t_fields](std::string_view t_word) {
		return std::ranges::any_of(t_fields, [t_word](std::string_view t_field) { return word_start(t_field, t_word, 0) != std::string_view::npos; });
	});
}

[[nodiscard]] auto rainbow_at(float t_turn) -> Color
{
	const auto  count    = static_cast<float>(std::size(K_RAINBOW));
	const float position = std::fmod(t_turn, 1.0f) * count;
	const auto  from     = static_cast<usize>(position);

	return mix(K_RAINBOW[from % std::size(K_RAINBOW)], K_RAINBOW[(from + 1) % std::size(K_RAINBOW)], position - static_cast<float>(from));
}

[[nodiscard]] auto point_on_circle(Vec2 t_center, float t_radius, float t_turn) -> Vec2
{
	const float angle = t_turn * 2.0f * std::numbers::pi_v<float>;
	return Vec2{t_center.x + std::cos(angle) * t_radius, t_center.y + std::sin(angle) * t_radius};
}

auto draw_rainbow_swatch(DrawList* t_draw_list, Rect t_swatch, u8 t_alpha) -> void
{
	const Vec2  center = t_swatch.center();
	const float radius = t_swatch.w * 0.5f;
	const auto  count  = static_cast<float>(K_RAINBOW_SEGMENTS);

	for (const u32 segment : std::views::iota(0u, K_RAINBOW_SEGMENTS)) {
		const float from = static_cast<float>(segment) / count;
		const float to   = static_cast<float>(segment + 1) / count;
		const Vec2  points[]{center, point_on_circle(center, radius, from), point_on_circle(center, radius, to)};
		const Color colors[]{faded(rainbow_at((from + to) * 0.5f), t_alpha), faded(rainbow_at(from), t_alpha), faded(rainbow_at(to), t_alpha)};

		t_draw_list->add_convex_polygon(points, colors);
	}
}

auto draw_selection_ring(DrawList* t_draw_list, Rect t_face, Color t_accent, float t_lit, u8 t_alpha) -> void
{
	if (t_lit <= K_HIDDEN_AMOUNT) return;

	controls::draw_focus_glow(t_draw_list, t_face, K_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(t_accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha), t_lit);
	t_draw_list->add_rounded_outline(t_face, rounded(K_RADIUS), K_RING_WIDTH, faded(t_accent, scaled_alpha(t_alpha, t_lit)));
}

auto draw_field(DrawList* t_draw_list, Rect t_field, u8 t_alpha) -> void
{
	t_draw_list->add_rounded_rect(t_field, rounded(K_RADIUS), faded(g_theme.field, t_alpha));
	t_draw_list->add_rounded_outline(t_field, rounded(K_RADIUS), 1.0f, faded(lift(K_HAIR), t_alpha));
}

auto draw_switch(DrawList* t_draw_list, Rect t_switch, float t_on, Color t_accent, u8 t_alpha) -> void
{
	const Color track = mix(g_theme.control, t_accent, t_on);
	const float knob  = t_switch.h - K_SWITCH_INSET * 2.0f;
	const Rect  thumb{t_switch.x + K_SWITCH_INSET + (t_switch.w - t_switch.h) * t_on, t_switch.y + K_SWITCH_INSET, knob, knob};

	t_draw_list->add_rounded_rect(t_switch, rounded(t_switch.h * 0.5f), faded(track, t_alpha));

	if (t_on < 1.0f) {
		t_draw_list->add_rounded_outline(t_switch, rounded(t_switch.h * 0.5f), 1.0f, faded(lift(K_HAIR), scaled_alpha(t_alpha, 1.0f - t_on)));
	}

	t_draw_list->add_rounded_rect(thumb, rounded(knob * 0.5f), faded(mix(g_theme.text_dim, contrasting_text(t_accent), t_on), t_alpha));
}

auto draw_slider_track(DrawList* t_draw_list, Rect t_track, float t_fraction, float t_hover, Color t_accent, u8 t_alpha) -> void
{
	const Rect           bar{t_track.x, snapped_to_pixel(t_track.center().y - K_SLIDER_BAR_HEIGHT * 0.5f), t_track.w, K_SLIDER_BAR_HEIGHT};
	const Rect           filled{bar.x, bar.y, bar.w * std::clamp(t_fraction, 0.0f, 1.0f), bar.h};
	const float          radius = (K_SLIDER_THUMB + (K_SLIDER_THUMB_HOVER - K_SLIDER_THUMB) * t_hover) * 0.5f;
	const Rect           thumb  = circle_at(Vec2{filled.right(), bar.center().y}, radius);
	const RoundnessScope circles{K_CIRCLE_ROUNDNESS};

	t_draw_list->add_rounded_rect(bar, rounded(bar.h * 0.5f), faded(g_theme.control, t_alpha));

	if (filled.w > 0.0f) {
		t_draw_list->add_rounded_rect(filled, rounded(bar.h * 0.5f), faded(t_accent, t_alpha));
	}

	t_draw_list->add_shadow(thumb, radius, K_SLIDER_THUMB_BLUR, faded(with_alpha(g_theme.shadow, to_alpha(K_SLIDER_THUMB_SHADOW)), t_alpha));
	t_draw_list->add_rounded_rect(thumb, rounded(radius), faded(K_SLIDER_THUMB_COLOR, t_alpha));
}

auto draw_reset_button(DrawList* t_draw_list, const Texture* t_icon, Rect t_button, float t_visible, float t_spin, bool t_hovered, u8 t_alpha) -> void
{
	if (t_visible <= K_HIDDEN_AMOUNT) return;

	const u8    alpha = scaled_alpha(t_alpha, t_visible);
	const Rect  icon  = t_button.centered(K_RESET_ICON_SIZE, K_RESET_ICON_SIZE);
	const float angle = -t_spin * 2.0f * std::numbers::pi_v<float>;

	if (t_hovered) {
		t_draw_list->add_rounded_rect(t_button, rounded(K_RADIUS), faded(lift(K_LIFT_STRONG), alpha));
	}

	t_draw_list->add_rotated_image(icon, angle, t_icon, faded(t_hovered ? g_theme.text : g_theme.text_faint, alpha));
}

auto draw_left_truncated(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, std::string_view t_text, float t_max_width, Color t_color) -> void
{
	if (text_width(t_font, t_text) <= t_max_width) {
		draw_text(t_draw_list, t_font, t_baseline, t_text, t_color);
		return;
	}

	const float ellipsis = text_width(t_font, K_ELLIPSIS);
	usize       start    = 0;

	while (start < t_text.size() && text_width(t_font, t_text.substr(start)) > t_max_width - ellipsis) {
		start = next_codepoint(t_text, start);
	}

	draw_text(t_draw_list, t_font, t_baseline, K_ELLIPSIS, t_color);
	draw_text(t_draw_list, t_font, Vec2{t_baseline.x + ellipsis, t_baseline.y}, t_text.substr(start), t_color);
}
}

const EnumArray<SettingsPanel::SettingsSection, SettingsPanel::SectionSpec> SettingsPanel::K_SECTIONS{{
	{"Appearance", "Theme, accent color and corners for all of Pulsar.", Asset::ICON_EYE_VISIBLE},
	{"Background", "What sits behind your games: pattern, light, grain, weather and banners.", Asset::ICON_IMAGE},
	{"Text and cursor", "The font, its sizes, and how the text cursor looks and moves.", Asset::ICON_EDIT},
	{"Glass and motion", "Frosted surfaces and how quickly things move.", Asset::ICON_SYNC},
	{"Accounts and ranks", "Ranks, icons and how new accounts start.", Asset::ICON_ACCOUNT},
	{"Riot Client", "How Pulsar finds the Riot Client and signs you in.", Asset::ICON_KEY},
	{"App", "Startup, closing, notifications and the renderer.", Asset::ICON_SETTINGS},
	{"Privacy and security", "The vault, auto-lock and what others can see.", Asset::ICON_LOCK},
	{"Diagnostics", "Tools for tracking down problems, and the version you run.", Asset::ICON_FILE},
}};

const SettingsPanel::RowSpec SettingsPanel::K_ROW_SPECS[]{
	{&Rows::theme, SettingsSection::APPEARANCE, "Theme", "Theme", "Sets every color in Pulsar.", "dark light mode palette colour colors interface look", RowControl::NONE, RowBlock::THEMES, false, nullptr},
	{&Rows::accent, SettingsSection::APPEARANCE, "Theme", "Accent color", "Buttons, focus rings, markers and progress.", "colour highlight buttons custom picker", RowControl::NONE, RowBlock::ACCENTS, false, nullptr},
	{&Rows::corner_roundness, SettingsSection::APPEARANCE, "Shape", "Corner roundness", "From sharp edges to soft ones.", "radius rounded corners sharp soft", RowControl::SLIDER, RowBlock::NONE, false, nullptr},
	{&Rows::background, SettingsSection::BACKGROUND, "Pattern", "Pattern", "A quiet texture across the whole window.", "background backdrop texture dots grid lines polka topography starfield stars scanlines crosshatch wallpaper", RowControl::NONE, RowBlock::PATTERNS, false, nullptr},
	{&Rows::background_strength, SettingsSection::BACKGROUND, "Pattern", "Strength", "", "pattern background intensity opacity subtle", RowControl::SLIDER, RowBlock::NONE, true, shows_pattern},
	{&Rows::background_light, SettingsSection::BACKGROUND, "Light and grain", "Soft light", "A gentle glow from the top of the window.", "background backdrop glow gradient top light depth", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::light_strength, SettingsSection::BACKGROUND, "Light and grain", "Strength", "", "soft light glow intensity", RowControl::SLIDER, RowBlock::NONE, true, shows_light},
	{&Rows::background_grain, SettingsSection::BACKGROUND, "Light and grain", "Grain", "Fine film noise that keeps dark gradients smooth.", "background backdrop noise film texture", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::grain_strength, SettingsSection::BACKGROUND, "Light and grain", "Strength", "", "grain noise intensity", RowControl::SLIDER, RowBlock::NONE, true, shows_grain},
	{&Rows::weather, SettingsSection::BACKGROUND, "Weather", "Weather", "Snow or rain falling behind your games. Uses a bit more power.", "snow rain winter snowfall rainfall storm seasonal christmas effect", RowControl::CHOICE, RowBlock::NONE, false, nullptr},
	{&Rows::snow_speed, SettingsSection::BACKGROUND, "Weather", "Speed", "", "snow weather fall falling fast slow", RowControl::SLIDER, RowBlock::NONE, true, shows_snow},
	{&Rows::snow_angle, SettingsSection::BACKGROUND, "Weather", "Direction", "", "snow weather wind angle lean slant drift", RowControl::SLIDER, RowBlock::NONE, true, shows_snow},
	{&Rows::rain_speed, SettingsSection::BACKGROUND, "Weather", "Speed", "", "rain weather fall falling fast slow", RowControl::SLIDER, RowBlock::NONE, true, shows_rain},
	{&Rows::rain_angle, SettingsSection::BACKGROUND, "Weather", "Direction", "", "rain weather wind angle lean slant", RowControl::SLIDER, RowBlock::NONE, true, shows_rain},
	{&Rows::banners, SettingsSection::BACKGROUND, "Banners", "Banners", "Use your own PNG, JPEG or looping GIF behind any game. Drag a banner in the library to reposition it.", "banner image picture wallpaper custom png jpeg jpg gif animated art background game", RowControl::NONE, RowBlock::BANNERS, false, nullptr},
	{&Rows::font, SettingsSection::TEXT, "Text", "Font", "Every font installed on this PC, each shown in its own face.", "typeface family text", RowControl::NONE, RowBlock::FONTS, false, nullptr},
	{&Rows::font_size, SettingsSection::TEXT, "Text", "Font size", "", "text scale zoom bigger interface", RowControl::STEPPER, RowBlock::NONE, false, nullptr},
	{&Rows::secondary_font_size, SettingsSection::TEXT, "Text", "Small text size", "Labels, hints and secondary lines.", "secondary font scale smaller", RowControl::STEPPER, RowBlock::NONE, false, nullptr},
	{&Rows::caret_style, SettingsSection::TEXT, "Cursor", "Cursor style", "", "caret text typing shape bar beam line block underline", RowControl::NONE, RowBlock::CARET, false, nullptr},
	{&Rows::caret_blink, SettingsSection::TEXT, "Cursor", "Blinking cursor", "Turn off to keep the cursor steady.", "caret blink flash flicker steady solid", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::caret_trail, SettingsSection::TEXT, "Cursor", "Cursor trail", "The cursor glides between letters as you type.", "caret typing smooth smear glide hop", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::trail_strength, SettingsSection::TEXT, "Cursor", "Length", "", "caret trail strength", RowControl::SLIDER, RowBlock::NONE, true, shows_trail},
	{&Rows::glass, SettingsSection::EFFECTS, "Glass", "Frosted glass", "Blurs what sits behind cards, menus and popups.", "blur popups menus translucent transparent acrylic vibrancy frost", RowControl::TOGGLE, RowBlock::GLASS_DEMO, false, nullptr},
	{&Rows::glass_blur, SettingsSection::EFFECTS, "Glass", "Blur", "", "glass frost strength", RowControl::SLIDER, RowBlock::NONE, true, shows_glass},
	{&Rows::glass_tint, SettingsSection::EFFECTS, "Glass", "Tint", "", "glass popups menus opacity darkness transparency see through", RowControl::SLIDER, RowBlock::NONE, true, shows_glass},
	{&Rows::animations, SettingsSection::EFFECTS, "Motion", "Animations", "Turn off to make every change instant.", "motion effects reduce animate popups", RowControl::TOGGLE, RowBlock::MOTION_DEMO, false, nullptr},
	{&Rows::animation_speed, SettingsSection::EFFECTS, "Motion", "Speed", "", "animation motion fast slow", RowControl::SLIDER, RowBlock::NONE, true, shows_animations},
	{&Rows::look_up_ranks, SettingsSection::ACCOUNTS, "Ranks", "Ranks and icons", "Looks up each Riot ID on OP.GG for its icon, level and rank.", "opgg op.gg profile icon level rank tier lp lookup online stats", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::rank_emblem, SettingsSection::ACCOUNTS, "Ranks", "Rank emblem", "The art beside each rank.", "emblem helmet classic crest icon tier badge art style", RowControl::NONE, RowBlock::RANK_EMBLEMS, false, shows_ranks},
	{&Rows::rank_border, SettingsSection::ACCOUNTS, "Ranks", "Rank border", "Frames each profile icon with its rank.", "wings frame border ring avatar profile icon tier decoration", RowControl::NONE, RowBlock::RANK_BORDERS, false, shows_ranks},
	{&Rows::ask_for_riot_id, SettingsSection::ACCOUNTS, "Adding accounts", "Ask for a Riot ID", "New accounts start with the Riot ID and region fields.", "riot id name tag region new add account form", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::riot_client, SettingsSection::RIOT_CLIENT, "Riot Client", "Location", "Found automatically when you log in.", "riot client path folder install exe riotclientservices browse locate find launcher", RowControl::NONE, RowBlock::RIOT_CLIENT, false, nullptr},
	{&Rows::launch_game, SettingsSection::RIOT_CLIENT, "Signing in", "Launch game after login", "Presses Play once you're signed in.", "auto play autoplay start game launch automatically play button", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::hide_riot_client, SettingsSection::RIOT_CLIENT, "Signing in", "Hide Riot Client during login", "Signs in out of sight. Shows the client if it needs you.", "invisible background stealth focus steal hidden window minimized quiet", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::start_with_system, SettingsSection::APP, "Startup and closing", "Start with Windows", "", "startup boot sign in login launch automatically autostart run minimized tray open hidden", RowControl::CHOICE, RowBlock::NONE, false, nullptr},
	{&Rows::close_to_tray, SettingsSection::APP, "Startup and closing", "When closing", "", "close tray minimize quit exit background system hide", RowControl::CHOICE, RowBlock::NONE, false, nullptr},
	{&Rows::notifications, SettingsSection::APP, "Startup and closing", "Notifications", "Small confirmations in the corner, like Copied.", "toast popup alert confirmation messages", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::renderer, SettingsSection::APP, "Graphics", "Renderer", "Restart Pulsar to switch.", "graphics gpu direct3d directx metal opengl driver", RowControl::CHOICE, RowBlock::NONE, false, nullptr},
	{&Rows::auto_lock, SettingsSection::SECURITY, "Vault", "Auto-lock", "Lock the vault after being idle.", "timeout idle inactive away minutes", RowControl::NONE, RowBlock::AUTO_LOCK, false, nullptr},
	{&Rows::master_password, SettingsSection::SECURITY, "Vault", "Master password", "Encrypts saved passwords.", "change reset vault encryption", RowControl::BUTTON, RowBlock::NONE, false, nullptr},
	{&Rows::hide_from_capture, SettingsSection::SECURITY, "Protection", "Hide from screen capture", "Hide Pulsar from screenshares, recordings and screenshots.", "stream record share obs discord privacy", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::block_overlay_injection, SettingsSection::SECURITY, "Protection", "Block overlay injection", "Block overlays and keyloggers. Restart to apply.", "inject dll keylogger", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::live_view, SettingsSection::DIAGNOSTICS, "Troubleshooting", "Live view of hidden client", "Mirrors the hidden Riot Client in a corner while logging in.", "debug preview mirror watch see hidden riot client login window", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::diagnostic_log, SettingsSection::DIAGNOSTICS, "Troubleshooting", "Diagnostic log", "Writes what Pulsar does to its logs folder, for bug reports.", "debug logging log file trace troubleshoot report bug folder", RowControl::TOGGLE, RowBlock::NONE, false, nullptr},
	{&Rows::about, SettingsSection::DIAGNOSTICS, "About", PULSAR_APP_NAME " " PULSAR_VERSION_STRING, "Check for updates to see if a newer version is out.", "about version update updates release", RowControl::BUTTON, RowBlock::NONE, false, nullptr},
};

const EnumArray<SettingsPanel::SliderKind, SettingsPanel::SliderSpec> SettingsPanel::K_SLIDERS{{
	{.row = &Rows::corner_roundness, .value = &Settings::corner_roundness, .min = K_CORNER_ROUNDNESS_MIN, .max = K_CORNER_ROUNDNESS_MAX},
	{.row = &Rows::background_strength, .value = &Settings::background_intensity, .min = 0.0f, .max = 1.0f},
	{.row = &Rows::light_strength, .value = &Settings::background_light_intensity, .min = 0.0f, .max = 1.0f},
	{.row = &Rows::grain_strength, .value = &Settings::background_grain_intensity, .min = 0.0f, .max = 1.0f},
	{.row = &Rows::snow_speed, .value = &Settings::snow_speed, .min = K_WEATHER_SPEED_MIN, .max = K_WEATHER_SPEED_MAX},
	{.row = &Rows::snow_angle, .value = &Settings::snow_angle, .min = K_WEATHER_ANGLE_MIN, .max = K_WEATHER_ANGLE_MAX},
	{.row = &Rows::rain_speed, .value = &Settings::rain_speed, .min = K_WEATHER_SPEED_MIN, .max = K_WEATHER_SPEED_MAX},
	{.row = &Rows::rain_angle, .value = &Settings::rain_angle, .min = K_WEATHER_ANGLE_MIN, .max = K_WEATHER_ANGLE_MAX},
	{.row = &Rows::trail_strength, .value = &Settings::caret_trail_strength, .min = 0.0f, .max = 1.0f},
	{.row = &Rows::glass_blur, .value = &Settings::glass_blur, .min = 0.0f, .max = 1.0f},
	{.row = &Rows::glass_tint, .value = &Settings::glass_tint, .min = K_GLASS_TINT_MIN, .max = K_GLASS_TINT_MAX},
	{.row = &Rows::animation_speed, .value = &Settings::animation_speed, .min = K_ANIMATION_SPEED_MIN, .max = K_ANIMATION_SPEED_MAX},
}};

const EnumArray<SettingsPanel::ChoiceKind, SettingsPanel::ChoiceSpec> SettingsPanel::K_CHOICES{{
	{
		.row    = &Rows::caret_style,
		.labels = K_CARET_STYLE_LABELS,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->caret_style); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->caret_style = enum_at<CaretStyle>(t_option); },
	},
	{
		.row    = &Rows::start_with_system,
		.labels = K_STARTUP_LABELS,
		.chosen = [](const Settings* t_settings) -> u32 {
			if (!t_settings->start_with_system) return 0;
			return t_settings->start_minimized ? 1 : 2;
		},
		.choose =
			[](Settings* t_settings, u32 t_option) {
				t_settings->start_with_system = t_option > 0;
				t_settings->start_minimized   = t_option > 0 ? t_option == 1 : t_settings->start_minimized;
			},
	},
	{
		.row    = &Rows::close_to_tray,
		.labels = K_CLOSE_LABELS,
		.chosen = [](const Settings* t_settings) -> u32 { return t_settings->close_to_tray ? 0 : 1; },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->close_to_tray = t_option == 0; },
	},
	{
		.row    = &Rows::renderer,
		.labels = K_RENDERER_LABELS,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->renderer); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->renderer = enum_at<GraphicsApi>(t_option); },
	},
	{
		.row    = &Rows::weather,
		.labels = K_WEATHER_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->weather); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->weather = enum_at<Weather>(t_option); },
	},
	{
		.row    = &Rows::auto_lock,
		.labels = K_AUTO_LOCK_LABELS,
		.chosen = [](const Settings* t_settings) { return auto_lock_stop(t_settings->auto_lock_minutes); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->auto_lock_minutes = K_AUTO_LOCK_STOPS[std::min(t_option, K_AUTO_LOCK_STOP_COUNT - 1)]; },
	},
	{
		.row    = &Rows::rank_emblem,
		.labels = K_RANK_EMBLEM_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->rank_emblem); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->rank_emblem = enum_at<RankEmblem>(t_option); },
	},
	{
		.row    = &Rows::rank_border,
		.labels = K_RANK_BORDER_NAMES,
		.chosen = [](const Settings* t_settings) { return enum_index(t_settings->rank_border); },
		.choose = [](Settings* t_settings, u32 t_option) { t_settings->rank_border = enum_at<RankBorder>(t_option); },
	},
}};

const EnumArray<SettingsPanel::PageButton, SettingsPanel::ButtonSpec> SettingsPanel::K_BUTTONS{{
	{&Rows::master_password, "Change password", Asset::ICON_KEY, CommandType::REQUEST_NEW_MASTER_PASSWORD},
	{&Rows::diagnostic_log, "Open folder", Asset::ICON_FOLDER_OPEN, CommandType::OPEN_DATA_FOLDER},
	{&Rows::riot_client, "Browse", Asset::ICON_FOLDER, CommandType::LOCATE_RIOT_CLIENT},
	{&Rows::about, "Check for updates", Asset::ICON_UPDATE, CommandType::CHECK_FOR_UPDATES},
}};

template <auto MEMBER>
auto SettingsPanel::restore_default(SettingsPanel* t_panel) -> void
{
	t_panel->m_settings->*MEMBER = K_DEFAULT_SETTINGS.*MEMBER;
}

const EnumArray<SettingsPanel::ResettableSetting, SettingsPanel::ResetSpec> SettingsPanel::K_RESETS{{
	{&Rows::theme, at_default<&Settings::theme>, [](SettingsPanel* t_panel) { t_panel->select_theme(K_DEFAULT_SETTINGS.theme); }},
	{&Rows::accent, [](const Settings* t_settings) { return same_rgb(t_settings->accent, theme_preset(t_settings->theme).default_accent); },
     [](SettingsPanel* t_panel) {
		 t_panel->m_settings->accent = theme_preset(t_panel->m_settings->theme).default_accent;
		 t_panel->m_color_picker.close();
	 }},
	{&Rows::corner_roundness, at_default<&Settings::corner_roundness>, restore_default<&Settings::corner_roundness>},
	{&Rows::background, at_default<&Settings::background_style>, restore_default<&Settings::background_style>},
	{&Rows::background_strength, at_default<&Settings::background_intensity>, restore_default<&Settings::background_intensity>},
	{&Rows::background_light, at_default<&Settings::background_light>, restore_default<&Settings::background_light>},
	{&Rows::light_strength, at_default<&Settings::background_light_intensity>, restore_default<&Settings::background_light_intensity>},
	{&Rows::background_grain, at_default<&Settings::background_grain>, restore_default<&Settings::background_grain>},
	{&Rows::grain_strength, at_default<&Settings::background_grain_intensity>, restore_default<&Settings::background_grain_intensity>},
	{&Rows::weather, at_default<&Settings::weather>, restore_default<&Settings::weather>},
	{&Rows::snow_speed, at_default<&Settings::snow_speed>, restore_default<&Settings::snow_speed>},
	{&Rows::snow_angle, at_default<&Settings::snow_angle>, restore_default<&Settings::snow_angle>},
	{&Rows::rain_speed, at_default<&Settings::rain_speed>, restore_default<&Settings::rain_speed>},
	{&Rows::rain_angle, at_default<&Settings::rain_angle>, restore_default<&Settings::rain_angle>},
	{&Rows::font, [](const Settings* t_settings) { return std::string_view{t_settings->font_name} == K_DEFAULT_SETTINGS.font_name; }, [](SettingsPanel* t_panel) { t_panel->restore_font(); }},
	{&Rows::font_size, at_default<&Settings::font_size>, [](SettingsPanel* t_panel) { t_panel->restore_font_size(&Settings::font_size); }},
	{&Rows::secondary_font_size, at_default<&Settings::secondary_font_size>, [](SettingsPanel* t_panel) { t_panel->restore_font_size(&Settings::secondary_font_size); }},
	{&Rows::caret_style, at_default<&Settings::caret_style>, restore_default<&Settings::caret_style>},
	{&Rows::caret_blink, at_default<&Settings::caret_blink>, restore_default<&Settings::caret_blink>},
	{&Rows::caret_trail, at_default<&Settings::caret_trail>, restore_default<&Settings::caret_trail>},
	{&Rows::trail_strength, at_default<&Settings::caret_trail_strength>, restore_default<&Settings::caret_trail_strength>},
	{&Rows::glass, at_default<&Settings::glass>, restore_default<&Settings::glass>},
	{&Rows::glass_blur, at_default<&Settings::glass_blur>, restore_default<&Settings::glass_blur>},
	{&Rows::glass_tint, at_default<&Settings::glass_tint>, restore_default<&Settings::glass_tint>},
	{&Rows::animations, at_default<&Settings::animations_enabled>, restore_default<&Settings::animations_enabled>},
	{&Rows::animation_speed, at_default<&Settings::animation_speed>, restore_default<&Settings::animation_speed>},
	{&Rows::look_up_ranks, at_default<&Settings::look_up_ranks>, restore_default<&Settings::look_up_ranks>},
	{&Rows::rank_emblem, at_default<&Settings::rank_emblem>, restore_default<&Settings::rank_emblem>},
	{&Rows::rank_border, at_default<&Settings::rank_border>, restore_default<&Settings::rank_border>},
	{&Rows::ask_for_riot_id, at_default<&Settings::ask_for_riot_id>, restore_default<&Settings::ask_for_riot_id>},
	{&Rows::riot_client, [](const Settings* t_settings) { return t_settings->riot_client_path[0] == '\0'; },
     [](SettingsPanel* t_panel) {
		 t_panel->m_settings->riot_client_path[0] = '\0';
		 t_panel->m_commands->push(Command{.type = CommandType::SAVE_CHANGES});
	 }},
	{&Rows::launch_game, at_default<&Settings::launch_game_after_login>, restore_default<&Settings::launch_game_after_login>},
	{&Rows::hide_riot_client, at_default<&Settings::hide_riot_client_during_login>, restore_default<&Settings::hide_riot_client_during_login>},
	{&Rows::start_with_system, [](const Settings* t_settings) { return at_default<&Settings::start_with_system>(t_settings) && at_default<&Settings::start_minimized>(t_settings); },
     [](SettingsPanel* t_panel) {
		 restore_default<&Settings::start_with_system>(t_panel);
		 restore_default<&Settings::start_minimized>(t_panel);
	 }},
	{&Rows::close_to_tray, at_default<&Settings::close_to_tray>, restore_default<&Settings::close_to_tray>},
	{&Rows::notifications, at_default<&Settings::show_notifications>, restore_default<&Settings::show_notifications>},
	{&Rows::renderer, at_default<&Settings::renderer>, restore_default<&Settings::renderer>},
	{&Rows::auto_lock, at_default<&Settings::auto_lock_minutes>, restore_default<&Settings::auto_lock_minutes>},
	{&Rows::hide_from_capture, at_default<&Settings::hide_from_capture>, restore_default<&Settings::hide_from_capture>},
	{&Rows::block_overlay_injection, at_default<&Settings::block_overlay_injection>, restore_default<&Settings::block_overlay_injection>},
	{&Rows::live_view, at_default<&Settings::show_live_view_of_hidden_client>, restore_default<&Settings::show_live_view_of_hidden_client>},
	{&Rows::diagnostic_log, at_default<&Settings::write_diagnostic_log>, restore_default<&Settings::write_diagnostic_log>},
}};

SettingsPanel::SettingsPanel(Settings* t_settings, const Library* t_library, const LibraryView* t_library_view, Fonts* t_fonts, Renderer* t_renderer, const os::Window* t_window, const Assets* t_assets, CommandQueue* t_commands)
	: m_settings(t_settings)
	, m_library(t_library)
	, m_library_view(t_library_view)
	, m_fonts(t_fonts)
	, m_renderer(t_renderer)
	, m_window(t_window)
	, m_assets(t_assets)
	, m_commands(t_commands)
	, m_color_picker(t_fonts, t_assets)
{
	static_assert(std::size(K_ROW_SPECS) <= K_MAX_ROWS);

	m_search.set_max_length(K_SEARCH_MAX_LENGTH);
	m_search.m_placeholder = "Search settings";
	m_font_query.set_max_length(K_SEARCH_MAX_LENGTH);
	m_font_query.m_placeholder = K_FONT_SEARCH_HINT;

	m_caret_sample.set_value(K_CARET_SAMPLE);
	m_caret_sample.set_focused(true);
	m_caret_sample_typed = static_cast<u32>(K_CARET_SAMPLE.size());

	copy_to(K_SAMPLE_RIOT_ID, m_border_sample.riot_id);
	copy_to(K_SAMPLE_REGION, m_border_sample.region);
	m_border_sample.stats.icon_id                  = K_DEFAULT_PROFILE_ICON;
	m_border_sample.stats.level                    = K_SAMPLE_LEVEL;
	m_border_sample.stats.fetched_at               = 1;
	m_border_sample.stats.ranks[RankedQueue::SOLO] = K_SAMPLE_BORDER_RANK;

	sync_with_settings();
	start_font_scan();
}

auto SettingsPanel::row_count() -> u32
{
	return static_cast<u32>(std::size(K_ROW_SPECS));
}

auto SettingsPanel::sync_with_settings() -> void
{
	m_font_size_shown           = m_settings->font_size;
	m_secondary_font_size_shown = m_settings->secondary_font_size;

	for (const SliderKind slider : each<SliderKind>()) {
		m_slider_shown[slider] = slider_value(slider);
	}

	for (const ChoiceKind choice : each<ChoiceKind>()) {
		m_choice_shown[choice] = static_cast<float>(K_CHOICES[choice].chosen(m_settings));
	}

	for (const TileGroup group : each<TileGroup>()) {
		for (const u32 tile : std::views::iota(0u, K_MAX_GROUP_TILES)) {
			m_tile_lit[group][tile] = is_tile_chosen(group, tile) ? 1.0f : 0.0f;
		}
	}

	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		m_toggles_shown[i] = m_settings->*K_TOGGLES[i].value ? 1.0f : 0.0f;
	}

	for (const u32 row : std::views::iota(0u, row_count())) {
		m_row_reveal[row] = is_shown(K_ROW_SPECS[row]) ? 1.0f : 0.0f;
	}
}

auto SettingsPanel::open() -> void
{
	m_open               = true;
	m_font_list_revealed = false;
	m_search.set_focused(false);
	clear_search();
	start_font_scan();
}

auto SettingsPanel::close() -> void
{
	m_open           = false;
	m_pressed_inside = false;
	m_search.set_focused(false);
	m_search.on_pointer_up();
	m_font_query.set_focused(false);
	m_font_query.on_pointer_up();
	m_rows_scroll.on_pointer_up();
	m_font_scroll.on_pointer_up();

	for (Draggable& drag : m_slider_drags) {
		drag.end();
	}

	m_color_picker.close();
	m_tooltip.reset();
}

auto SettingsPanel::row_index(Rect Rows::* t_row) -> u32
{
	for (const u32 row : std::views::iota(0u, row_count())) {
		if (K_ROW_SPECS[row].row == t_row) return row;
	}

	return 0;
}

auto SettingsPanel::spec_of(Rect Rows::* t_row) -> const SettingsPanel::RowSpec&
{
	return K_ROW_SPECS[row_index(t_row)];
}

auto SettingsPanel::slider_on(Rect Rows::* t_row) -> std::optional<SettingsPanel::SliderKind>
{
	for (const SliderKind slider : each<SliderKind>()) {
		if (K_SLIDERS[slider].row == t_row) return slider;
	}

	return std::nullopt;
}

auto SettingsPanel::choice_on(Rect Rows::* t_row) -> std::optional<SettingsPanel::ChoiceKind>
{
	for (const ChoiceKind choice : each<ChoiceKind>()) {
		if (K_CHOICES[choice].row == t_row) return choice;
	}

	return std::nullopt;
}

auto SettingsPanel::toggle_on(Rect Rows::* t_row) -> std::optional<u32>
{
	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		if (K_TOGGLES[i].row == t_row) return i;
	}

	return std::nullopt;
}

auto SettingsPanel::reset_on(Rect Rows::* t_row) -> std::optional<SettingsPanel::ResettableSetting>
{
	for (const ResettableSetting setting : each<ResettableSetting>()) {
		if (K_RESETS[setting].row == t_row) return setting;
	}

	return std::nullopt;
}

auto SettingsPanel::button_on(Rect Rows::* t_row) -> std::optional<SettingsPanel::PageButton>
{
	for (const PageButton button : each<PageButton>()) {
		if (K_BUTTONS[button].row == t_row) return button;
	}

	return std::nullopt;
}

auto SettingsPanel::is_shown(const RowSpec& t_spec) const -> bool
{
	return t_spec.shown == nullptr || t_spec.shown(m_settings);
}

auto SettingsPanel::is_searching() const -> bool
{
	return !m_search.value().empty();
}

auto SettingsPanel::shows_hero() const -> bool
{
	return !is_searching() && m_section == SettingsSection::APPEARANCE;
}

auto SettingsPanel::matches_search(const RowSpec& t_spec) const -> bool
{
	std::string_view       words[K_MAX_QUERY_WORDS];
	const u32              count = query_words(m_search.value(), words);
	const std::string_view fields[]{t_spec.title, t_spec.description, t_spec.keywords, K_SECTIONS[t_spec.section].name, t_spec.group};

	return matches_every_word(std::span{words, count}, fields);
}

auto SettingsPanel::is_listed(const RowSpec& t_spec) const -> bool
{
	if (t_spec.row == &Rows::start_with_system && !os::installation::is_supported()) return false;
	if (is_searching()) return is_shown(t_spec) && matches_search(t_spec);

	return t_spec.section == m_section;
}

auto SettingsPanel::result_count() const -> u32
{
	return static_cast<u32>(std::ranges::count_if(K_ROW_SPECS, [this](const RowSpec& t_spec) { return is_listed(t_spec); }));
}

auto SettingsPanel::header_title(char (&t_buffer)[32]) const -> std::string_view
{
	if (!is_searching()) return K_SECTIONS[m_section].name;

	const u32 count = result_count();
	if (count == 0) return "No results";
	if (count == 1) return "1 result";

	return format_into(t_buffer, "{} results", count);
}

auto SettingsPanel::header_blurb(char (&t_buffer)[160]) const -> std::string_view
{
	if (!is_searching()) return K_SECTIONS[m_section].blurb;

	const std::string_view query = m_search.value();
	if (result_count() == 0) return format_into(t_buffer, "Nothing matches \u201C{}\u201D. Try a word like glass, startup or rank.", query);

	return format_into(t_buffer, "For \u201C{}\u201D, across every section.", query);
}

auto SettingsPanel::header_height(float t_width) const -> float
{
	char             buffer[160];
	std::string_view lines[K_MAX_BLURB_LINES];
	const u32        count = wrap_text(m_fonts->body, header_blurb(buffer), t_width, lines);
	const float      title = m_fonts->display_strong.line_height();

	return title + K_BLURB_GAP + static_cast<float>(std::max(count, 1u)) * m_fonts->body.line_height();
}

auto SettingsPanel::description_of(const RowSpec& t_spec, char (&t_buffer)[96]) const -> std::string_view
{
	if (t_spec.row != &Rows::renderer) return t_spec.description;

	const GraphicsApi running   = m_renderer->m_api;
	const GraphicsApi requested = m_renderer->m_requested_api;
	const GraphicsApi chosen    = m_settings->renderer;

	if (running != requested && chosen == requested) return format_into(t_buffer, "{} isn't available, so Pulsar uses {}.", graphics_api_name(requested), graphics_api_name(running));
	if (chosen != running) return format_into(t_buffer, "Restart Pulsar to switch to {}.", graphics_api_name(chosen));

	return t_spec.description;
}

auto SettingsPanel::description_lines(const RowSpec& t_spec, float t_room, char (&t_buffer)[96], std::string_view (&t_lines)[K_MAX_DESCRIPTION_LINES]) const -> u32
{
	const std::string_view description = description_of(t_spec, t_buffer);
	if (description.empty()) return 0;

	return wrap_text(m_fonts->secondary, description, std::max(t_room, 1.0f), t_lines);
}

auto SettingsPanel::label_inset(const RowSpec& t_spec) const -> float
{
	if (t_spec.sub) return K_SUB_INDENT;
	if (t_spec.row == &Rows::about) return K_ABOUT_LOGO_SIZE + K_ABOUT_GAP;

	return 0.0f;
}

auto SettingsPanel::readout_width() const -> float
{
	float widest = K_SLIDER_READOUT_MIN;

	for (const std::string_view sample : K_SLIDER_READOUT_SAMPLES) {
		widest = std::max(widest, std::ceil(text_width(m_fonts->secondary, sample)));
	}

	return widest;
}

auto SettingsPanel::button_width(PageButton t_button) const -> float
{
	return controls::tool_button_width(m_fonts->secondary, K_BUTTONS[t_button].label);
}

auto SettingsPanel::control_size(const RowSpec& t_spec, float t_width) const -> Vec2
{
	switch (t_spec.control) {
		using enum RowControl;

		case TOGGLE: {
			return K_SWITCH_SIZE;
		}

		case SLIDER: {
			return Vec2{std::floor(std::min(K_SLIDER_WIDTH, t_width * K_SLIDER_SHARE)) + K_SLIDER_READOUT_GAP + readout_width(), K_SLIDER_HEIGHT};
		}

		case CHOICE: {
			return Vec2{std::min(segmented_width(*choice_on(t_spec.row)), std::floor(t_width * K_CHOICE_SHARE)), K_SEGMENTED_HEIGHT};
		}

		case STEPPER: {
			return Vec2{K_STEPPER_BUTTON * 2.0f + K_STEPPER_VALUE_WIDTH, K_STEPPER_BUTTON};
		}

		case BUTTON: {
			return Vec2{button_width(*button_on(t_spec.row)), K_BUTTON_HEIGHT};
		}

		case NONE: {
			break;
		}
	}

	return Vec2{};
}

auto SettingsPanel::beside_size(const RowSpec& t_spec) const -> Vec2
{
	if (t_spec.row == &Rows::diagnostic_log) return Vec2{button_width(PageButton::OPEN_LOGS), K_BUTTON_HEIGHT};

	return Vec2{};
}

auto SettingsPanel::label_room(const RowSpec& t_spec, float t_width) const -> float
{
	const float control = control_size(t_spec, t_width).x;
	const float beside  = beside_size(t_spec).x;
	const float cluster = control + (beside > 0.0f ? K_CLUSTER_GAP + beside : 0.0f);
	const float reset   = reset_on(t_spec.row) ? K_RESET_SIZE + K_ROW_GAP : 0.0f;
	const float taken   = (cluster > 0.0f ? cluster + K_ROW_GAP : 0.0f) + reset;

	return std::max(0.0f, t_width - label_inset(t_spec) - taken);
}

auto SettingsPanel::head_height(const RowSpec& t_spec, float t_width) const -> float
{
	char             buffer[96];
	std::string_view lines[K_MAX_DESCRIPTION_LINES];

	const u32   count       = description_lines(t_spec, label_room(t_spec, t_width), buffer, lines);
	const float description = count > 0 ? K_DESCRIPTION_GAP + static_cast<float>(count) * m_fonts->secondary.line_height() : 0.0f;
	const float label       = m_fonts->body.line_height() + description;
	const float logo        = t_spec.row == &Rows::about ? K_ABOUT_LOGO_SIZE : 0.0f;
	const float reset       = reset_on(t_spec.row) ? K_RESET_SIZE : 0.0f;

	return std::max({label, logo, reset, control_size(t_spec, t_width).y, beside_size(t_spec).y});
}

auto SettingsPanel::row_height(const RowSpec& t_spec, float t_width) const -> float
{
	const float least = t_spec.sub ? K_SUB_ROW_MIN_HEIGHT : K_ROW_MIN_HEIGHT;
	const float head  = head_height(t_spec, t_width);

	if (t_spec.block == RowBlock::NONE) return std::max(least, head + K_ROW_PADDING_Y * 2.0f);

	return std::max(least, K_ROW_PADDING_Y + head + K_STACK_GAP + block_height(t_spec.block, t_width) + K_ROW_PADDING_Y);
}

auto SettingsPanel::row_parts(const RowSpec& t_spec, Rect t_row) const -> RowParts
{
	const float width   = t_row.w;
	const bool  stacked = t_spec.block != RowBlock::NONE;
	const Vec2  control = control_size(t_spec, width);
	const Vec2  beside  = beside_size(t_spec);

	RowParts parts{};
	parts.head  = stacked ? Rect{t_row.x, t_row.y + K_ROW_PADDING_Y, width, head_height(t_spec, width)} : Rect{t_row.x, t_row.y, width, row_height(t_spec, width)};
	parts.block = stacked ? Rect{t_row.x, parts.head.bottom() + K_STACK_GAP, width, block_height(t_spec.block, width)} : Rect{};

	const float middle = parts.head.center().y;
	parts.control      = on_pixels(Rect{parts.head.right() - control.x, middle - control.y * 0.5f, control.x, control.y});
	parts.beside       = on_pixels(Rect{parts.control.x - K_CLUSTER_GAP - beside.x, middle - beside.y * 0.5f, beside.x, beside.y});

	const float cluster_left = beside.x > 0.0f ? parts.beside.x : parts.control.x;
	const float reset_right  = control.x > 0.0f ? cluster_left - K_ROW_GAP : parts.head.right();
	parts.reset              = on_pixels(Rect{reset_right - K_RESET_SIZE, middle - K_RESET_SIZE * 0.5f, K_RESET_SIZE, K_RESET_SIZE});
	parts.label_x            = t_row.x + label_inset(t_spec);
	parts.label_right        = parts.label_x + label_room(t_spec, width);

	return parts;
}

auto SettingsPanel::parts_of(const Rows& t_rows, Rect Rows::* t_row) const -> RowParts
{
	return row_parts(spec_of(t_row), t_rows.*t_row);
}

auto SettingsPanel::tile_grid(RowBlock t_kind, float t_width) const -> TileGrid
{
	const float name = K_TILE_NAME_GAP + m_fonts->secondary.line_height();
	const float note = name + K_TILE_NOTE_GAP + m_fonts->caption.line_height();

	switch (t_kind) {
		using enum RowBlock;

		case THEMES: {
			return TileGrid{static_cast<u32>(K_ENUM_COUNT<ThemeKind>), fit_columns(K_THEME_COLUMNS, K_THEME_MIN_WIDTH, K_THEME_GAP_X, t_width), K_THEME_GAP_X, K_THEME_GAP_Y, K_THEME_THUMB_HEIGHT, name};
		}

		case PATTERNS: {
			return TileGrid{static_cast<u32>(K_ENUM_COUNT<BackgroundStyle>), fit_columns(K_PATTERN_COLUMNS, K_PATTERN_MIN_WIDTH, K_TILE_GAP, t_width), K_TILE_GAP, K_TILE_GAP, K_PATTERN_FACE_HEIGHT, name};
		}

		case BANNERS: {
			return TileGrid{m_library->game_count, fit_columns(K_BANNER_COLUMNS, K_BANNER_MIN_WIDTH, K_TILE_GAP, t_width), K_TILE_GAP, K_TILE_GAP, K_BANNER_FACE_HEIGHT, 0.0f};
		}

		case RANK_EMBLEMS: {
			return TileGrid{static_cast<u32>(K_ENUM_COUNT<RankEmblem>), fit_columns(K_RANK_COLUMNS, K_RANK_MIN_WIDTH, K_TILE_GAP, t_width), K_TILE_GAP, K_TILE_GAP, K_RANK_FACE_HEIGHT, note};
		}

		case RANK_BORDERS: {
			return TileGrid{static_cast<u32>(K_ENUM_COUNT<RankBorder>), fit_columns(K_RANK_COLUMNS, K_RANK_MIN_WIDTH, K_TILE_GAP, t_width), K_TILE_GAP, K_TILE_GAP, K_RANK_FACE_HEIGHT, note};
		}

		default: {
			break;
		}
	}

	return TileGrid{};
}

auto SettingsPanel::tile_rect(Rect t_block, RowBlock t_kind, u32 t_index) const -> Rect
{
	const TileGrid grid    = tile_grid(t_kind, t_block.w);
	const auto     columns = static_cast<float>(grid.columns);
	const float    width   = std::floor((t_block.w - grid.gap_x * (columns - 1.0f)) / columns);
	const float    height  = grid.face_height + grid.label_height;
	const auto     column  = static_cast<float>(t_index % grid.columns);
	const auto     line    = static_cast<float>(t_index / grid.columns);

	return on_pixels(Rect{t_block.x + column * (width + grid.gap_x), t_block.y + line * (height + grid.gap_y), width, height});
}

auto SettingsPanel::tile_face(Rect t_tile, RowBlock t_kind) const -> Rect
{
	return Rect{t_tile.x, t_tile.y, t_tile.w, tile_grid(t_kind, t_tile.w).face_height};
}

auto SettingsPanel::tile_at(Rect t_block, RowBlock t_kind, Vec2 t_point) const -> std::optional<u32>
{
	for (const u32 index : std::views::iota(0u, tile_grid(t_kind, t_block.w).count)) {
		if (tile_face(tile_rect(t_block, t_kind, index), t_kind).contains(t_point)) return index;
	}

	return std::nullopt;
}

auto SettingsPanel::tiles_height(RowBlock t_kind, float t_width) const -> float
{
	const TileGrid grid = tile_grid(t_kind, t_width);
	if (grid.count == 0) return 0.0f;

	const auto lines = static_cast<float>((grid.count + grid.columns - 1) / grid.columns);

	return lines * (grid.face_height + grid.label_height) + (lines - 1.0f) * grid.gap_y;
}

auto SettingsPanel::block_height(RowBlock t_block, float t_width) const -> float
{
	switch (t_block) {
		using enum RowBlock;

		case THEMES:
		case PATTERNS:
		case BANNERS:
		case RANK_EMBLEMS:
		case RANK_BORDERS: {
			return tiles_height(t_block, t_width);
		}

		case ACCENTS: {
			Color      colors[K_MAX_ACCENTS];
			const u32  items    = accent_options(colors) + 1;
			const u32  per_line = fit_columns(items, K_SWATCH_SIZE, K_SWATCH_GAP, t_width);
			const auto lines    = static_cast<float>((items + per_line - 1) / per_line);
			return lines * K_SWATCH_SIZE + (lines - 1.0f) * K_SWATCH_GAP;
		}

		case FONTS: {
			const auto count = static_cast<float>(std::max<usize>(m_installed_fonts.names.size(), 1));
			return K_FONT_SEARCH_HEIGHT + std::min(K_FONT_BOX_MAX_HEIGHT, count * K_FONT_ITEM_HEIGHT + K_FONT_BOX_PADDING * 2.0f);
		}

		case CARET: {
			return caret_fits(t_width) ? K_CARET_FIELD_SIZE.y : K_SEGMENTED_HEIGHT + K_CARET_FIELD_GAP + K_CARET_FIELD_SIZE.y;
		}

		case GLASS_DEMO: {
			return K_GLASS_DEMO_HEIGHT;
		}

		case MOTION_DEMO: {
			return K_MOTION_DEMO_HEIGHT;
		}

		case AUTO_LOCK: {
			return K_SEGMENTED_HEIGHT;
		}

		case RIOT_CLIENT: {
			return K_BUTTON_HEIGHT;
		}

		case NONE: {
			break;
		}
	}

	return 0.0f;
}

auto SettingsPanel::layout() const -> SettingsPanel::Layout
{
	const Rect  page = m_bounds;
	const Rect  nav{page.x, page.y, std::min(K_NAV_WIDTH, page.w), page.h};
	const Rect  content{nav.right(), page.y, std::max(0.0f, page.right() - nav.right()), page.h};
	const float padding = std::min(K_COLUMN_PADDING_X, content.w * K_COLUMN_PADDING_SHARE);
	const float width   = std::clamp(content.w - padding * 2.0f, 0.0f, K_COLUMN_MAX_WIDTH);
	const Rect  column{snapped_to_pixel(content.center().x - width * 0.5f), content.y, width, content.h};

	return Layout{page, nav, content, column};
}

auto SettingsPanel::rows(const Layout& t_layout) const -> SettingsPanel::Rows
{
	const Rect  column    = t_layout.column;
	const Font& heading   = m_fonts->caption_strong;
	const bool  searching = is_searching();
	const float top       = t_layout.content.y + K_COLUMN_PADDING_TOP - m_rows_scroll.offset();

	Rows  result{};
	float y = top;

	result.header = Rect{column.x, y, column.w, header_height(column.w)};
	y             = result.header.bottom();

	if (shows_hero()) {
		result.hero = Rect{column.x, y + K_HERO_GAP, column.w, m_library_view->sample_height()};
		y           = result.hero.bottom() + K_HERO_CAPTION_GAP + m_fonts->secondary.line_height();
	}

	std::optional<SettingsSection> section;
	std::string_view               group;

	for (const u32 index : std::views::iota(0u, row_count())) {
		const RowSpec& spec = K_ROW_SPECS[index];

		if (!is_listed(spec)) {
			result.*spec.row = Rect{column.x, y, column.w, 0.0f};
			continue;
		}

		const bool starts_heading = section != spec.section || (!searching && group != spec.group);

		if (starts_heading && result.heading_count < K_MAX_HEADINGS) {
			y += searching ? K_RESULT_TOP : K_GROUP_TOP;

			const std::string_view               title = searching ? K_SECTIONS[spec.section].name : std::string_view{spec.group};
			const std::optional<SettingsSection> jump  = searching ? std::optional{spec.section} : std::nullopt;

			result.headings[result.heading_count] = Heading{Rect{column.x, y, column.w, heading.line_height()}, title, jump, index};
			result.heading_count += 1;
			y += heading.line_height() + K_HEADING_BOTTOM;
		}

		section = spec.section;
		group   = spec.group;

		const float height = row_height(spec, column.w) * m_row_reveal[index];
		result.*spec.row   = Rect{column.x, y, column.w, height};
		y += height;
	}

	result.content_height = y - top + K_COLUMN_PADDING_BOTTOM;

	return result;
}

auto SettingsPanel::content_scroll(const Layout& t_layout, const Rows& t_rows) const -> ScrollGeometry
{
	const Rect content = t_layout.content;
	const Rect track{content.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN, content.y + K_SCROLLBAR_MARGIN, K_SCROLLBAR_WIDTH, std::max(0.0f, content.h - K_SCROLLBAR_MARGIN * 2.0f)};

	return ScrollGeometry{track, t_rows.content_height, content.h};
}

auto SettingsPanel::is_on_screen(const Layout& t_layout, Rect t_rect) const -> bool
{
	return t_rect.h > 0.0f && t_rect.overlaps_vertically(t_layout.content);
}

auto SettingsPanel::nav_inner(const Layout& t_layout) const -> Rect
{
	const Rect nav = t_layout.nav;

	return Rect{nav.x + K_NAV_PADDING_LEFT, nav.y + K_NAV_PADDING_TOP, std::max(0.0f, nav.w - K_NAV_PADDING_LEFT - K_NAV_PADDING_RIGHT), std::max(0.0f, nav.h - K_NAV_PADDING_TOP - K_NAV_PADDING_BOTTOM)};
}

auto SettingsPanel::back_rect(const Layout& t_layout) const -> Rect
{
	const Rect  inner = nav_inner(t_layout);
	const float width = std::ceil(K_BACK_PADDING_X * 2.0f + K_BACK_ICON_SIZE + K_BACK_ICON_GAP + text_width(m_fonts->secondary, K_BACK_LABEL));

	return Rect{inner.x - K_BACK_PADDING_X, inner.y, width, K_BACK_HEIGHT};
}

auto SettingsPanel::nav_title_top(const Layout& t_layout) const -> float
{
	return back_rect(t_layout).bottom() + K_NAV_TITLE_TOP;
}

auto SettingsPanel::search_rect(const Layout& t_layout) const -> Rect
{
	const Rect  inner = nav_inner(t_layout);
	const float top   = nav_title_top(t_layout) + m_fonts->display_strong.line_height() + K_NAV_TITLE_BOTTOM;

	return Rect{inner.x, top, inner.w, K_SEARCH_HEIGHT};
}

auto SettingsPanel::nav_footer(const Layout& t_layout) const -> Rect
{
	const Rect  inner  = nav_inner(t_layout);
	const float width  = std::max(0.0f, inner.w - K_FOOTER_INSET * 2.0f);
	const float line   = m_fonts->caption.line_height();
	const float height = footer_fits_one_line(width) ? line : line * 2.0f;

	return Rect{inner.x + K_FOOTER_INSET, inner.bottom() - height, width, height};
}

auto SettingsPanel::footer_fits_one_line(float t_width) const -> bool
{
	const Font& caption = m_fonts->caption;

	return text_width(caption, K_VERSION_LABEL) + K_FOOTER_LINK_GAP + text_width(caption, K_UPDATE_LINK) <= t_width;
}

auto SettingsPanel::nav_item_height(const Layout& t_layout) const -> float
{
	const float top    = search_rect(t_layout).bottom() + K_SEARCH_GAP;
	const float bottom = nav_footer(t_layout).y - K_FOOTER_GAP;
	const auto  count  = static_cast<float>(K_ENUM_COUNT<SettingsSection>);
	const float fitted = (bottom - top + K_NAV_ITEM_GAP) / count - K_NAV_ITEM_GAP;

	return std::clamp(std::floor(fitted), K_NAV_ITEM_MIN_HEIGHT, K_NAV_ITEM_HEIGHT);
}

auto SettingsPanel::section_rect(const Layout& t_layout, SettingsSection t_section) const -> Rect
{
	const Rect  search = search_rect(t_layout);
	const float height = nav_item_height(t_layout);
	const float top    = search.bottom() + K_SEARCH_GAP + static_cast<float>(enum_index(t_section)) * (height + K_NAV_ITEM_GAP);

	return Rect{search.x, top, search.w, height};
}

auto SettingsPanel::shows_nav_footer(const Layout& t_layout) const -> bool
{
	const Rect last = section_rect(t_layout, enum_at<SettingsSection>(static_cast<u32>(K_ENUM_COUNT<SettingsSection>) - 1));

	return last.bottom() + K_FOOTER_GAP <= nav_footer(t_layout).y;
}

auto SettingsPanel::update_link_rect(const Layout& t_layout) const -> Rect
{
	const Rect  footer = nav_footer(t_layout);
	const float line   = m_fonts->caption.line_height();
	const float width  = std::min(std::ceil(text_width(m_fonts->caption, K_UPDATE_LINK)), footer.w);

	if (footer_fits_one_line(footer.w)) return Rect{footer.right() - width, footer.y, width, line};

	return Rect{footer.x, footer.y + line, width, line};
}

auto SettingsPanel::jump_label(SettingsSection t_section, char (&t_buffer)[64]) const -> std::string_view
{
	return format_into(t_buffer, "Show in {} \u2192", K_SECTIONS[t_section].name);
}

auto SettingsPanel::jump_link_rect(const Heading& t_heading) const -> Rect
{
	if (!t_heading.jump) return Rect{};

	char        buffer[64];
	const float width = std::ceil(text_width(m_fonts->caption, jump_label(*t_heading.jump, buffer)));

	return Rect{t_heading.rect.right() - width, t_heading.rect.y, width, t_heading.rect.h};
}

auto SettingsPanel::slider_rect(const Rows& t_rows, SliderKind t_slider) const -> Rect
{
	const Rect control = parts_of(t_rows, K_SLIDERS[t_slider].row).control;

	return Rect{control.x, control.y, std::max(0.0f, control.w - K_SLIDER_READOUT_GAP - readout_width()), control.h};
}

auto SettingsPanel::slider_value(SliderKind t_slider) const -> float
{
	return m_settings->*K_SLIDERS[t_slider].value;
}

auto SettingsPanel::slider_fraction(SliderKind t_slider) const -> float
{
	const SliderSpec& spec = K_SLIDERS[t_slider];

	return fraction_in(m_slider_shown[t_slider], spec.min, spec.max);
}

auto SettingsPanel::slider_readout(SliderKind t_slider, char (&t_buffer)[16]) const -> std::string_view
{
	const float shown = m_slider_shown[t_slider];

	switch (t_slider) {
		using enum SliderKind;

		case ANIMATION_SPEED:
		case SNOW_SPEED:
		case RAIN_SPEED: {
			return format_into(t_buffer, "{:.2f}x", shown);
		}

		case SNOW_ANGLE:
		case RAIN_ANGLE: {
			return format_into(t_buffer, "{}\u00B0", std::lround(shown));
		}

		case CORNER_ROUNDNESS: {
			if (shown < K_SAME_VALUE) return "Sharp";
			break;
		}

		default: {
			break;
		}
	}

	return format_into(t_buffer, "{:.0f}%", shown * 100.0f);
}

auto SettingsPanel::apply_slider(SliderKind t_slider, float t_fraction) -> void
{
	const SliderSpec& spec  = K_SLIDERS[t_slider];
	m_settings->*spec.value = value_at(t_fraction, spec.min, spec.max);

	if (t_slider == SliderKind::ANIMATION_SPEED) {
		animation::set_speed(m_settings->animation_speed);
	}
}

auto SettingsPanel::slider_fraction_at(const Rows& t_rows, SliderKind t_slider, float t_x) const -> float
{
	const Rect track = slider_rect(t_rows, t_slider);

	return track.w > 0.0f ? std::clamp((t_x - track.x) / track.w, 0.0f, 1.0f) : 0.0f;
}

auto SettingsPanel::segment_width(ChoiceKind t_choice, u32 t_option) const -> float
{
	return std::ceil(text_width(m_fonts->secondary, K_CHOICES[t_choice].labels[t_option])) + K_SEGMENT_PADDING_X * 2.0f;
}

auto SettingsPanel::segmented_width(ChoiceKind t_choice) const -> float
{
	const auto count = static_cast<u32>(K_CHOICES[t_choice].labels.size());
	float      width = K_SEGMENTED_INSET * 2.0f + K_SEGMENT_GAP * static_cast<float>(count - 1);

	for (const u32 option : std::views::iota(0u, count)) {
		width += segment_width(t_choice, option);
	}

	return width;
}

auto SettingsPanel::caret_fits(float t_width) const -> bool
{
	return segmented_width(ChoiceKind::CARET_STYLE) + K_CARET_FIELD_GAP + K_CARET_FIELD_SIZE.x <= t_width;
}

auto SettingsPanel::segmented_rect(const Rows& t_rows, ChoiceKind t_choice) const -> Rect
{
	Rect Rows::* const row   = K_CHOICES[t_choice].row;
	const RowParts     parts = parts_of(t_rows, row);

	if (spec_of(row).control == RowControl::CHOICE) return parts.control;

	const Rect  block        = parts.block;
	const float width        = std::min(segmented_width(t_choice), block.w);
	const bool  inline_caret = t_choice == ChoiceKind::CARET_STYLE && caret_fits(block.w);
	const float y            = inline_caret ? block.y + (K_CARET_FIELD_SIZE.y - K_SEGMENTED_HEIGHT) * 0.5f : block.y;

	return on_pixels(Rect{block.x, y, width, K_SEGMENTED_HEIGHT});
}

auto SettingsPanel::segment_rect(Rect t_control, ChoiceKind t_choice, u32 t_option) const -> Rect
{
	const auto  count   = static_cast<u32>(K_CHOICES[t_choice].labels.size());
	const float shared  = (t_control.w - K_SEGMENTED_INSET * 2.0f - K_SEGMENT_GAP * static_cast<float>(count - 1)) / static_cast<float>(count);
	const bool  natural = segmented_width(t_choice) <= t_control.w + K_SAME_VALUE;
	const auto  width   = [&](u32 t_index) { return natural ? segment_width(t_choice, t_index) : shared; };

	float x = t_control.x + K_SEGMENTED_INSET;
	for (const u32 option : std::views::iota(0u, t_option)) {
		x += width(option) + K_SEGMENT_GAP;
	}

	return Rect{x, t_control.y + K_SEGMENTED_INSET, width(t_option), t_control.h - K_SEGMENTED_INSET * 2.0f};
}

auto SettingsPanel::segment_at(const Rows& t_rows, ChoiceKind t_choice, Vec2 t_point) const -> std::optional<u32>
{
	const Rect control = segmented_rect(t_rows, t_choice);
	if (!control.contains(t_point)) return std::nullopt;

	for (const u32 option : std::views::iota(0u, static_cast<u32>(K_CHOICES[t_choice].labels.size()))) {
		if (segment_rect(control, t_choice, option).inset(-K_SEGMENT_GAP * 0.5f, -K_SEGMENTED_INSET).contains(t_point)) return option;
	}

	return std::nullopt;
}

auto SettingsPanel::stepper_minus(Rect t_stepper) const -> Rect
{
	return Rect{t_stepper.x, t_stepper.y, K_STEPPER_BUTTON, t_stepper.h};
}

auto SettingsPanel::stepper_plus(Rect t_stepper) const -> Rect
{
	return Rect{t_stepper.right() - K_STEPPER_BUTTON, t_stepper.y, K_STEPPER_BUTTON, t_stepper.h};
}

auto SettingsPanel::button_rect(const Rows& t_rows, PageButton t_button) const -> Rect
{
	const RowParts parts = parts_of(t_rows, K_BUTTONS[t_button].row);

	switch (t_button) {
		using enum PageButton;

		case OPEN_LOGS: {
			return parts.beside;
		}

		case BROWSE_RIOT_CLIENT: {
			const float width = button_width(t_button);
			return on_pixels(Rect{parts.block.right() - width, parts.block.y, width, K_BUTTON_HEIGHT});
		}

		default: {
			break;
		}
	}

	return parts.control;
}

auto SettingsPanel::accent_options(Color (&t_colors)[K_MAX_ACCENTS]) const -> u32
{
	const Color fallback = theme_preset(m_settings->theme).default_accent;
	u32         count    = 0;

	t_colors[count] = fallback;
	count += 1;

	for (const Color preset : K_ACCENT_PRESETS) {
		if (same_rgb(preset, fallback) || count == K_MAX_ACCENTS) continue;

		t_colors[count] = preset;
		count += 1;
	}

	return count;
}

auto SettingsPanel::accent_swatch(Rect t_block, u32 t_index) const -> Rect
{
	Color      colors[K_MAX_ACCENTS];
	const u32  items    = accent_options(colors) + 1;
	const u32  per_line = fit_columns(items, K_SWATCH_SIZE, K_SWATCH_GAP, t_block.w);
	const auto column   = static_cast<float>(t_index % per_line);
	const auto line     = static_cast<float>(t_index / per_line);

	return Rect{t_block.x + column * (K_SWATCH_SIZE + K_SWATCH_GAP), t_block.y + line * (K_SWATCH_SIZE + K_SWATCH_GAP), K_SWATCH_SIZE, K_SWATCH_SIZE};
}

auto SettingsPanel::chosen_accent() const -> std::optional<u32>
{
	Color     colors[K_MAX_ACCENTS];
	const u32 count = accent_options(colors);

	for (const u32 index : std::views::iota(0u, count)) {
		if (same_rgb(colors[index], m_settings->accent)) return index;
	}

	return std::nullopt;
}

auto SettingsPanel::banner_pills(Rect t_face, bool t_custom) const -> BannerPills
{
	const Font& font    = m_fonts->caption_strong;
	const float height  = font.line_height() + K_BANNER_PILL_PADDING.y * 2.0f;
	const float replace = std::ceil(text_width(font, K_REPLACE_LABEL)) + K_BANNER_PILL_PADDING.x * 2.0f;
	const float restore = t_custom ? std::ceil(text_width(font, K_RESTORE_LABEL)) + K_BANNER_PILL_PADDING.x * 2.0f : 0.0f;
	const float total   = replace + (t_custom ? K_BANNER_PILL_GAP + restore : 0.0f);
	const float x       = snapped_to_pixel(t_face.center().x - total * 0.5f);
	const float y       = snapped_to_pixel(t_face.center().y - height * 0.5f);

	return BannerPills{Rect{x, y, replace, height}, t_custom ? Rect{x + replace + K_BANNER_PILL_GAP, y, restore, height} : Rect{}};
}

auto SettingsPanel::font_search_rect(Rect t_box) const -> Rect
{
	return Rect{t_box.x, t_box.y, t_box.w, K_FONT_SEARCH_HEIGHT};
}

auto SettingsPanel::font_list_rect(Rect t_box) const -> Rect
{
	return Rect{t_box.x, t_box.y + K_FONT_SEARCH_HEIGHT, t_box.w, std::max(0.0f, t_box.h - K_FONT_SEARCH_HEIGHT)}.inset(K_FONT_BOX_PADDING);
}

auto SettingsPanel::font_scroll(Rect t_box) const -> ScrollGeometry
{
	const Rect list = font_list_rect(t_box);
	const Rect track{t_box.right() - K_SCROLLBAR_WIDTH - K_FONT_BOX_PADDING, list.y, K_SCROLLBAR_WIDTH, list.h};

	return ScrollGeometry{track, static_cast<float>(m_font_matches.size()) * K_FONT_ITEM_HEIGHT, list.h};
}

auto SettingsPanel::font_item_rect(Rect t_box, u32 t_position) const -> Rect
{
	const Rect  list   = font_list_rect(t_box);
	const float scroll = Scrollable::is_needed(font_scroll(t_box)) ? K_SCROLLBAR_WIDTH + K_FONT_BOX_PADDING : 0.0f;

	return Rect{list.x, list.y + static_cast<float>(t_position) * K_FONT_ITEM_HEIGHT - m_font_scroll.offset(), list.w - scroll, K_FONT_ITEM_HEIGHT};
}

auto SettingsPanel::font_at(Rect t_box, Vec2 t_point) const -> std::optional<u32>
{
	const Rect list = font_list_rect(t_box);
	if (!list.contains(t_point) || m_font_scroll.is_over_track(t_point, font_scroll(t_box))) return std::nullopt;

	const auto position = static_cast<u32>((t_point.y - list.y + m_font_scroll.offset()) / K_FONT_ITEM_HEIGHT);
	if (position >= m_font_matches.size()) return std::nullopt;

	return m_font_matches[position];
}

auto SettingsPanel::font_box(const Layout& t_layout, const Rows& t_rows) const -> std::optional<Rect>
{
	if (!is_on_screen(t_layout, t_rows.font)) return std::nullopt;

	return parts_of(t_rows, &Rows::font).block;
}

auto SettingsPanel::caret_field_rect(const Rows& t_rows) const -> Rect
{
	const Rect block    = parts_of(t_rows, &Rows::caret_style).block;
	const Rect segments = segmented_rect(t_rows, ChoiceKind::CARET_STYLE);

	if (caret_fits(block.w)) return on_pixels(Rect{segments.right() + K_CARET_FIELD_GAP, block.y, K_CARET_FIELD_SIZE.x, K_CARET_FIELD_SIZE.y});

	return on_pixels(Rect{block.x, segments.bottom() + K_CARET_FIELD_GAP, std::min(K_CARET_FIELD_SIZE.x, block.w), K_CARET_FIELD_SIZE.y});
}

auto SettingsPanel::border_sample() const -> const Account&
{
	for (const Game& game : std::span{m_library->games, m_library->game_count}) {
		if (!account_badges::has_ranks(game) || account_badges::ranked_game(game) != RankedGame::LEAGUE) continue;

		for (const Account& account : std::span{game.accounts, game.account_count}) {
			if (account_badges::standing(account, RankedGame::LEAGUE) == account_badges::Standing::RANKED) return account;
		}
	}

	return m_border_sample;
}

auto SettingsPanel::demo_game() const -> const Game*
{
	if (const Game* shown = m_library_view->shown_game(); shown != nullptr && shown->banner != nullptr) return shown;

	for (const Game& game : std::span{m_library->games, m_library->game_count}) {
		if (game.banner != nullptr) return &game;
	}

	return nullptr;
}

auto SettingsPanel::nav_hit(const Layout& t_layout, Vec2 t_point) const -> Hit
{
	if (!t_layout.nav.contains(t_point)) return Hit{};
	if (back_rect(t_layout).contains(t_point)) return Hit{Target::BACK};

	const Rect search = search_rect(t_layout);
	if (is_searching() && controls::search_clear_rect(search).contains(t_point)) return Hit{Target::SEARCH_CLEAR};
	if (search.contains(t_point)) return Hit{};

	for (const SettingsSection section : each<SettingsSection>()) {
		if (section_rect(t_layout, section).contains(t_point)) return Hit{Target::SECTION, 0, enum_index(section)};
	}

	if (shows_nav_footer(t_layout) && update_link_rect(t_layout).contains(t_point)) return Hit{Target::UPDATE_LINK};

	return Hit{};
}

auto SettingsPanel::block_hit(const Rows& t_rows, const RowSpec& t_spec, Rect t_block, Vec2 t_point) const -> Hit
{
	if (!t_block.contains(t_point)) return Hit{};

	switch (t_spec.block) {
		using enum RowBlock;

		case THEMES: {
			const std::optional<u32> theme = tile_at(t_block, THEMES, t_point);
			return theme ? Hit{Target::THEME, 0, *theme} : Hit{};
		}

		case ACCENTS: {
			Color     colors[K_MAX_ACCENTS];
			const u32 count = accent_options(colors);

			for (const u32 index : std::views::iota(0u, count + 1)) {
				if (!accent_swatch(t_block, index).contains(t_point)) continue;

				return index == count ? Hit{Target::CUSTOM_ACCENT} : Hit{Target::ACCENT, 0, index};
			}

			return Hit{};
		}

		case PATTERNS: {
			const std::optional<u32> pattern = tile_at(t_block, PATTERNS, t_point);
			return pattern ? Hit{Target::PATTERN, 0, *pattern} : Hit{};
		}

		case BANNERS: {
			const std::optional<u32> game = tile_at(t_block, BANNERS, t_point);
			if (!game) return Hit{};

			const bool custom = m_library->games[*game].custom_banner;
			const Rect face   = tile_face(tile_rect(t_block, BANNERS, *game), BANNERS);

			return custom && banner_pills(face, true).restore.contains(t_point) ? Hit{Target::BANNER_RESET, 0, *game} : Hit{Target::BANNER, 0, *game};
		}

		case FONTS: {
			const std::optional<u32> font = font_at(t_block, t_point);
			return font ? Hit{Target::FONT, 0, *font} : Hit{};
		}

		case CARET:
		case AUTO_LOCK: {
			const ChoiceKind         choice = *choice_on(t_spec.row);
			const std::optional<u32> option = segment_at(t_rows, choice, t_point);
			return option ? Hit{Target::SEGMENT, enum_index(choice), *option} : Hit{};
		}

		case RANK_EMBLEMS:
		case RANK_BORDERS: {
			const ChoiceKind         choice = *choice_on(t_spec.row);
			const std::optional<u32> option = tile_at(t_block, t_spec.block, t_point);
			return option ? Hit{Target::SEGMENT, enum_index(choice), *option} : Hit{};
		}

		case RIOT_CLIENT: {
			return button_rect(t_rows, PageButton::BROWSE_RIOT_CLIENT).contains(t_point) ? Hit{Target::BUTTON, enum_index(PageButton::BROWSE_RIOT_CLIENT)} : Hit{};
		}

		case GLASS_DEMO:
		case MOTION_DEMO:
		case NONE: {
			break;
		}
	}

	return Hit{};
}

auto SettingsPanel::row_hit(const Rows& t_rows, u32 t_row, Vec2 t_point) const -> Hit
{
	const RowSpec& spec  = K_ROW_SPECS[t_row];
	const RowParts parts = row_parts(spec, t_rows.*spec.row);

	if (const std::optional<ResettableSetting> reset = reset_on(spec.row); reset && can_reset(*reset) && parts.reset.contains(t_point)) return Hit{Target::RESET, enum_index(*reset)};

	switch (spec.control) {
		using enum RowControl;

		case TOGGLE: {
			if (parts.control.contains(t_point)) return Hit{Target::TOGGLE, *toggle_on(spec.row)};
			break;
		}

		case SLIDER: {
			const SliderKind slider = *slider_on(spec.row);
			const Rect       track  = slider_rect(t_rows, slider);
			const Rect       reach{track.x - K_SLIDER_THUMB * 0.5f, parts.head.y, track.w + K_SLIDER_THUMB, parts.head.h};
			if (reach.contains(t_point)) return Hit{Target::SLIDER, enum_index(slider)};
			break;
		}

		case CHOICE: {
			const ChoiceKind choice = *choice_on(spec.row);
			if (const std::optional<u32> option = segment_at(t_rows, choice, t_point)) return Hit{Target::SEGMENT, enum_index(choice), *option};
			break;
		}

		case STEPPER: {
			if (stepper_minus(parts.control).contains(t_point)) return Hit{Target::STEP_DOWN, t_row};
			if (stepper_plus(parts.control).contains(t_point)) return Hit{Target::STEP_UP, t_row};
			break;
		}

		case BUTTON: {
			if (parts.control.contains(t_point)) return Hit{Target::BUTTON, enum_index(*button_on(spec.row))};
			break;
		}

		case NONE: {
			break;
		}
	}

	if (spec.row == &Rows::diagnostic_log && parts.beside.contains(t_point)) return Hit{Target::BUTTON, enum_index(PageButton::OPEN_LOGS)};

	return block_hit(t_rows, spec, parts.block, t_point);
}

auto SettingsPanel::hit_at(const Layout& t_layout, const Rows& t_rows, Vec2 t_point) const -> Hit
{
	if (const Hit nav = nav_hit(t_layout, t_point); nav.target != Target::NONE) return nav;
	if (!t_layout.content.contains(t_point)) return Hit{};

	for (const Heading& heading : std::span{t_rows.headings, t_rows.heading_count}) {
		if (jump_link_rect(heading).contains(t_point)) return Hit{Target::JUMP, heading.first_row};
	}

	for (const u32 row : std::views::iota(0u, row_count())) {
		if (m_row_reveal[row] < K_HALF_SHOWN) continue;
		if ((t_rows.*K_ROW_SPECS[row].row).contains(t_point)) return row_hit(t_rows, row, t_point);
	}

	return Hit{};
}

auto SettingsPanel::is_dragging() const -> bool
{
	return m_rows_scroll.m_dragging || m_font_scroll.m_dragging || m_color_picker.is_dragging() || m_search.m_selecting || m_font_query.m_selecting || std::ranges::any_of(m_slider_drags, &Draggable::m_pressed);
}

auto SettingsPanel::is_pointer_live() const -> bool
{
	return m_open && m_bounds.contains(m_mouse) && !m_color_picker.contains(m_mouse) && !is_dragging();
}

auto SettingsPanel::is_hovered(Hit t_hit) const -> bool
{
	return m_hovered == t_hit;
}

auto SettingsPanel::is_tile_chosen(TileGroup t_group, u32 t_tile) const -> bool
{
	switch (t_group) {
		using enum TileGroup;

		case THEMES: {
			return t_tile == enum_index(m_settings->theme);
		}

		case PATTERNS: {
			return t_tile == enum_index(m_settings->background_style);
		}

		case RANK_EMBLEMS: {
			return t_tile == enum_index(m_settings->rank_emblem);
		}

		case RANK_BORDERS: {
			return t_tile == enum_index(m_settings->rank_border);
		}

		case ACCENTS: {
			Color                    colors[K_MAX_ACCENTS];
			const u32                custom = accent_options(colors);
			const std::optional<u32> chosen = chosen_accent();

			return t_tile == custom ? !chosen || m_color_picker.m_open : chosen == t_tile;
		}

		case COUNT: {
			break;
		}
	}

	return false;
}

auto SettingsPanel::select_section(SettingsSection t_section) -> void
{
	if (t_section == m_section) return;

	m_section            = t_section;
	m_rows_scroll        = Scrollable{};
	m_font_list_revealed = false;
	m_color_picker.close();
	m_tooltip.reset();
}

auto SettingsPanel::jump_to_row(u32 t_row) -> void
{
	const RowSpec& spec = K_ROW_SPECS[t_row];

	clear_search();
	select_section(spec.section);

	const Layout current      = layout();
	const Rows   current_rows = rows(current);
	const Rect   target       = current_rows.*spec.row;

	m_rows_scroll.jump_to(target.y - current.content.y + m_rows_scroll.offset() - K_JUMP_MARGIN, content_scroll(current, current_rows));
	m_flash_row = t_row;
	m_flash     = 1.0f;
}

auto SettingsPanel::refresh_search() -> void
{
	const std::string_view query = m_search.value();
	if (query == std::string_view{m_applied_query}) return;

	copy_to(query, m_applied_query);
	m_rows_scroll = Scrollable{};
	m_color_picker.close();
	m_tooltip.reset();
}

auto SettingsPanel::clear_search() -> void
{
	m_search.set_value("");
	refresh_search();
}

auto SettingsPanel::focus_search() -> void
{
	m_font_query.set_focused(false);
	m_search.set_focused(true);
	m_search.apply(TextEdit::SELECT_ALL);
}

auto SettingsPanel::toggle_accent_picker(const Rows& t_rows) -> void
{
	if (m_color_picker.m_open) {
		m_color_picker.close();
		return;
	}

	Color      colors[K_MAX_ACCENTS];
	const u32  count  = accent_options(colors);
	const Rect anchor = accent_swatch(parts_of(t_rows, &Rows::accent).block, count);

	m_color_picker.open(m_settings->accent, anchor, m_bounds);
}

auto SettingsPanel::can_reset(ResettableSetting t_setting) const -> bool
{
	return !K_RESETS[t_setting].is_default(m_settings);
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

	if (m_font_samples.size() > K_FONT_SAMPLE_CACHE) {
		std::erase_if(m_font_samples, [](const auto& t_entry) { return !t_entry.second.used; });
	}

	for (auto& [item, sample] : m_font_samples) {
		sample.used = false;
	}
}

auto SettingsPanel::reveal_chosen_font(Rect t_box) -> void
{
	if (m_font_list_revealed || m_installed_fonts.names.empty()) return;

	m_font_list_revealed = true;

	const std::optional<u32> chosen = m_installed_fonts.index_of_file(m_settings->font_name);
	if (!chosen) return;

	const auto found = std::ranges::find(m_font_matches, *chosen);
	if (found == m_font_matches.end()) return;

	const auto           position = static_cast<float>(found - m_font_matches.begin());
	const ScrollGeometry geometry = font_scroll(t_box);
	m_font_scroll.jump_to(position * K_FONT_ITEM_HEIGHT - (geometry.visible_height - K_FONT_ITEM_HEIGHT) * 0.5f, geometry);
}

// Listing every installed font takes a moment on macOS, so it happens off the UI thread: once at startup and again whenever settings opens, which picks up fonts installed since.
auto SettingsPanel::start_font_scan() -> void
{
	if (m_font_scan.valid()) return;

	m_font_scan = std::async(std::launch::async, installed_fonts);
}

auto SettingsPanel::take_font_scan() -> void
{
	if (!m_font_scan.valid() || m_font_scan.wait_for(std::chrono::seconds(0)) != std::future_status::ready) return;

	m_installed_fonts = m_font_scan.get();
	m_font_samples.clear();
	refresh_font_matches();
}

auto SettingsPanel::refresh_font_matches() -> void
{
	const std::string_view query = m_font_query.value();

	m_applied_font_query.assign(query);
	m_font_matches.clear();

	for (const u32 index : std::views::iota(0u, static_cast<u32>(m_installed_fonts.names.size()))) {
		if (query.empty() || find_ignoring_case(m_installed_fonts.names[index], query) != std::string_view::npos) {
			m_font_matches.push_back(index);
		}
	}

	m_font_scroll.jump_to(0.0f, ScrollGeometry{});
}

auto SettingsPanel::choose_font(u32 t_index) -> void
{
	const std::string& file = m_installed_fonts.files[t_index];
	if (!load_fonts(file)) return;

	copy_to(file, m_settings->font_name);
}

auto SettingsPanel::restore_font() -> void
{
	if (!load_fonts(K_DEFAULT_SETTINGS.font_name)) return;

	copy_to(K_DEFAULT_SETTINGS.font_name, m_settings->font_name);
}

auto SettingsPanel::restore_font_size(float Settings::* t_size) -> void
{
	m_settings->*t_size = K_DEFAULT_SETTINGS.*t_size;
	m_font_samples.clear();
	load_fonts(m_settings->font_name);
}

auto SettingsPanel::step_font_size(Rect Rows::* t_row, float t_step) -> void
{
	const bool  primary = t_row == &Rows::font_size;
	float&      size    = primary ? m_settings->font_size : m_settings->secondary_font_size;
	const float least   = primary ? K_FONT_SIZE_MIN : K_SECONDARY_FONT_SIZE_MIN;
	const float most    = primary ? K_FONT_SIZE_MAX : K_SECONDARY_FONT_SIZE_MAX;
	const float next    = std::clamp(size + t_step, least, most);

	if (next == size) return;

	size = next;
	m_font_samples.clear();
	load_fonts(m_settings->font_name);
}

auto SettingsPanel::select_theme(ThemeKind t_theme) -> void
{
	m_settings->accent = accent_for_theme(m_settings->theme, m_settings->accent, t_theme);
	m_settings->theme  = t_theme;
	m_color_picker.close();
	fade_to_theme(t_theme);
}

auto SettingsPanel::pull_picked_color() -> void
{
	if (m_color_picker.take_changed()) {
		m_settings->accent = m_color_picker.m_color;
	}
}

auto SettingsPanel::handle_click(const Rows& t_rows, Hit t_hit) -> void
{
	if (t_hit.target != Target::CUSTOM_ACCENT) {
		m_color_picker.close();
	}

	switch (t_hit.target) {
		using enum Target;

		case BACK: {
			close();
			break;
		}

		case SECTION: {
			clear_search();
			select_section(enum_at<SettingsSection>(t_hit.option));
			break;
		}

		case UPDATE_LINK: {
			m_commands->push(Command{.type = CommandType::CHECK_FOR_UPDATES});
			break;
		}

		case SEARCH_CLEAR: {
			clear_search();
			m_search.set_focused(true);
			break;
		}

		case JUMP: {
			jump_to_row(t_hit.index);
			break;
		}

		case RESET: {
			reset_to_default(enum_at<ResettableSetting>(t_hit.index));
			break;
		}

		case TOGGLE: {
			bool& value = m_settings->*K_TOGGLES[t_hit.index].value;
			value       = !value;
			animation::set_enabled(m_settings->animations_enabled);
			break;
		}

		case SEGMENT: {
			K_CHOICES[enum_at<ChoiceKind>(t_hit.index)].choose(m_settings, t_hit.option);
			break;
		}

		case STEP_DOWN:
		case STEP_UP: {
			step_font_size(K_ROW_SPECS[t_hit.index].row, t_hit.target == STEP_UP ? 1.0f : -1.0f);
			break;
		}

		case BUTTON: {
			const auto button = enum_at<PageButton>(t_hit.index);
			m_commands->push(Command{.type = K_BUTTONS[button].command});

			if (button == PageButton::CHANGE_PASSWORD) {
				close();
			}

			break;
		}

		case THEME: {
			select_theme(enum_at<ThemeKind>(t_hit.option));
			break;
		}

		case ACCENT: {
			Color colors[K_MAX_ACCENTS];
			std::ignore        = accent_options(colors);
			m_settings->accent = colors[t_hit.option];
			break;
		}

		case CUSTOM_ACCENT: {
			toggle_accent_picker(t_rows);
			break;
		}

		case PATTERN: {
			m_settings->background_style = enum_at<BackgroundStyle>(t_hit.option);
			break;
		}

		case BANNER: {
			m_commands->push(Command{.type = CommandType::CHOOSE_BANNER_IMAGE, .game = t_hit.option});
			break;
		}

		case BANNER_RESET: {
			m_commands->push(Command{.type = CommandType::REMOVE_BANNER_IMAGE, .game = t_hit.option});
			break;
		}

		case FONT: {
			choose_font(t_hit.option);
			break;
		}

		case SLIDER:
		case NONE: {
			break;
		}
	}
}

auto SettingsPanel::update(float t_delta_seconds) -> void
{
	trim_font_samples();

	if (m_font_scan.valid()) {
		take_font_scan();
		animation::request_frame();
	}

	m_open_amount = animation::ease_toward(m_open_amount, m_open ? 1.0f : 0.0f, K_OPEN_EASE_RATE, t_delta_seconds);

	for (const u32 i : std::views::iota(0u, K_TOGGLE_COUNT)) {
		const float target = m_settings->*K_TOGGLES[i].value ? 1.0f : 0.0f;
		m_toggles_shown[i] = animation::ease_toward(m_toggles_shown[i], target, K_TOGGLE_EASE_RATE, t_delta_seconds);
	}

	const auto ease_value = [t_delta_seconds](float t_shown, float t_actual) { return animation::ease_toward(t_shown, t_actual, K_VALUE_EASE_RATE, t_delta_seconds); };

	m_font_size_shown           = ease_value(m_font_size_shown, m_settings->font_size);
	m_secondary_font_size_shown = ease_value(m_secondary_font_size_shown, m_settings->secondary_font_size);

	for (const SliderKind slider : each<SliderKind>()) {
		const float actual     = slider_value(slider);
		m_slider_shown[slider] = m_slider_drags[slider].m_pressed ? actual : ease_value(m_slider_shown[slider], actual);
	}

	for (const ChoiceKind choice : each<ChoiceKind>()) {
		const auto chosen      = static_cast<float>(K_CHOICES[choice].chosen(m_settings));
		m_choice_shown[choice] = animation::ease_toward(m_choice_shown[choice], chosen, K_SLIDE_EASE_RATE, t_delta_seconds);
	}

	for (const TileGroup group : each<TileGroup>()) {
		for (const u32 tile : std::views::iota(0u, K_MAX_GROUP_TILES)) {
			const float target      = is_tile_chosen(group, tile) ? 1.0f : 0.0f;
			m_tile_lit[group][tile] = animation::ease_toward(m_tile_lit[group][tile], target, K_SELECTION_EASE_RATE, t_delta_seconds);
		}
	}

	for (const u32 row : std::views::iota(0u, row_count())) {
		const float target = is_shown(K_ROW_SPECS[row]) ? 1.0f : 0.0f;
		m_row_reveal[row]  = animation::ease_toward(m_row_reveal[row], target, K_REVEAL_EASE_RATE, t_delta_seconds);
	}

	set_corner_roundness(m_slider_shown[SliderKind::CORNER_ROUNDNESS]);

	m_section_indicator = animation::ease_toward(m_section_indicator, static_cast<float>(enum_index(m_section)), K_SLIDE_EASE_RATE, t_delta_seconds, animation::K_SETTLED_PIXELS / K_NAV_ITEM_HEIGHT);
	m_flash             = animation::step_toward(m_flash, 0.0f, K_FLASH_SECONDS, t_delta_seconds);

	m_search.update(t_delta_seconds);
	refresh_search();

	m_font_query.update(t_delta_seconds);
	if (m_font_query.value() != m_applied_font_query) {
		refresh_font_matches();
	}

	m_color_picker.update(t_delta_seconds);
	pull_picked_color();

	const Layout current      = layout();
	const Rows   current_rows = rows(current);

	if (m_color_picker.m_open && !is_on_screen(current, current_rows.accent)) {
		m_color_picker.close();
	}

	if (m_open && is_on_screen(current, current_rows.caret_style)) {
		update_caret_sample(t_delta_seconds);
	}

	if (m_open && is_on_screen(current, current_rows.animations)) {
		update_motion_demo(t_delta_seconds);
	}

	update_hover(t_delta_seconds, current, current_rows);

	m_rows_scroll.update(t_delta_seconds);
	m_font_scroll.update(t_delta_seconds);
	m_tooltip.update(t_delta_seconds);
}

auto SettingsPanel::update_caret_sample(float t_delta_seconds) -> void
{
	m_caret_sample_clock += t_delta_seconds;

	const float wait = caret_sample_wait();

	if (m_caret_sample_clock < wait) {
		m_caret_sample.update(t_delta_seconds);
		animation::request_frame_after(wait - m_caret_sample_clock);
		return;
	}

	m_caret_sample_clock = 0.0f;
	advance_caret_sample();
	m_caret_sample.update(input_frame_seconds(t_delta_seconds));
	animation::request_frame_after(caret_sample_wait());
}

auto SettingsPanel::caret_sample_wait() const -> float
{
	switch (m_caret_sample_step) {
		using enum CaretSampleStep;

		case TYPING: {
			return K_CARET_TYPE_SECONDS;
		}

		case RESTING: {
			return K_CARET_REST_SECONDS;
		}

		case SELECTED: {
			return K_CARET_SELECTED_SECONDS;
		}

		case CLEARED: {
			return K_CARET_CLEARED_SECONDS;
		}
	}

	return K_CARET_TYPE_SECONDS;
}

auto SettingsPanel::advance_caret_sample() -> void
{
	switch (m_caret_sample_step) {
		using enum CaretSampleStep;

		case TYPING: {
			m_caret_sample.on_char(static_cast<u8>(K_CARET_SAMPLE[m_caret_sample_typed]));
			m_caret_sample_typed += 1;

			if (m_caret_sample_typed == K_CARET_SAMPLE.size()) {
				m_caret_sample_step = RESTING;
			}
			break;
		}

		case RESTING: {
			m_caret_sample.on_key_down(os::Key::A, os::Modifiers{.shortcut = true});
			m_caret_sample_step = SELECTED;
			break;
		}

		case SELECTED: {
			m_caret_sample.on_key_down(os::Key::BACKSPACE, os::Modifiers{});
			m_caret_sample_typed = 0;
			m_caret_sample_step  = CLEARED;
			break;
		}

		case CLEARED: {
			m_caret_sample_step = TYPING;
			break;
		}
	}
}

auto SettingsPanel::update_motion_demo(float t_delta_seconds) -> void
{
	m_motion_clock += t_delta_seconds;

	const bool  stepped = m_motion_clock >= K_MOTION_STEP_SECONDS;
	const float seconds = stepped ? input_frame_seconds(t_delta_seconds) : t_delta_seconds;

	if (stepped) {
		m_motion_clock = 0.0f;
		m_motion_step  = (m_motion_step + 1) % K_MOTION_STOP_COUNT;
	}

	const float segment_target = static_cast<float>(K_MOTION_SEGMENT_STOPS[m_motion_step]);
	const float switch_target  = m_motion_step % 2 == 1 ? 1.0f : 0.0f;

	m_motion_segment = animation::ease_toward(m_motion_segment, segment_target, K_SLIDE_EASE_RATE, seconds);
	m_motion_switch  = animation::ease_toward(m_motion_switch, switch_target, K_TOGGLE_EASE_RATE, seconds);
	m_motion_value   = animation::ease_toward(m_motion_value, K_MOTION_SLIDER_STOPS[m_motion_step], K_VALUE_EASE_RATE, seconds);
	animation::request_frame_after(K_MOTION_STEP_SECONDS - m_motion_clock);
}

auto SettingsPanel::update_hover(float t_delta_seconds, const Layout& t_layout, const Rows& t_rows) -> void
{
	const bool live = is_pointer_live();
	m_hovered       = live ? hit_at(t_layout, t_rows, m_mouse) : Hit{};

	for (const SliderKind slider : each<SliderKind>()) {
		const bool engaged     = m_slider_drags[slider].m_pressed || is_hovered(Hit{Target::SLIDER, enum_index(slider)});
		m_slider_hover[slider] = animation::ease_toward(m_slider_hover[slider], engaged ? 1.0f : 0.0f, K_HOVER_EASE_RATE, t_delta_seconds);
	}

	for (const ResettableSetting setting : each<ResettableSetting>()) {
		const Rect row    = t_rows.*K_RESETS[setting].row;
		const bool on_row = live && is_on_screen(t_layout, row) && t_layout.content.contains(m_mouse) && row.contains(m_mouse);
		const bool shown  = on_row && can_reset(setting);

		m_reset_visible[setting] = animation::ease_toward(m_reset_visible[setting], shown ? 1.0f : 0.0f, K_RESET_APPEAR_RATE, t_delta_seconds);
		m_reset_spin[setting]    = animation::ease_toward(m_reset_spin[setting], 0.0f, K_RESET_SPIN_RATE, t_delta_seconds);
	}

	if (m_hovered.target == Target::RESET) {
		const auto setting = enum_at<ResettableSetting>(m_hovered.index);
		m_tooltip.request(K_RESET_TIP, parts_of(t_rows, K_RESETS[setting].row).reset);
	}

	if (const std::optional<ColorPickerHint> hint = m_color_picker.hint(m_mouse)) {
		m_tooltip.request(hint->text, hint->anchor);
	}
}

auto SettingsPanel::on_pointer_down(Vec2 t_point) -> bool
{
	if (!m_open || !m_bounds.contains(t_point)) return false;

	m_pressed_inside = true;

	if (m_color_picker.on_pointer_down(t_point)) {
		pull_picked_color();
		return true;
	}

	const Layout current    = layout();
	const Rect   search     = search_rect(current);
	const bool   over_clear = is_searching() && controls::search_clear_rect(search).contains(t_point);

	if (search.contains(t_point) && !over_clear) {
		m_color_picker.close();
		m_font_query.set_focused(false);
		m_search.set_focused(true);
		m_search.on_pointer_down(m_fonts->body, controls::search_text_rect(search, K_SEARCH_INSET), t_point.x);
		return true;
	}

	if (!over_clear) {
		m_search.set_focused(false);
	}

	const Rows                current_rows = rows(current);
	const std::optional<Rect> fonts        = font_box(current, current_rows);

	if (fonts && font_search_rect(*fonts).contains(t_point)) {
		const Rect field = font_search_rect(*fonts);

		m_color_picker.close();
		m_font_query.set_focused(true);

		if (!m_font_query.value().empty() && controls::search_clear_rect(field).contains(t_point)) {
			m_font_query.set_value({});
		} else {
			m_font_query.on_pointer_down(m_fonts->secondary, controls::search_text_rect(field, K_SEARCH_INSET), t_point.x);
		}

		return true;
	}

	m_font_query.set_focused(false);

	if (m_rows_scroll.on_pointer_down(t_point, content_scroll(current, current_rows))) return true;
	if (fonts && m_font_scroll.on_pointer_down(t_point, font_scroll(*fonts))) return true;

	const Hit hit = hit_at(current, current_rows, t_point);

	if (hit.target == Target::SLIDER) {
		const auto slider = enum_at<SliderKind>(hit.index);
		m_slider_drags[slider].begin(t_point);
		apply_slider(slider, slider_fraction_at(current_rows, slider, t_point.x));
	}

	return true;
}

auto SettingsPanel::on_pointer_move(Vec2 t_point) -> bool
{
	if (!m_open) return false;
	if (!is_dragging() && !m_bounds.contains(t_point)) return false;

	const Layout current      = layout();
	const Rows   current_rows = rows(current);

	m_rows_scroll.on_pointer_move(t_point.y, content_scroll(current, current_rows));
	m_font_scroll.on_pointer_move(t_point.y, font_scroll(parts_of(current_rows, &Rows::font).block));

	m_color_picker.on_pointer_move(t_point);
	pull_picked_color();

	for (const SliderKind slider : each<SliderKind>()) {
		if (!m_slider_drags[slider].m_pressed) continue;

		m_slider_drags[slider].update(t_point);
		apply_slider(slider, slider_fraction_at(current_rows, slider, t_point.x));
	}

	if (m_search.m_selecting) {
		m_search.on_pointer_move(m_fonts->body, controls::search_text_rect(search_rect(current), K_SEARCH_INSET), t_point.x);
	}

	if (const std::optional<Rect> fonts = font_box(current, current_rows); fonts && m_font_query.m_selecting) {
		m_font_query.on_pointer_move(m_fonts->secondary, controls::search_text_rect(font_search_rect(*fonts), K_SEARCH_INSET), t_point.x);
	}

	return true;
}

auto SettingsPanel::on_pointer_up(Vec2 t_point) -> bool
{
	if (!std::exchange(m_pressed_inside, false)) return false;

	if (m_color_picker.on_pointer_up(t_point)) {
		pull_picked_color();
		return true;
	}

	const bool ended_drag = is_dragging();

	m_rows_scroll.on_pointer_up();
	m_font_scroll.on_pointer_up();
	m_search.on_pointer_up();
	m_font_query.on_pointer_up();

	for (Draggable& drag : m_slider_drags) {
		drag.end();
	}

	if (!ended_drag && m_open && !m_color_picker.contains(t_point)) {
		const Layout current      = layout();
		const Rows   current_rows = rows(current);

		handle_click(current_rows, hit_at(current, current_rows, t_point));
	}

	return true;
}

auto SettingsPanel::on_right_click(Vec2 t_point) -> bool
{
	if (!m_open || !m_bounds.contains(t_point)) return false;

	if (m_color_picker.contains(t_point)) {
		if (TextInput* field = m_color_picker.on_right_click(t_point)) {
			m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = field});
		}

		return true;
	}

	const Layout              current = layout();
	const Rect                search  = search_rect(current);
	const std::optional<Rect> fonts   = font_box(current, rows(current));

	if (search.contains(t_point)) {
		m_font_query.set_focused(false);
		m_search.set_focused(true);
		m_search.on_right_click(m_fonts->body, controls::search_text_rect(search, K_SEARCH_INSET), t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_search});
	} else if (fonts && font_search_rect(*fonts).contains(t_point)) {
		m_search.set_focused(false);
		m_font_query.set_focused(true);
		m_font_query.on_right_click(m_fonts->secondary, controls::search_text_rect(font_search_rect(*fonts), K_SEARCH_INSET), t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_font_query});
	}

	return true;
}

auto SettingsPanel::on_scroll(Vec2 t_point, float t_wheel_delta) -> bool
{
	if (!m_open || !m_bounds.contains(t_point)) return false;

	const Layout              current      = layout();
	const Rows                current_rows = rows(current);
	const std::optional<Rect> fonts        = font_box(current, current_rows);

	if (fonts && fonts->contains(t_point) && Scrollable::is_needed(font_scroll(*fonts))) {
		m_font_scroll.on_scroll(t_wheel_delta, font_scroll(*fonts));
		return true;
	}

	if (current.content.contains(t_point)) {
		m_rows_scroll.on_scroll(t_wheel_delta, content_scroll(current, current_rows));
	}

	return true;
}

auto SettingsPanel::on_key_down(os::Key t_key) -> bool
{
	if (!m_open) return false;

	if (m_color_picker.on_key_down(t_key)) {
		pull_picked_color();
	} else if (t_key == os::Key::ESCAPE && m_color_picker.m_open) {
		m_color_picker.close();
	} else if (t_key == os::Key::ESCAPE && m_font_query.m_focused && !m_font_query.value().empty()) {
		m_font_query.set_value({});
	} else if (t_key == os::Key::ESCAPE && m_font_query.m_focused) {
		m_font_query.set_focused(false);
	} else if (t_key == os::Key::ESCAPE && is_searching()) {
		clear_search();
	} else if (t_key == os::Key::ESCAPE && m_search.m_focused) {
		m_search.set_focused(false);
	} else if (t_key == os::Key::ESCAPE) {
		close();
	} else if (t_key == os::Key::TAB && os::modifiers().control) {
		const i32 direction = os::modifiers().shift ? -1 : 1;
		clear_search();
		select_section(stepped(m_section, direction));
	} else if (t_key == os::Key::F && os::modifiers().shortcut) {
		focus_search();
	} else if (m_font_query.m_focused) {
		m_font_query.on_key_down(t_key);
	} else if (m_search.m_focused) {
		m_search.on_key_down(t_key);
	}

	return true;
}

auto SettingsPanel::on_char(u32 t_character) -> bool
{
	if (!m_open) return false;

	if (m_color_picker.on_char(t_character)) {
		pull_picked_color();
		return true;
	}

	if (m_font_query.m_focused) {
		m_font_query.on_char(t_character);
		return true;
	}

	const bool printable = t_character >= K_FIRST_PRINTABLE && t_character != K_DELETE_CHARACTER;
	if (printable && !m_search.m_focused) {
		m_search.set_focused(true);
	}

	if (m_search.m_focused) {
		m_search.on_char(t_character);
	}

	return true;
}

auto SettingsPanel::cursor() const -> CursorKind
{
	if (!m_open) return CursorKind::ARROW;
	const bool selecting_text = m_search.m_selecting || m_font_query.m_selecting;
	if (is_dragging() && !selecting_text) return CursorKind::DRAG;
	if (selecting_text) return CursorKind::I_BEAM;

	if (m_color_picker.m_open) {
		const CursorKind picker = m_color_picker.cursor(m_mouse);
		if (picker != CursorKind::ARROW) return picker;
	}

	if (!m_bounds.contains(m_mouse)) return CursorKind::ARROW;
	if (m_hovered.target != Target::NONE) return CursorKind::HAND;

	const Layout current = layout();
	const Rect   search  = search_rect(current);
	if (search.contains(m_mouse)) return CursorKind::I_BEAM;

	const Rows                current_rows = rows(current);
	const std::optional<Rect> fonts        = font_box(current, current_rows);
	if (m_rows_scroll.is_over_track(m_mouse, content_scroll(current, current_rows))) return CursorKind::HAND;
	if (fonts && m_font_scroll.is_over_track(m_mouse, font_scroll(*fonts))) return CursorKind::HAND;
	if (fonts && font_search_rect(*fonts).contains(m_mouse)) return CursorKind::I_BEAM;

	return CursorKind::ARROW;
}

auto SettingsPanel::draw_nav(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const Font& small = m_fonts->secondary;
	const Font& title = m_fonts->display_strong;
	const Font& label = m_fonts->body;

	const Rect  back    = back_rect(t_layout);
	const bool  on_back = is_hovered(Hit{Target::BACK});
	const Color ink     = faded(on_back ? g_theme.text : g_theme.text_dim, t_alpha);
	const Rect  arrow{back.x + K_BACK_PADDING_X, snapped_to_pixel(back.center().y - K_BACK_ICON_SIZE * 0.5f), K_BACK_ICON_SIZE, K_BACK_ICON_SIZE};

	if (on_back) {
		t_draw_list->add_rounded_rect(back, rounded(K_RADIUS), faded(lift(K_LIFT_STRONG), t_alpha));
	}

	t_draw_list->add_image(arrow, m_assets->texture(Asset::ICON_ARROW_BACK), ink);
	draw_text(t_draw_list, small, Vec2{arrow.right() + K_BACK_ICON_GAP, small.centered_baseline(back)}, K_BACK_LABEL, ink);
	draw_text(t_draw_list, title, Vec2{nav_inner(t_layout).x, nav_title_top(t_layout) + title.ascent}, K_PAGE_TITLE, faded(g_theme.text, t_alpha));
	draw_search(t_draw_list, t_layout, t_alpha);

	const bool  searching = is_searching();
	const float height    = nav_item_height(t_layout);

	if (!searching) {
		const Rect first = section_rect(t_layout, SettingsSection::APPEARANCE);
		const Rect active{first.x, snapped_to_pixel(first.y + m_section_indicator * (height + K_NAV_ITEM_GAP)), first.w, height};
		t_draw_list->add_rounded_rect(active, rounded(K_RADIUS), faded(lift(K_LIFT_STRONG), t_alpha));
	}

	for (const SettingsSection section : each<SettingsSection>()) {
		const Rect  item    = section_rect(t_layout, section);
		const bool  active  = !searching && section == m_section;
		const bool  hovered = is_hovered(Hit{Target::SECTION, 0, enum_index(section)});
		const Color color   = faded(active || hovered ? g_theme.text : g_theme.text_dim, t_alpha);
		const Rect  icon{item.x + K_NAV_ITEM_PADDING, snapped_to_pixel(item.center().y - K_NAV_ICON_SIZE * 0.5f), K_NAV_ICON_SIZE, K_NAV_ICON_SIZE};
		const float text_x = icon.right() + K_NAV_ICON_GAP;

		if (hovered && !active) {
			t_draw_list->add_rounded_rect(item, rounded(K_RADIUS), faded(lift(K_LIFT), t_alpha));
		}

		t_draw_list->add_image(icon, m_assets->texture(K_SECTIONS[section].icon), color);
		draw_text_truncated(t_draw_list, label, Vec2{text_x, label.centered_baseline(item)}, K_SECTIONS[section].name, std::max(0.0f, item.right() - K_NAV_ITEM_PADDING - text_x), color);
	}

	if (!shows_nav_footer(t_layout)) return;

	const Font& caption = m_fonts->caption;
	const Rect  footer  = nav_footer(t_layout);
	const Rect  version{footer.x, footer.y, footer.w, caption.line_height()};
	const Rect  link    = update_link_rect(t_layout);
	const bool  on_link = is_hovered(Hit{Target::UPDATE_LINK});

	draw_text_truncated(t_draw_list, caption, Vec2{version.x, caption.centered_baseline(version)}, K_VERSION_LABEL, version.w, faded(g_theme.text_faint, t_alpha));
	draw_text_truncated(t_draw_list, caption, Vec2{link.x, caption.centered_baseline(link)}, K_UPDATE_LINK, link.w, faded(on_link ? g_theme.text : g_theme.text_dim, t_alpha));
}

auto SettingsPanel::draw_search(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const Rect  search = search_rect(t_layout);
	const Color accent = m_settings->accent;
	const float focus  = m_search.focus_amount();
	const Color edge   = mix_with_alpha(lift(K_HAIR), with_alpha(accent, to_alpha(K_FOCUS_RING_SHARE)), focus);

	controls::draw_focus_glow(t_draw_list, search, K_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha), focus);
	controls::draw_glass(t_draw_list, search, rounded(K_RADIUS), controls::GlassSurface::SOFT, t_alpha, false);
	t_draw_list->add_rounded_outline(search, rounded(K_RADIUS), 1.0f, faded(edge, t_alpha));
	controls::draw_search_contents(t_draw_list, m_fonts->body, search, K_SEARCH_INSET, &m_search, m_mouse, accent, t_alpha, controls::PlaceholderPlacement::LEADING);
}

auto SettingsPanel::draw_header(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect header = t_rows.header;
	if (!is_on_screen(t_layout, header)) return;

	const Font& title = m_fonts->display_strong;
	const Font& body  = m_fonts->body;

	char             title_buffer[32];
	char             blurb_buffer[160];
	std::string_view lines[K_MAX_BLURB_LINES];
	const u32        count = wrap_text(body, header_blurb(blurb_buffer), header.w, lines);

	draw_text_truncated(t_draw_list, title, Vec2{header.x, header.y + title.ascent}, header_title(title_buffer), header.w, faded(g_theme.text, t_alpha));

	Vec2 baseline{header.x, header.y + title.line_height() + K_BLURB_GAP + body.ascent};
	for (const std::string_view line : std::span{lines, count}) {
		draw_text(t_draw_list, body, baseline, line, faded(g_theme.text_dim, t_alpha));
		baseline.y += body.line_height();
	}
}

auto SettingsPanel::draw_hero(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Rect hero = t_rows.hero;
	if (!is_on_screen(t_layout, hero)) return;

	const Font& small = m_fonts->secondary;
	const float y     = hero.bottom() + K_HERO_CAPTION_GAP + small.ascent;
	const float left  = text_width(small, K_HERO_LEFT);
	const float right = text_width(small, K_HERO_RIGHT);
	const Color ink   = faded(g_theme.text_faint, t_alpha);

	controls::draw_panel_shadow(t_draw_list, hero, K_RADIUS_LARGE, m_open_amount);
	m_library_view->draw_sample(t_draw_list, hero, t_alpha);
	t_draw_list->add_rounded_outline(hero, rounded(K_RADIUS_LARGE), 1.0f, faded(lift(K_HAIR_STRONG), t_alpha));

	draw_text(t_draw_list, small, Vec2{hero.x, y}, K_HERO_LEFT, ink);

	if (left + K_ROW_GAP + right <= hero.w) {
		draw_text(t_draw_list, small, Vec2{hero.right() - right, y}, K_HERO_RIGHT, ink);
	}
}

auto SettingsPanel::draw_headings(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void
{
	const Font& font = m_fonts->caption_strong;
	const Font& link = m_fonts->caption;

	for (const Heading& heading : std::span{t_rows.headings, t_rows.heading_count}) {
		if (!is_on_screen(t_layout, heading.rect)) continue;

		char caps[32];
		draw_tracked_text(t_draw_list, font, Vec2{heading.rect.x, heading.rect.y + font.ascent}, uppercased(heading.title, caps), K_HEADING_TRACKING, faded(g_theme.text_faint, t_alpha));

		if (!heading.jump) continue;

		char        label[64];
		const Rect  target = jump_link_rect(heading);
		const Color accent = m_settings->accent;
		const Color color  = is_hovered(Hit{Target::JUMP, heading.first_row}) ? hovered(accent) : accent;

		draw_text(t_draw_list, link, Vec2{target.x, link.centered_baseline(target)}, jump_label(*heading.jump, label), faded(color, t_alpha));
	}
}

auto SettingsPanel::draw_highlighted(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, std::string_view t_text, float t_room, Color t_color, u8 t_alpha) const -> void
{
	std::string_view words[K_MAX_QUERY_WORDS];
	const u32        count = query_words(m_search.value(), words);
	const float      limit = t_baseline.x + t_room;
	const Color      mark  = faded(with_alpha(m_settings->accent, to_alpha(K_MARK_SHARE)), t_alpha);

	for (const std::string_view word : std::span{words, count}) {
		for (usize at = word_start(t_text, word, 0); at != std::string_view::npos; at = word_start(t_text, word, at + word.size())) {
			const float x = t_baseline.x + text_width(t_font, t_text.substr(0, at));
			if (x >= limit) break;

			const float width = std::min(text_width(t_font, t_text.substr(at, word.size())), limit - x);
			const Rect  under{x - K_MARK_PADDING, t_baseline.y - t_font.ascent, width + K_MARK_PADDING * 2.0f, t_font.ascent + t_font.descent};

			t_draw_list->add_rounded_rect(under, rounded(K_MARK_RADIUS), mark);
		}
	}

	draw_text_truncated(t_draw_list, t_font, t_baseline, t_text, t_room, faded(t_color, t_alpha));
}

auto SettingsPanel::draw_row_label(DrawList* t_draw_list, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void
{
	const Font& title     = t_spec.row == &Rows::about ? m_fonts->body_strong : m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const float room      = std::max(0.0f, t_parts.label_right - t_parts.label_x);

	char             buffer[96];
	std::string_view lines[K_MAX_DESCRIPTION_LINES];
	const u32        count  = description_lines(t_spec, room, buffer, lines);
	const float      height = title.line_height() + (count > 0 ? K_DESCRIPTION_GAP + static_cast<float>(count) * secondary.line_height() : 0.0f);
	const float      top    = snapped_to_pixel(t_parts.head.center().y - height * 0.5f);

	if (t_spec.row == &Rows::about) {
		const Rect logo{t_parts.head.x, snapped_to_pixel(t_parts.head.center().y - K_ABOUT_LOGO_SIZE * 0.5f), K_ABOUT_LOGO_SIZE, K_ABOUT_LOGO_SIZE};
		t_draw_list->add_image(logo, m_assets->texture(Asset::ICON_APP), faded(m_settings->accent, t_alpha));
	}

	draw_highlighted(t_draw_list, title, Vec2{t_parts.label_x, top + title.ascent}, t_spec.title, room, t_spec.sub ? g_theme.text_dim : g_theme.text, t_alpha);

	Vec2 baseline{t_parts.label_x, top + title.line_height() + K_DESCRIPTION_GAP + secondary.ascent};
	for (const std::string_view line : std::span{lines, count}) {
		draw_highlighted(t_draw_list, secondary, baseline, line, room, g_theme.text_faint, t_alpha);
		baseline.y += secondary.line_height();
	}
}

auto SettingsPanel::draw_segmented(DrawList* t_draw_list, Rect t_control, ChoiceKind t_choice, u8 t_alpha) const -> void
{
	const ChoiceSpec& spec   = K_CHOICES[t_choice];
	const u32         chosen = spec.chosen(m_settings);

	draw_segmented_marker(t_draw_list, t_control, t_choice, m_choice_shown[t_choice], t_alpha);

	for (const u32 option : std::views::iota(0u, static_cast<u32>(spec.labels.size()))) {
		const bool lit = option == chosen || is_hovered(Hit{Target::SEGMENT, enum_index(t_choice), option});
		draw_segment_label(t_draw_list, segment_rect(t_control, t_choice, option), spec.labels[option], lit, t_alpha);
	}
}

auto SettingsPanel::draw_segmented_marker(DrawList* t_draw_list, Rect t_control, ChoiceKind t_choice, float t_shown, u8 t_alpha) const -> void
{
	const auto  last  = static_cast<u32>(K_CHOICES[t_choice].labels.size() - 1);
	const float shown = std::clamp(t_shown, 0.0f, static_cast<float>(last));
	const auto  low   = static_cast<u32>(shown);
	const float blend = shown - static_cast<float>(low);
	const Rect  from  = segment_rect(t_control, t_choice, low);
	const Rect  to    = segment_rect(t_control, t_choice, std::min(low + 1, last));
	const Rect  marker{lerp(from.x, to.x, blend), from.y, lerp(from.w, to.w, blend), from.h};

	draw_field(t_draw_list, t_control, t_alpha);
	t_draw_list->add_shadow(marker, K_RADIUS - 1.0f, K_SEGMENT_SHADOW_BLUR, faded(with_alpha(g_theme.shadow, to_alpha(K_SEGMENT_SHADOW_SHARE)), t_alpha));
	t_draw_list->add_rounded_rect(marker, rounded(K_RADIUS - 1.0f), faded(g_theme.control_hover, t_alpha));
}

auto SettingsPanel::draw_segment_label(DrawList* t_draw_list, Rect t_segment, std::string_view t_label, bool t_lit, u8 t_alpha) const -> void
{
	const Font& font  = m_fonts->secondary;
	const float room  = std::max(0.0f, t_segment.w - K_SEGMENT_SQUEEZED_PAD * 2.0f);
	const float width = std::min(text_width(font, t_label), room);
	const Vec2  baseline{snapped_to_pixel(t_segment.center().x - width * 0.5f), font.centered_baseline(t_segment)};

	draw_text_truncated(t_draw_list, font, baseline, t_label, room, faded(t_lit ? g_theme.text : g_theme.text_dim, t_alpha));
}

auto SettingsPanel::draw_stepper(DrawList* t_draw_list, Rect t_stepper, Rect Rows::* t_row, u8 t_alpha) const -> void
{
	const u32   row      = row_index(t_row);
	const Rect  minus    = stepper_minus(t_stepper);
	const Rect  plus     = stepper_plus(t_stepper);
	const Vec2  down     = minus.center();
	const Vec2  up       = plus.center();
	const Color down_ink = faded(is_hovered(Hit{Target::STEP_DOWN, row}) ? g_theme.text : g_theme.text_dim, t_alpha);
	const Color up_ink   = faded(is_hovered(Hit{Target::STEP_UP, row}) ? g_theme.text : g_theme.text_dim, t_alpha);
	const float value    = t_row == &Rows::font_size ? m_font_size_shown : m_secondary_font_size_shown;

	draw_field(t_draw_list, t_stepper, t_alpha);
	t_draw_list->add_line(Vec2{down.x - K_STEPPER_GLYPH_HALF, down.y}, Vec2{down.x + K_STEPPER_GLYPH_HALF, down.y}, K_STEPPER_GLYPH_WIDTH, down_ink);
	t_draw_list->add_line(Vec2{up.x - K_STEPPER_GLYPH_HALF, up.y}, Vec2{up.x + K_STEPPER_GLYPH_HALF, up.y}, K_STEPPER_GLYPH_WIDTH, up_ink);
	t_draw_list->add_line(Vec2{up.x, up.y - K_STEPPER_GLYPH_HALF}, Vec2{up.x, up.y + K_STEPPER_GLYPH_HALF}, K_STEPPER_GLYPH_WIDTH, up_ink);

	char                   buffer[16];
	const std::string_view shown = format_into(buffer, "{} px", std::lround(value));
	draw_text_centered(t_draw_list, m_fonts->secondary, Rect{minus.right(), t_stepper.y, plus.x - minus.right(), t_stepper.h}, shown, faded(g_theme.text, t_alpha));
}

auto SettingsPanel::draw_page_button(DrawList* t_draw_list, const Rows& t_rows, PageButton t_button, u8 t_alpha) const -> void
{
	const ButtonSpec& spec = K_BUTTONS[t_button];

	controls::draw_tool_button(t_draw_list, m_fonts->secondary, button_rect(t_rows, t_button), m_assets->texture(spec.icon), spec.label, is_hovered(Hit{Target::BUTTON, enum_index(t_button)}), t_alpha);
}

auto SettingsPanel::draw_control(DrawList* t_draw_list, const Rows& t_rows, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void
{
	switch (t_spec.control) {
		using enum RowControl;

		case TOGGLE: {
			draw_switch(t_draw_list, t_parts.control, m_toggles_shown[*toggle_on(t_spec.row)], m_settings->accent, t_alpha);
			break;
		}

		case SLIDER: {
			const SliderKind slider = *slider_on(t_spec.row);
			const Font&      font   = m_fonts->secondary;
			const float      hover  = m_slider_hover[slider];

			char                   buffer[16];
			const std::string_view readout = slider_readout(slider, buffer);
			const Vec2             baseline{t_parts.control.right() - text_width(font, readout), font.centered_baseline(t_parts.control)};

			draw_slider_track(t_draw_list, slider_rect(t_rows, slider), slider_fraction(slider), hover, m_settings->accent, t_alpha);
			draw_text(t_draw_list, font, baseline, readout, faded(mix(g_theme.text_dim, g_theme.text, hover), t_alpha));
			break;
		}

		case CHOICE: {
			draw_segmented(t_draw_list, t_parts.control, *choice_on(t_spec.row), t_alpha);
			break;
		}

		case STEPPER: {
			draw_stepper(t_draw_list, t_parts.control, t_spec.row, t_alpha);
			break;
		}

		case BUTTON: {
			draw_page_button(t_draw_list, t_rows, *button_on(t_spec.row), t_alpha);
			break;
		}

		case NONE: {
			break;
		}
	}

	if (t_spec.row == &Rows::diagnostic_log) {
		draw_page_button(t_draw_list, t_rows, PageButton::OPEN_LOGS, t_alpha);
	}
}

auto SettingsPanel::draw_reset(DrawList* t_draw_list, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void
{
	const std::optional<ResettableSetting> reset = reset_on(t_spec.row);
	if (!reset) return;

	const bool hovered = is_hovered(Hit{Target::RESET, enum_index(*reset)});
	draw_reset_button(t_draw_list, m_assets->texture(Asset::ICON_RESET), t_parts.reset, m_reset_visible[*reset], m_reset_spin[*reset], hovered, t_alpha);
}

auto SettingsPanel::draw_theme_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	const Font& name = m_fonts->secondary;

	for (const ThemeKind kind : each<ThemeKind>()) {
		const u32    index   = enum_index(kind);
		const Theme& preset  = theme_preset(kind);
		const Rect   tile    = tile_rect(t_block, RowBlock::THEMES, index);
		const Rect   thumb   = tile_face(tile, RowBlock::THEMES);
		const float  lit     = m_tile_lit[TileGroup::THEMES][index];
		const bool   hovered = is_hovered(Hit{Target::THEME, 0, index});
		const float  card_w  = std::floor((thumb.w - K_THUMB_CARD_ROOM) * 0.5f);
		const float  card_h  = thumb.h - K_THUMB_CARD_TOP - K_THUMB_CARD_BOTTOM;
		const Rect   rail{thumb.x, thumb.y, K_THUMB_RAIL_WIDTH, thumb.h};
		const Rect   heading{thumb.x + K_THUMB_TITLE_AT.x, thumb.y + K_THUMB_TITLE_AT.y, std::floor(thumb.w * K_THUMB_TITLE_SHARE), K_THUMB_TITLE_HEIGHT};
		const Rect   accent{thumb.right() - K_THUMB_ACCENT_INSET - K_THUMB_ACCENT_SIZE.x, thumb.y + K_THUMB_ACCENT_INSET, K_THUMB_ACCENT_SIZE.x, K_THUMB_ACCENT_SIZE.y};
		const Rect   first{thumb.x + K_THUMB_CARD_LEFT, thumb.y + K_THUMB_CARD_TOP, card_w, card_h};
		const Rect   second{first.right() + K_THUMB_CARD_GAP, first.y, card_w, card_h};
		const Color  card = mix(preset.window, preset.popup, K_THUMB_CARD_MIX);
		const Color  edge = with_alpha(preset.text, to_alpha(K_THUMB_CARD_EDGE));

		t_draw_list->add_rounded_rect(thumb, rounded(K_RADIUS), faded(preset.window, t_alpha));
		t_draw_list->add_rounded_rect(rail, rounded(K_RADIUS, 0.0f, 0.0f, K_RADIUS), faded(mix(preset.window, preset.popup, K_THUMB_RAIL_MIX), t_alpha));
		t_draw_list->add_rounded_rect(heading, rounded(K_THUMB_DETAIL_ROUND), faded(with_alpha(preset.text, to_alpha(K_THUMB_TITLE_INK)), t_alpha));
		t_draw_list->add_rounded_rect(accent, rounded(K_THUMB_DETAIL_ROUND), faded(preset.default_accent, t_alpha));

		for (const Rect slot : {first, second}) {
			t_draw_list->add_rounded_rect(slot, rounded(K_THUMB_CARD_ROUND), faded(card, t_alpha));
			t_draw_list->add_rounded_outline(slot, rounded(K_THUMB_CARD_ROUND), 1.0f, faded(edge, t_alpha));
		}

		t_draw_list->add_rounded_outline(thumb, rounded(K_RADIUS), 1.0f, faded(with_alpha(preset.text, to_alpha(hovered ? K_HAIR_HOVER : K_HAIR_STRONG)), t_alpha));
		draw_selection_ring(t_draw_list, thumb, m_settings->accent, lit, t_alpha);

		const Vec2 baseline{tile.x, thumb.bottom() + K_TILE_NAME_GAP + name.ascent};
		draw_text_truncated(t_draw_list, name, baseline, K_THEME_LABELS[kind].name, tile.w, faded(mix(g_theme.text_dim, g_theme.text, lit), t_alpha));
	}
}

auto SettingsPanel::draw_accent_swatches(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	Color                    colors[K_MAX_ACCENTS];
	const u32                count  = accent_options(colors);
	const std::optional<u32> chosen = chosen_accent();
	const RoundnessScope     circles{K_CIRCLE_ROUNDNESS};
	const float              reach = K_SWATCH_RING_GAP + K_SWATCH_RING;

	const auto draw_ring = [&](Rect t_swatch, u32 t_index, bool t_hovered) {
		const Rect  ring  = t_swatch.inset(-reach);
		const float lit   = m_tile_lit[TileGroup::ACCENTS][t_index];
		const Color color = t_hovered ? mix(g_theme.text_faint, g_theme.text, lit) : g_theme.text;
		const u8    alpha = t_hovered ? t_alpha : scaled_alpha(t_alpha, lit);

		t_draw_list->add_rounded_outline(ring, rounded(ring.w * 0.5f), K_SWATCH_RING, faded(color, alpha));
	};

	for (const u32 index : std::views::iota(0u, count)) {
		const Rect swatch = accent_swatch(t_block, index);

		t_draw_list->add_rounded_rect(swatch, rounded(swatch.w * 0.5f), faded(colors[index], t_alpha));
		draw_ring(swatch, index, is_hovered(Hit{Target::ACCENT, 0, index}));
	}

	const Rect custom = accent_swatch(t_block, count);
	draw_rainbow_swatch(t_draw_list, custom, t_alpha);
	draw_ring(custom, count, is_hovered(Hit{Target::CUSTOM_ACCENT}));

	if (chosen != 0u) return;

	const Font& small = m_fonts->secondary;
	const float x     = custom.right() + K_SWATCH_GAP + K_SWATCH_LABEL_GAP;
	if (x + text_width(small, K_THEME_DEFAULT) > t_block.right()) return;

	draw_text(t_draw_list, small, Vec2{x, small.centered_baseline(custom)}, K_THEME_DEFAULT, faded(g_theme.text_faint, t_alpha));
}

auto SettingsPanel::draw_pattern_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	const Font& name = m_fonts->secondary;

	for (const BackgroundStyle style : each<BackgroundStyle>()) {
		const u32   index   = enum_index(style);
		const Rect  tile    = tile_rect(t_block, RowBlock::PATTERNS, index);
		const Rect  face    = tile_face(tile, RowBlock::PATTERNS);
		const float lit     = m_tile_lit[TileGroup::PATTERNS][index];
		const bool  hovered = is_hovered(Hit{Target::PATTERN, 0, index});

		t_draw_list->add_pattern_swatch(face, rounded(K_RADIUS), faded(g_theme.window, t_alpha), style);
		t_draw_list->add_rounded_outline(face, rounded(K_RADIUS), 1.0f, faded(lift(hovered ? K_HAIR_HOVER : K_HAIR_STRONG), t_alpha));
		draw_selection_ring(t_draw_list, face, m_settings->accent, lit, t_alpha);

		const Vec2 baseline{tile.x, face.bottom() + K_TILE_NAME_GAP + name.ascent};
		draw_text_truncated(t_draw_list, name, baseline, K_BACKGROUND_LABELS[style].name, tile.w, faded(mix(g_theme.text_dim, g_theme.text, lit), t_alpha));
	}
}

auto SettingsPanel::draw_banner_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	const Font& label = m_fonts->caption_strong;
	const Color white = faded(K_WHITE, t_alpha);

	for (const u32 index : std::views::iota(0u, m_library->game_count)) {
		const Game& game    = m_library->games[index];
		const Rect  face    = tile_face(tile_rect(t_block, RowBlock::BANNERS, index), RowBlock::BANNERS);
		const bool  hovered = is_hovered(Hit{Target::BANNER, 0, index}) || is_hovered(Hit{Target::BANNER_RESET, 0, index});
		const Rect  shade{face.x, face.y + face.h * K_BANNER_SHADE_START, face.w, face.h * (1.0f - K_BANNER_SHADE_START)};
		const Color dark  = faded(with_alpha(K_BLACK, to_alpha(K_BANNER_SHADE)), t_alpha);
		const Color clear = with_alpha(K_BLACK, 0);

		if (game.banner != nullptr) {
			const UvRect crop = cover_uv_from(face.w / face.h, game.banner->aspect(), game.banner_focus_y);
			t_draw_list->add_image(face, game.banner, white, rounded(K_RADIUS), crop);
		} else {
			t_draw_list->add_rounded_rect(face, rounded(K_RADIUS), faded(g_theme.control, t_alpha));
		}

		t_draw_list->add_gradient(shade, clear, clear, dark, dark);

		const Rect  line{face.x + K_BANNER_LABEL_INSET.x, face.bottom() - K_BANNER_LABEL_INSET.y - K_BANNER_ICON_SIZE, face.w - K_BANNER_LABEL_INSET.x * 2.0f, K_BANNER_ICON_SIZE};
		const float text_x = line.x + (game.icon != nullptr ? K_BANNER_ICON_SIZE + K_BANNER_ICON_GAP : 0.0f);

		if (game.icon != nullptr) {
			t_draw_list->add_image(Rect{line.x, line.y, K_BANNER_ICON_SIZE, K_BANNER_ICON_SIZE}, game.icon, white, rounded(K_BANNER_ICON_ROUND));
		}

		draw_text_truncated(t_draw_list, label, Vec2{text_x, label.centered_baseline(line)}, game.title, std::max(0.0f, line.right() - text_x), white);

		if (game.custom_banner) {
			const float badge_w = std::ceil(tracked_text_width(label, K_CUSTOM_BADGE, K_BADGE_TRACKING)) + K_BADGE_PADDING.x * 2.0f;
			const Rect  badge{face.x + K_BADGE_INSET, face.y + K_BADGE_INSET, badge_w, label.line_height() + K_BADGE_PADDING.y * 2.0f};
			const Color accent = m_settings->accent;

			t_draw_list->add_rounded_rect(badge, rounded(K_BANNER_ICON_ROUND), faded(accent, t_alpha));
			draw_tracked_text(t_draw_list, label, Vec2{badge.x + K_BADGE_PADDING.x, label.centered_baseline(badge)}, K_CUSTOM_BADGE, K_BADGE_TRACKING, faded(contrasting_text(accent), t_alpha));
		}

		t_draw_list->add_rounded_outline(face, rounded(K_RADIUS), 1.0f, faded(lift(hovered ? K_HAIR_HOVER : K_HAIR_STRONG), t_alpha));

		if (!hovered) continue;

		const BannerPills pills = banner_pills(face, game.custom_banner);
		const Color       pill  = faded(with_alpha(K_WHITE, to_alpha(K_BANNER_PILL_SHARE)), t_alpha);

		t_draw_list->add_rounded_rect(face, rounded(K_RADIUS), faded(with_alpha(K_BLACK, to_alpha(K_BANNER_VEIL)), t_alpha));
		t_draw_list->add_rounded_rect(pills.replace, rounded(K_RADIUS), pill);
		draw_text_centered(t_draw_list, label, pills.replace, K_REPLACE_LABEL, white);

		if (game.custom_banner) {
			t_draw_list->add_rounded_rect(pills.restore, rounded(K_RADIUS), pill);
			draw_text_centered(t_draw_list, label, pills.restore, K_RESTORE_LABEL, white);
		}
	}
}

auto SettingsPanel::draw_font_box(DrawList* t_draw_list, Rect t_box, u8 t_alpha) -> void
{
	const Font& small  = m_fonts->secondary;
	const Color accent = m_settings->accent;
	const float focus  = m_font_query.focus_amount();
	const Rect  search = font_search_rect(t_box);
	const Rect  list   = font_list_rect(t_box);

	controls::draw_focus_glow(t_draw_list, t_box, K_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha), focus);
	t_draw_list->add_rounded_rect(t_box, rounded(K_RADIUS), faded(g_theme.field, t_alpha));
	t_draw_list->add_rounded_outline(t_box, rounded(K_RADIUS), 1.0f, faded(mix_with_alpha(lift(K_HAIR), with_alpha(accent, to_alpha(K_FOCUS_RING_SHARE)), focus), t_alpha));
	t_draw_list->add_rect(Rect{t_box.x + 1.0f, search.bottom(), t_box.w - 2.0f, 1.0f}, faded(lift(K_HAIR), t_alpha));
	controls::draw_search_contents(t_draw_list, small, search, K_SEARCH_INSET, &m_font_query, m_mouse, accent, t_alpha, controls::PlaceholderPlacement::LEADING);

	if (m_installed_fonts.names.empty()) {
		draw_text_centered(t_draw_list, small, list, m_font_scan.valid() ? K_FINDING_FONTS : K_NO_FONTS, faded(g_theme.text_faint, t_alpha));
		return;
	}

	if (m_font_matches.empty()) {
		draw_text_centered(t_draw_list, small, list, K_NO_FONT_MATCHES, faded(g_theme.text_faint, t_alpha));
		return;
	}

	reveal_chosen_font(t_box);

	const ScrollGeometry     geometry = font_scroll(t_box);
	const std::optional<u32> chosen   = m_installed_fonts.index_of_file(m_settings->font_name);
	const auto               count    = static_cast<u32>(m_font_matches.size());
	const auto               first    = static_cast<u32>(m_font_scroll.offset() / K_FONT_ITEM_HEIGHT);
	const auto               shown    = static_cast<u32>(std::ceil(list.h / K_FONT_ITEM_HEIGHT)) + 1;

	t_draw_list->push_clip(list);

	for (const u32 position : std::views::iota(first, std::min(count, first + shown))) {
		const u32   index   = m_font_matches[position];
		const Rect  item    = font_item_rect(t_box, position);
		const bool  on      = chosen == index;
		const bool  hovered = is_hovered(Hit{Target::FONT, 0, index});
		const Font* face    = font_sample(index);
		const Font& font    = face != nullptr ? *face : m_fonts->body;
		const float check   = on ? K_FONT_CHECK_SIZE + K_FONT_ITEM_PADDING : 0.0f;
		const Vec2  baseline{item.x + K_FONT_ITEM_PADDING, font.centered_baseline(item)};

		if (on || hovered) {
			t_draw_list->add_rounded_rect(item, rounded(K_RADIUS - 1.0f), faded(lift(on ? K_LIFT_STRONG : K_LIFT), t_alpha));
		}

		draw_text_truncated(t_draw_list, font, baseline, m_installed_fonts.names[index], std::max(0.0f, item.w - K_FONT_ITEM_PADDING * 2.0f - check), faded(on || hovered ? g_theme.text : g_theme.text_dim, t_alpha));

		if (on) {
			const Rect mark{item.right() - K_FONT_ITEM_PADDING - K_FONT_CHECK_SIZE, snapped_to_pixel(item.center().y - K_FONT_CHECK_SIZE * 0.5f), K_FONT_CHECK_SIZE, K_FONT_CHECK_SIZE};
			controls::draw_check(t_draw_list, m_assets, mark, faded(g_theme.text, t_alpha));
		}
	}

	t_draw_list->pop_clip();
	m_font_scroll.draw(t_draw_list, geometry, m_mouse, t_alpha);
}

auto SettingsPanel::draw_caret_block(DrawList* t_draw_list, const Rows& t_rows, u8 t_alpha) -> void
{
	const Rect  field  = caret_field_rect(t_rows);
	const Color accent = m_settings->accent;

	draw_segmented(t_draw_list, segmented_rect(t_rows, ChoiceKind::CARET_STYLE), ChoiceKind::CARET_STYLE, t_alpha);

	controls::draw_focus_glow(t_draw_list, field, K_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha), m_caret_sample.focus_amount());
	t_draw_list->add_rounded_rect(field, rounded(K_RADIUS), faded(g_theme.field, t_alpha));
	t_draw_list->add_rounded_outline(field, rounded(K_RADIUS), 1.0f, faded(with_alpha(accent, to_alpha(K_FOCUS_RING_SHARE)), t_alpha));
	m_caret_sample.draw(t_draw_list, m_fonts->body, field, faded(g_theme.text, t_alpha), faded(accent, t_alpha));
}

auto SettingsPanel::draw_glass_demo(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	const Game* game = demo_game();

	t_draw_list->add_rounded_rect(t_block, rounded(K_RADIUS_LARGE), faded(g_theme.window, t_alpha));

	if (game != nullptr) {
		m_library_view->draw_art(t_draw_list, *game, t_block, static_cast<float>(t_alpha) / 255.0f);
	}

	t_draw_list->add_rounded_outline(t_block, rounded(K_RADIUS_LARGE), 1.0f, faded(lift(K_HAIR), t_alpha));

	const Rect  pane  = on_pixels(t_block.centered(std::floor(t_block.w * K_GLASS_PANE_SHARE), K_GLASS_PANE_HEIGHT));
	const Font& title = m_fonts->body_strong;
	const Font& state = m_fonts->secondary;
	const float lines = title.line_height() + state.line_height();
	const float top   = snapped_to_pixel(pane.center().y - lines * 0.5f);

	controls::draw_glass(t_draw_list, pane, rounded(K_RADIUS), controls::GlassSurface::CARD, t_alpha, false);
	t_draw_list->add_rounded_outline(pane, rounded(K_RADIUS), 1.0f, faded(lift(K_HAIR), t_alpha));

	const std::string_view status = m_settings->glass ? "on" : "off";
	draw_text(t_draw_list, title, Vec2{snapped_to_pixel(pane.center().x - text_width(title, K_GLASS_DEMO_TITLE) * 0.5f), top + title.ascent}, K_GLASS_DEMO_TITLE, faded(g_theme.text, t_alpha));
	draw_text(t_draw_list, state, Vec2{snapped_to_pixel(pane.center().x - text_width(state, status) * 0.5f), top + title.line_height() + state.ascent}, status, faded(g_theme.text_dim, t_alpha));
}

auto SettingsPanel::draw_motion_demo(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void
{
	const ChoiceKind  choice    = ChoiceKind::CARET_STYLE;
	const ChoiceSpec& spec      = K_CHOICES[choice];
	const float       segments  = segmented_width(choice);
	const float       room      = t_block.w - K_MOTION_DEMO_INSET * 2.0f - segments - K_SWITCH_SIZE.x - K_MOTION_DEMO_GAP * 2.0f;
	const float       slider    = std::clamp(room, 0.0f, K_MOTION_DEMO_SLIDER_WIDTH);
	const float       width     = segments + K_MOTION_DEMO_GAP + K_SWITCH_SIZE.x + (slider > 0.0f ? K_MOTION_DEMO_GAP + slider : 0.0f);
	const float       middle    = t_block.center().y;
	const Rect        segmented = on_pixels(Rect{t_block.center().x - width * 0.5f, middle - K_SEGMENTED_HEIGHT * 0.5f, segments, K_SEGMENTED_HEIGHT});
	const Rect        toggle    = on_pixels(Rect{segmented.right() + K_MOTION_DEMO_GAP, middle - K_SWITCH_SIZE.y * 0.5f, K_SWITCH_SIZE.x, K_SWITCH_SIZE.y});
	const Rect        track     = on_pixels(Rect{toggle.right() + K_MOTION_DEMO_GAP, middle - K_SLIDER_HEIGHT * 0.5f, slider, K_SLIDER_HEIGHT});
	const auto        lit       = static_cast<u32>(std::lround(m_motion_segment));

	t_draw_list->add_rounded_rect(t_block, rounded(K_RADIUS_LARGE), faded(g_theme.window, t_alpha));
	t_draw_list->add_rounded_outline(t_block, rounded(K_RADIUS_LARGE), 1.0f, faded(lift(K_HAIR), t_alpha));
	draw_segmented_marker(t_draw_list, segmented, choice, m_motion_segment, t_alpha);

	for (const u32 option : std::views::iota(0u, static_cast<u32>(spec.labels.size()))) {
		draw_segment_label(t_draw_list, segment_rect(segmented, choice, option), spec.labels[option], option == lit, t_alpha);
	}

	draw_switch(t_draw_list, toggle, m_motion_switch, m_settings->accent, t_alpha);

	if (slider > 0.0f) {
		draw_slider_track(t_draw_list, track, m_motion_value, 0.0f, m_settings->accent, t_alpha);
	}
}

auto SettingsPanel::draw_rank_tiles(DrawList* t_draw_list, Rect t_block, RowBlock t_kind, u8 t_alpha) const -> void
{
	const bool                              emblems = t_kind == RowBlock::RANK_EMBLEMS;
	const ChoiceKind                        choice  = emblems ? ChoiceKind::RANK_EMBLEM : ChoiceKind::RANK_BORDER;
	const TileGroup                         group   = emblems ? TileGroup::RANK_EMBLEMS : TileGroup::RANK_BORDERS;
	const ChoiceSpec&                       spec    = K_CHOICES[choice];
	const std::span<const std::string_view> notes   = emblems ? std::span<const std::string_view>{K_RANK_EMBLEM_NOTES} : std::span<const std::string_view>{K_RANK_BORDER_NOTES};
	const Font&                             name    = m_fonts->secondary;
	const Font&                             note    = m_fonts->caption;

	for (const u32 option : std::views::iota(0u, static_cast<u32>(spec.labels.size()))) {
		const Rect  tile    = tile_rect(t_block, t_kind, option);
		const Rect  face    = tile_face(tile, t_kind);
		const float lit     = m_tile_lit[group][option];
		const bool  hovered = is_hovered(Hit{Target::SEGMENT, enum_index(choice), option});

		controls::draw_glass(t_draw_list, face, rounded(K_RADIUS), controls::GlassSurface::CARD, t_alpha, false);
		t_draw_list->add_rounded_outline(face, rounded(K_RADIUS), 1.0f, faded(lift(hovered ? K_HAIR_HOVER : K_HAIR_STRONG), t_alpha));
		draw_selection_ring(t_draw_list, face, m_settings->accent, lit, t_alpha);

		if (emblems) {
			account_badges::set_rank_emblem(enum_at<RankEmblem>(option));
			account_badges::draw_rank_image(t_draw_list, m_assets, on_pixels(face.centered(K_RANK_EMBLEM_SIZE, K_RANK_EMBLEM_SIZE)), account_badges::emblem_image(RankedGame::LEAGUE, K_SAMPLE_EMBLEM_RANK), t_alpha);
		} else {
			account_badges::set_rank_border(enum_at<RankBorder>(option));

			const account_badges::FrameReach reach  = account_badges::frame_reach(border_sample(), RankedGame::LEAGUE, K_RANK_AVATAR_SIZE);
			const Vec2                       center = {face.center().x, face.center().y + (reach.up - reach.down) * 0.5f};
			const Rect                       avatar = circle_at(center, K_RANK_AVATAR_SIZE * 0.5f);

			account_badges::draw_framed_avatar(t_draw_list, m_assets, m_fonts->caption, on_pixels(avatar), border_sample(), RankedGame::LEAGUE, g_theme.popup, t_alpha);
		}

		const Vec2 name_at{tile.x, face.bottom() + K_TILE_NAME_GAP + name.ascent};
		const Vec2 note_at{tile.x, face.bottom() + K_TILE_NAME_GAP + name.line_height() + K_TILE_NOTE_GAP + note.ascent};

		draw_text_truncated(t_draw_list, name, name_at, spec.labels[option], tile.w, faded(mix(g_theme.text_dim, g_theme.text, lit), t_alpha));
		draw_text_truncated(t_draw_list, note, note_at, notes[option], tile.w, faded(g_theme.text_faint, t_alpha));
	}

	account_badges::set_rank_emblem(m_settings->rank_emblem);
	account_badges::set_rank_border(m_settings->rank_border);
}

auto SettingsPanel::draw_riot_client_block(DrawList* t_draw_list, const Rows& t_rows, Rect t_block, u8 t_alpha) const -> void
{
	const Font&            small  = m_fonts->secondary;
	const Rect             browse = button_rect(t_rows, PageButton::BROWSE_RIOT_CLIENT);
	const bool             found  = m_settings->riot_client_path[0] != '\0';
	const std::string_view path   = found ? std::string_view{m_settings->riot_client_path} : K_NO_RIOT_CLIENT;

	draw_left_truncated(t_draw_list, small, Vec2{t_block.x, small.centered_baseline(t_block)}, path, std::max(0.0f, browse.x - K_RIOT_PATH_GAP - t_block.x), faded(g_theme.text_faint, t_alpha));
	draw_page_button(t_draw_list, t_rows, PageButton::BROWSE_RIOT_CLIENT, t_alpha);
}

auto SettingsPanel::draw_block(DrawList* t_draw_list, const Rows& t_rows, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) -> void
{
	const Rect block = t_parts.block;

	switch (t_spec.block) {
		using enum RowBlock;

		case THEMES: {
			draw_theme_tiles(t_draw_list, block, t_alpha);
			break;
		}

		case ACCENTS: {
			draw_accent_swatches(t_draw_list, block, t_alpha);
			break;
		}

		case PATTERNS: {
			draw_pattern_tiles(t_draw_list, block, t_alpha);
			break;
		}

		case BANNERS: {
			draw_banner_tiles(t_draw_list, block, t_alpha);
			break;
		}

		case FONTS: {
			draw_font_box(t_draw_list, block, t_alpha);
			break;
		}

		case CARET: {
			draw_caret_block(t_draw_list, t_rows, t_alpha);
			break;
		}

		case GLASS_DEMO: {
			draw_glass_demo(t_draw_list, block, t_alpha);
			break;
		}

		case MOTION_DEMO: {
			draw_motion_demo(t_draw_list, block, t_alpha);
			break;
		}

		case RANK_EMBLEMS:
		case RANK_BORDERS: {
			draw_rank_tiles(t_draw_list, block, t_spec.block, t_alpha);
			break;
		}

		case AUTO_LOCK: {
			draw_segmented(t_draw_list, segmented_rect(t_rows, ChoiceKind::AUTO_LOCK), ChoiceKind::AUTO_LOCK, t_alpha);
			break;
		}

		case RIOT_CLIENT: {
			draw_riot_client_block(t_draw_list, t_rows, block, t_alpha);
			break;
		}

		case NONE: {
			break;
		}
	}
}

auto SettingsPanel::draw_rows(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) -> void
{
	const bool                     searching = is_searching();
	std::optional<SettingsSection> section;
	std::string_view               group;

	for (const u32 index : std::views::iota(0u, row_count())) {
		const RowSpec& spec = K_ROW_SPECS[index];
		const Rect     row  = t_rows.*spec.row;
		if (row.h <= 0.0f) continue;

		const bool joined = section == spec.section && (searching || group == spec.group);
		section           = spec.section;
		group             = spec.group;

		if (!is_on_screen(t_layout, row)) continue;

		const float    reveal = m_row_reveal[index];
		const u8       alpha  = scaled_alpha(t_alpha, reveal * reveal);
		const RowParts parts  = row_parts(spec, row);

		if (joined) {
			t_draw_list->add_rect(Rect{row.x, row.y, row.w, 1.0f}, faded(lift(K_HAIR), alpha));
		}

		if (m_flash_row == index && m_flash > 0.0f) {
			const float amount = std::min(1.0f, m_flash / (1.0f - K_FLASH_HOLD));
			const Rect  glow{row.x - K_FLASH_REACH, row.y + K_FLASH_INSET, row.w + K_FLASH_REACH * 2.0f, row.h - K_FLASH_INSET * 2.0f};
			t_draw_list->add_rounded_rect(glow, rounded(K_RADIUS), faded(with_alpha(m_settings->accent, to_alpha(K_FLASH_SHARE * amount)), alpha));
		}

		t_draw_list->push_clip(Rect{row.x - K_FLASH_REACH, row.y, row.w + K_FLASH_REACH * 2.0f, row.h});

		if (spec.sub) {
			const Rect line{row.x + K_SUB_LINE_X, row.y + K_SUB_LINE_INSET, 1.0f, std::max(0.0f, parts.head.h - K_SUB_LINE_INSET * 2.0f)};
			t_draw_list->add_rect(line, faded(lift(K_HAIR_STRONG), alpha));
		}

		draw_row_label(t_draw_list, spec, parts, alpha);
		draw_reset(t_draw_list, spec, parts, alpha);
		draw_control(t_draw_list, t_rows, spec, parts, alpha);
		draw_block(t_draw_list, t_rows, spec, parts, alpha);

		t_draw_list->pop_clip();
	}
}

auto SettingsPanel::draw(DrawList* t_draw_list) -> void
{
	PULSAR_PROFILE_SCOPE("SettingsPanel.Draw");

	if (m_open_amount <= K_HIDDEN_AMOUNT) return;

	const u8     alpha        = to_alpha(m_open_amount);
	const Layout current      = layout();
	const Rows   current_rows = rows(current);

	t_draw_list->push_clip(current.page);
	draw_nav(t_draw_list, current, alpha);

	t_draw_list->push_clip(current.content);
	draw_header(t_draw_list, current, current_rows, alpha);
	draw_hero(t_draw_list, current, current_rows, alpha);
	draw_headings(t_draw_list, current, current_rows, alpha);
	draw_rows(t_draw_list, current, current_rows, alpha);
	t_draw_list->pop_clip();

	m_rows_scroll.draw(t_draw_list, content_scroll(current, current_rows), m_mouse, alpha);

	if (is_on_screen(current, current_rows.accent)) {
		m_color_picker.draw(t_draw_list, m_mouse);
	}

	t_draw_list->pop_clip();
	m_tooltip.draw(t_draw_list, m_fonts, current.page, alpha);
}
