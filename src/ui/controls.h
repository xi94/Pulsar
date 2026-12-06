#pragma once

#include <string_view>

#include "core/enum_array.h"
#include "core/types.h"

struct Account;
class Assets;
class DrawList;
struct Font;
class Texture;
class TextInput;

namespace controls {

// Popups keep the corners they have at 40% whatever the Corner roundness setting says, because rounder ones look toy-like. Buttons and fields inside them still follow the setting.
constexpr float K_POPUP_ROUNDNESS = 0.4f;

enum class ButtonStyle : u8 {
	NEUTRAL,
	ACCENT,
	DANGER,
	GHOST,
	DANGER_CONFIRM,
};

enum class PlaceholderPlacement : u8 {
	CENTERED,
	LEADING,
};

// Each kind of glass surface blurs and tints by its own amount, and the Glass settings move them all together. Small surfaces over text stay light, account cards and the account table let the most game art through, menus and panels blur more so they read as one pane, the account popup's large sheet is the most opaque so a long list stays readable, and the window behind a modal blurs most.
enum class GlassSurface : u8 {
	SOFT,
	CARD,
	MENU,
	PANEL,
	SHEET,
	BACKDROP,
	COUNT,
};

[[nodiscard]] auto confirm_red() -> Color;
[[nodiscard]] auto caution_color() -> Color;
[[nodiscard]] auto contrasting_theme_text(Color t_background) -> Color;

enum class NoticeKind : u8 {
	CAPS_LOCK,
	ALERT,
};

auto draw_x(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void;
auto draw_check(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, Color t_color) -> void;
auto draw_chevron(DrawList* t_draw_list, Rect t_rect, bool t_points_up, Color t_color) -> void;
auto draw_lock(DrawList* t_draw_list, Rect t_rect, Color t_color, Color t_backdrop, bool t_open = false) -> void;

[[nodiscard]] auto keycap_width(const Font& t_font, std::string_view t_label) -> float;
[[nodiscard]] auto keycap_height(const Font& t_font) -> float;
auto draw_keycap_frame(DrawList* t_draw_list, Rect t_cap, Color t_backdrop, u8 t_alpha) -> void;
auto draw_keycap(DrawList* t_draw_list, const Font& t_font, Rect t_cap, std::string_view t_label, Color t_backdrop, u8 t_alpha) -> void;
[[nodiscard]] auto arrow_keys_width(float t_cap) -> float;
auto draw_arrow_keys(DrawList* t_draw_list, Vec2 t_top_left, float t_cap, u8 t_alpha) -> float;
auto draw_mouse_keycap(DrawList* t_draw_list, Rect t_cap, Color t_backdrop, u8 t_alpha) -> void;
[[nodiscard]] auto keycap_label_color() -> Color;
[[nodiscard]] auto shortcut_width(const Font& t_font, std::string_view t_combo) -> float;
auto draw_shortcut(DrawList* t_draw_list, const Font& t_font, Vec2 t_right_center, std::string_view t_combo, Color t_backdrop, u8 t_alpha) -> void;
auto draw_magnifier(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void;
auto draw_caps_lock(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void;
auto draw_alert(DrawList* t_draw_list, Rect t_rect, Color t_color) -> void;
[[nodiscard]] auto notice_width(const Font& t_font, std::string_view t_text) -> float;
auto draw_notice(DrawList* t_draw_list, const Font& t_font, Vec2 t_top_left, NoticeKind t_kind, std::string_view t_text, Color t_color) -> void;
auto draw_eye(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, bool t_revealed, Color t_color) -> void;
auto draw_favorite(DrawList* t_draw_list, const Assets* t_assets, Rect t_rect, bool t_filled, Color t_color) -> void;

auto draw_lift(DrawList* t_draw_list, Rect t_rect, float t_radius, Color t_glow, u8 t_alpha) -> void;
auto draw_circular_hover(DrawList* t_draw_list, Rect t_rect, Color t_glow, Color t_fill, u8 t_alpha) -> void;
auto draw_panel_shadow(DrawList* t_draw_list, Rect t_panel, float t_radius, float t_amount) -> void;
auto draw_popup_shadow(DrawList* t_draw_list, Rect t_popup, float t_radius, float t_amount) -> void;

auto set_glass(bool t_supported, bool t_enabled, float t_tint, float t_blur) -> void;
[[nodiscard]] auto glass_highlight(float t_amount = 1.0f) -> Color;
// Panels over the whole window blur it as well as dimming it, so they need less of the usual scrim.
auto draw_popup_backdrop(DrawList* t_draw_list, Rect t_rect, float t_amount) -> void;
auto draw_glass(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha, bool t_framed = true) -> void;
auto draw_glass_blur(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha) -> void;
auto draw_glass_tint(DrawList* t_draw_list, Rect t_rect, CornerRadii t_radii, GlassSurface t_surface, u8 t_alpha) -> void;
auto draw_glass_control(DrawList* t_draw_list, Rect t_rect, float t_radius, bool t_lit, u8 t_alpha) -> void;
[[nodiscard]] auto tool_button_width(const Font& t_font, std::string_view t_label) -> float;
auto draw_tool_button(DrawList* t_draw_list, const Font& t_font, Rect t_button, const Texture* t_icon, std::string_view t_label, bool t_lit, u8 t_alpha) -> void;
constexpr std::string_view K_UPDATE_RANKS_LABEL   = "Update ranks";
constexpr std::string_view K_UPDATING_RANKS_LABEL = "Updating ranks\xE2\x80\xA6";

enum class SyncPillSurface : u8 {
	OUTLINED,
	GLASS,
};

struct SyncPill {
	std::string_view resting_label;
	SyncPillSurface  surface;
	bool             hovered;
	bool             busy;
	float            turn;
};

struct SyncSpin {
	float turn = 0.0f;

	auto update(bool t_busy, float t_delta_seconds) -> void;
};

[[nodiscard]] auto sync_pill_label(i64 t_updated_at, char (&t_buffer)[48]) -> std::string_view;
[[nodiscard]] auto sync_pill_width(const Font& t_font, std::string_view t_resting_label) -> float;
auto draw_sync_pill(DrawList* t_draw_list, const Assets* t_assets, const Font& t_font, Rect t_pill, const SyncPill& t_state, Color t_accent, u8 t_alpha) -> void;

auto draw_field(DrawList* t_draw_list, Rect t_rect, float t_radius, Color t_border, Color t_fill, u8 t_alpha) -> void;
auto draw_circular_countdown(DrawList* t_draw_list, Rect t_circle, float t_remaining, Color t_color) -> void;

[[nodiscard]] auto search_text_rect(Rect t_search, float t_inset) -> Rect;
[[nodiscard]] auto search_clear_rect(Rect t_search) -> Rect;
auto draw_search_field(DrawList* t_draw_list, const Font& t_font, Rect t_search, float t_inset, TextInput* t_input, Vec2 t_mouse, Color t_accent, u8 t_alpha) -> void;
auto draw_search_contents(DrawList* t_draw_list, const Font& t_font, Rect t_search, float t_inset, TextInput* t_input, Vec2 t_mouse, Color t_accent, u8 t_alpha, PlaceholderPlacement t_placement = PlaceholderPlacement::CENTERED) -> void;
auto draw_button(DrawList* t_draw_list, const Font& t_font, Rect t_rect, std::string_view t_label, ButtonStyle t_style, Color t_accent, bool t_enabled, bool t_hovered, u8 t_alpha) -> void;

auto draw_marquee(DrawList* t_draw_list, Rect t_box, Color t_accent, u8 t_alpha) -> void;
auto draw_empty_message(DrawList* t_draw_list, const Font& t_title_font, const Font& t_hint_font, Rect t_area, std::string_view t_title, std::string_view t_hint, u8 t_alpha) -> void;

[[nodiscard]] auto region_chip_width(const Font& t_font, std::string_view t_region) -> float;
auto draw_region_chip(DrawList* t_draw_list, const Font& t_font, float t_x, float t_center_y, std::string_view t_region, u8 t_alpha) -> void;
auto draw_account_details(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, u32 t_game, u8 t_alpha) -> void;

}
