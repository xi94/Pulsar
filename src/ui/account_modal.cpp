#include "ui/account_modal.h"

#include <algorithm>
#include <cmath>
#include <ctime>
#include <numbers>
#include <ranges>
#include <span>
#include <utility>

#include "core/animation.h"
#include "core/profiler.h"
#include "core/regions.h"
#include "core/settings.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "os/window.h"
#include "ui/account_badges.h"
#include "ui/controls.h"
#include "ui/login_session.h"
#include "ui/login_steps.h"
#include "ui/text.h"
#include "ui/theme.h"
#include "ui/toasts.h"
#include "ui/window_layout.h"

namespace {
constexpr float K_OPEN_EASE_RATE = 14.0f;

constexpr float K_PANEL_WIDTH_FRACTION  = 0.78f;
constexpr float K_PANEL_HEIGHT_FRACTION = 0.74f;
constexpr Vec2  K_PANEL_MAX_SIZE{680.0f, 540.0f};
constexpr Vec2  K_PANEL_MIN_SIZE{520.0f, 380.0f};
constexpr float K_REFERENCE_BODY_PIXEL_HEIGHT = 24.0f;
constexpr float K_PANEL_MARGIN                = 48.0f;
constexpr float K_PANEL_CLOSED_SCALE          = 0.96f;
constexpr float K_PANEL_BORDER                = 1.5f;
constexpr float K_EXACT_ROUNDNESS             = 1.0f;
constexpr float K_PANEL_RADIUS                = 6.0f;

struct HeaderShape {
	float height;
	float icon_size;
	float icon_radius;
	float bottom_inset;
};

constexpr HeaderShape K_HEADER{116.0f, 38.0f, 10.0f, 14.0f};
constexpr HeaderShape K_LOGIN_HEADER{72.0f, 30.0f, 8.0f, 10.0f};

constexpr float K_HEADER_INSET            = 20.0f;
constexpr float K_HEADER_ICON_GAP         = 12.0f;
constexpr float K_HEADER_LINE_GAP         = 1.0f;
constexpr float K_FADE_START_SHARE        = 0.1f;
constexpr float K_SIDE_FADE_SHARE         = 0.6f;
constexpr u8    K_SIDE_FADE_ALPHA         = 140;
constexpr float K_TOOLS_INSET             = 16.0f;
constexpr float K_CLOSE_SIZE              = 28.0f;
constexpr float K_CLOSE_INSET             = 12.0f;
constexpr float K_CLOSE_ICON_SIZE         = 14.0f;
constexpr float K_INTERACTIVE_OPEN_AMOUNT = 0.5f;

constexpr float            K_TITLE_GAP              = 16.0f;
constexpr float            K_CONTROL_HEIGHT         = 30.0f;
constexpr float            K_CONTROL_GAP            = 8.0f;
constexpr std::string_view K_ADD_LABEL              = "Add account";
constexpr std::string_view K_BACK_LABEL             = "Back";
constexpr float            K_SEARCH_MAX_WIDTH       = 168.0f;
constexpr float            K_SEARCH_MIN_WIDTH       = 90.0f;
constexpr float            K_SEARCH_INSET           = 10.0f;
constexpr u32              K_SEARCH_MAX_LENGTH      = 64;
constexpr float            K_SCROLLED_LINE_DISTANCE = 12.0f;
constexpr std::string_view K_LOGIN_LABEL            = "Login";
constexpr float            K_LOGIN_PADDING_X        = 12.0f;
constexpr float            K_SHADOW_REACH           = 48.0f;
constexpr float            K_CONTENT_PADDING        = 20.0f;

constexpr float K_LIST_MARGIN_X       = 10.0f;
constexpr float K_LIST_TOP_PADDING    = 6.0f;
constexpr float K_LIST_END_PADDING    = 8.0f;
constexpr float K_ROW_PADDING_X       = 16.0f;
constexpr float K_ROW_PADDING_Y       = 10.0f;
constexpr float K_ROW_LINE_GAP        = 3.0f;
constexpr float K_ROW_COLUMN_GAP      = 16.0f;
constexpr float K_REGION_COLUMN_WIDTH = 44.0f;
constexpr float K_AVATAR_SIZE         = 40.0f;
constexpr float K_AVATAR_GAP          = 12.0f;
constexpr float K_ROW_ICON_INSET      = 5.0f;
constexpr float K_ROW_RADIUS          = 3.0f;
constexpr float K_SCROLLBAR_MARGIN    = 4.0f;
constexpr float K_ROW_HOVER_SHARE     = 0.3f;
constexpr float K_SELECTED_ALPHA      = 38.0f;
constexpr float K_PILL_RADIUS         = 3.0f;
constexpr float K_PILL_SLIDE          = 6.0f;

constexpr float            K_LIST_FOOTER_HEIGHT = 40.0f;
constexpr float            K_DRAG_HINT_SIZE     = 14.0f;
constexpr Vec2             K_DRAG_HINT_CHEVRON{7.0f, 3.5f};
constexpr float            K_DRAG_HINT_GAP   = 7.0f;
constexpr float            K_DRAG_HINT_INSET = 2.5f;
constexpr std::string_view K_DRAG_HINT       = "Drag to reorder";

constexpr float K_SYNC_PILL_HEIGHT = 28.0f;

constexpr float K_DRAG_THRESHOLD    = 4.0f;
constexpr float K_AUTO_SCROLL_ZONE  = 0.6f;
constexpr float K_AUTO_SCROLL_SPEED = 540.0f;

constexpr float            K_ACTION_BUTTON_WIDTH     = 108.0f;
constexpr float            K_ACTION_BUTTON_GAP       = 16.0f;
constexpr std::string_view K_PERMISSION_BUTTON_LABEL = "Open settings";

constexpr std::string_view K_EMPTY_TITLE      = "No accounts yet";
constexpr std::string_view K_NO_MATCHES_TITLE = "No matches";
constexpr std::string_view K_NO_MATCHES_HINT  = "Try a different name or note.";

constexpr float K_FORM_TOP_PADDING = 20.0f;
constexpr float K_HINT_KEY_GAP     = 5.0f;
constexpr float K_CANCEL_PADDING   = 32.0f;

constexpr float            K_LOGIN_AVATAR_SIZE      = 84.0f;
constexpr float            K_LOGIN_FRAMED_ICON      = 76.0f;
constexpr float            K_LOGIN_RING_GAP         = 3.0f;
constexpr float            K_LOGIN_RING_THICKNESS   = 1.5f;
constexpr float            K_LOGIN_RING_OPACITY     = 0.7f;
constexpr float            K_LOGIN_LEVEL_HEIGHT     = 19.0f;
constexpr float            K_LOGIN_LEVEL_PADDING_X  = 8.0f;
constexpr float            K_LOGIN_LEVEL_DROP       = 9.0f;
constexpr float            K_LOGIN_NAME_GAP         = 16.0f;
constexpr float            K_LOGIN_CHIPS_GAP        = 10.0f;
constexpr float            K_LOGIN_UNRANKED_OPACITY = 0.55f;
constexpr float            K_CHIP_HEIGHT            = 26.0f;
constexpr float            K_CHIP_PADDING_X         = 10.0f;
constexpr float            K_CHIP_RADIUS            = 3.0f;
constexpr float            K_CHIP_GAP               = 6.0f;
constexpr float            K_CHIP_CONTENT_GAP       = 6.0f;
constexpr float            K_CHIP_CREST_SIZE        = 20.0f;
constexpr float            K_CHIP_CREST_INSET       = 6.0f;
constexpr float            K_CHIP_FILL_OPACITY      = 0.05f;
constexpr float            K_STEPS_CARD_GAP         = 18.0f;
constexpr float            K_STEPS_CARD_WIDTH       = 340.0f;
constexpr Vec2             K_STEPS_CARD_PADDING{16.0f, 8.0f};
constexpr float            K_STEPS_CARD_RADIUS       = 4.0f;
constexpr float            K_STEPS_CARD_FILL_OPACITY = 0.035f;
constexpr float            K_STEP_ROW_HEIGHT         = 36.0f;
constexpr float            K_STEP_MARK_SIZE          = 20.0f;
constexpr float            K_STEP_LABEL_GAP          = 12.0f;
constexpr float            K_STEP_RAIL_THICKNESS     = 1.0f;
constexpr float            K_STEP_RAIL_OPACITY       = 0.13f;
constexpr float            K_STEP_DONE_RAIL_OPACITY  = 0.6f;
constexpr float            K_MESSAGE_RISE            = 6.0f;
constexpr float            K_MESSAGE_BOTTOM_GAP      = 8.0f;
constexpr float            K_ERROR_TEXT_MIX          = 0.25f;
constexpr u32              K_MAX_MESSAGE_LINES       = 3;
constexpr std::string_view K_LOGGING_IN_DETAIL       = "Logging in";
constexpr std::string_view K_LOGGED_IN_DETAIL        = "Logged in";
constexpr std::string_view K_LOGIN_FAILED_DETAIL     = "Login failed";
constexpr std::string_view K_RETRY_LABEL             = "Try again";

constexpr Color K_COLOR_ON_ART{255, 255, 255, 255};

[[nodiscard]] auto header_shape(bool t_logging_in) -> const HeaderShape&
{
	return t_logging_in ? K_LOGIN_HEADER : K_HEADER;
}

[[nodiscard]] auto message_height(const Font& t_font, u32 t_lines) -> float
{
	return t_font.line_height() * static_cast<float>(t_lines) - K_MESSAGE_RISE + K_MESSAGE_BOTTOM_GAP;
}

[[nodiscard]] auto message_step(const LoginTimeline& t_timeline, WatchClock::time_point t_now, StepState t_outcome) -> u32
{
	u32 last_reached = 0;

	for (const LoginStep step : each<LoginStep>()) {
		const u32 index = enum_index(step);
		if (index >= t_timeline.step_count()) break;

		const StepState state = t_timeline.step(step, t_now).state;
		if (state == t_outcome) return index;
		if (state != StepState::WAITING) last_reached = index;
	}

	return last_reached;
}

auto draw_chip(DrawList* t_draw_list, Rect t_chip, u8 t_alpha) -> void
{
	t_draw_list->add_rounded_rect(t_chip, rounded(K_CHIP_RADIUS), faded(with_alpha(g_theme.text, to_alpha(K_CHIP_FILL_OPACITY)), t_alpha));
}

[[nodiscard]] auto panel_size_scale(const Fonts* t_fonts) -> float
{
	return std::max(1.0f, t_fonts->body.pixel_height / K_REFERENCE_BODY_PIXEL_HEIGHT);
}

[[nodiscard]] auto row_height(const Fonts* t_fonts) -> float
{
	const float lines = t_fonts->body.line_height() + K_ROW_LINE_GAP + t_fonts->secondary.line_height();

	return std::max(lines, K_AVATAR_SIZE) + K_ROW_PADDING_Y * 2.0f;
}

[[nodiscard]] auto action_footer_height(const Fonts* t_fonts) -> float
{
	return std::max(56.0f, t_fonts->body.line_height() + 20.0f);
}

[[nodiscard]] auto list_footer_height(const Fonts* t_fonts) -> float
{
	return std::max(K_LIST_FOOTER_HEIGHT, t_fonts->secondary.line_height() + K_ROW_PADDING_Y * 2.0f);
}

[[nodiscard]] auto action_button_height(const Fonts* t_fonts) -> float
{
	return std::max(32.0f, t_fonts->body.line_height() + 10.0f);
}

[[nodiscard]] auto row_button_size(const Fonts* t_fonts) -> float
{
	return std::max(28.0f, t_fonts->secondary.line_height() + 8.0f);
}

[[nodiscard]] auto tool_width(const Font& t_font, std::string_view t_label) -> float
{
	return controls::tool_button_width(t_font, t_label);
}

[[nodiscard]] auto rightmost_tool(Rect t_header, float t_width) -> Rect
{
	const float y = t_header.bottom() - K_TOOLS_INSET - K_CONTROL_HEIGHT;

	return Rect{t_header.right() - K_TOOLS_INSET - t_width, y, t_width, K_CONTROL_HEIGHT};
}

[[nodiscard]] auto vertically_centered(Rect t_strip, float t_x, float t_width, float t_height) -> Rect
{
	const float y = t_strip.y + (t_strip.h - t_height) * 0.5f;

	return Rect{t_x, y, t_width, t_height};
}

// The popup is glass, which shows whatever is under it, so its shadow is drawn in strips around it and never beneath it.
auto draw_shadow_around(DrawList* t_draw_list, Rect t_panel, float t_amount) -> void
{
	const float wide = t_panel.w + K_SHADOW_REACH * 2.0f;
	const float left = t_panel.x - K_SHADOW_REACH;
	const Rect  strips[]{
		Rect{left, t_panel.y - K_SHADOW_REACH, wide, K_SHADOW_REACH},
		Rect{left, t_panel.bottom(), wide, K_SHADOW_REACH},
		Rect{left, t_panel.y, K_SHADOW_REACH, t_panel.h},
		Rect{t_panel.right(), t_panel.y, K_SHADOW_REACH, t_panel.h},
	};

	for (const Rect strip : strips) {
		t_draw_list->push_clip(strip);
		controls::draw_panel_shadow(t_draw_list, t_panel, K_PANEL_RADIUS, t_amount);
		t_draw_list->pop_clip();
	}
}

auto draw_game_icon(DrawList* t_draw_list, const Game& t_game, Rect t_icon, float t_radius, u8 t_alpha) -> void
{
	if (t_game.icon != nullptr) {
		t_draw_list->add_image(t_icon, t_game.icon, faded(K_COLOR_ON_ART, t_alpha), rounded(t_radius));
	} else {
		t_draw_list->add_rounded_rect(t_icon, rounded(t_radius), faded(t_game.accent, t_alpha));
	}
}
}

AccountModal::AccountModal(Library* t_library, Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, const os::Window* t_window, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands)
	: m_library(t_library)
	, m_settings(t_settings)
	, m_fonts(t_fonts)
	, m_assets(t_assets)
	, m_window(t_window)
	, m_toasts(t_toasts)
	, m_session(t_session)
	, m_commands(t_commands)
	, m_list(t_library, t_session, t_toasts, CommandType::UNDO_DELETE)
	, m_form_view(t_library, t_settings, t_fonts, t_assets)
	, m_region_list(t_fonts, t_assets, t_settings, ListPopupOptions{.empty_message = "No regions"})
{
	m_search.set_max_length(K_SEARCH_MAX_LENGTH);
	m_search.m_placeholder = "Search";
}

auto AccountModal::floating_panel_size() const -> Vec2
{
	const float size_scale = panel_size_scale(m_fonts);
	const Vec2  largest{K_PANEL_MAX_SIZE.x * size_scale, K_PANEL_MAX_SIZE.y * size_scale};
	const Vec2  window = m_window->size();
	const float room_x = std::max(0.0f, window.x - K_PANEL_MARGIN * 2.0f);
	const float room_y = std::max(0.0f, window.y - K_PANEL_MARGIN * 2.0f);

	float width  = std::min({window.x * K_PANEL_WIDTH_FRACTION, largest.x, room_x});
	float height = std::min({window.y * K_PANEL_HEIGHT_FRACTION, largest.y, room_y});

	const float aspect = largest.x / largest.y;
	if (width / height > aspect) {
		width = height * aspect;
	} else {
		height = width / aspect;
	}

	const float form_height = std::min(expanded_form_panel_height(width), room_y);

	return Vec2{width, std::max(height, form_height)};
}

auto AccountModal::expanded_form_panel_height(float t_panel_width) const -> float
{
	const float main_width = std::max(0.0f, t_panel_width - K_PANEL_BORDER * 2.0f);
	const Rect  measured{0.0f, 0.0f, main_width, 0.0f};
	const float chrome = K_PANEL_BORDER * 2.0f + K_HEADER.height + action_footer_height(m_fonts);

	return std::ceil(chrome + form_height(measured, form_layout(measured))) + 1.0f;
}

auto AccountModal::is_docked() const -> bool
{
	const float size_scale = panel_size_scale(m_fonts);
	const Vec2  floating   = floating_panel_size();

	return floating.x < K_PANEL_MIN_SIZE.x * size_scale || floating.y < K_PANEL_MIN_SIZE.y * size_scale;
}

auto AccountModal::panel_rect() const -> Rect
{
	const Vec2 window = m_window->size();
	if (is_docked()) return content_rect(window).inset(0.0f, 1.0f);

	const Vec2 size = floating_panel_size();

	return Rect{0.0f, 0.0f, window.x, window.y}.centered(size.x, size.y);
}

auto AccountModal::layout() const -> AccountModal::Layout
{
	Layout layout{};
	layout.panel  = panel_rect();
	layout.inner  = layout.panel.inset(K_PANEL_BORDER);
	layout.header = Rect{layout.inner.x, layout.inner.y, layout.inner.w, header_shape(m_mode == Mode::LOGIN_PROGRESS).height};

	Rect main{layout.inner.x, layout.header.bottom(), layout.inner.w, std::max(0.0f, layout.inner.bottom() - layout.header.bottom())};
	layout.footer      = main.split_bottom(footer_height());
	layout.main_column = main;

	return layout;
}

auto AccountModal::footer_height() const -> float
{
	if (m_mode != Mode::ACCOUNT_LIST) return action_footer_height(m_fonts);
	if (!m_list.has_game() || m_library->visible_account_count(*m_list.m_game) == 0) return 0.0f;

	return list_footer_height(m_fonts);
}

auto AccountModal::shows_profiles() const -> bool
{
	return m_list.has_game() && account_badges::has_profile(m_library->games[*m_list.m_game]);
}

auto AccountModal::shows_ranks() const -> bool
{
	return m_list.has_game() && account_badges::has_ranks(m_library->games[*m_list.m_game]);
}

auto AccountModal::ranked_game() const -> RankedGame
{
	return account_badges::ranked_game(m_library->games[*m_list.m_game]);
}

auto AccountModal::close_button_rect(Rect t_header) const -> Rect
{
	return Rect{t_header.right() - K_CLOSE_INSET - K_CLOSE_SIZE, t_header.y + K_CLOSE_INSET, K_CLOSE_SIZE, K_CLOSE_SIZE};
}

auto AccountModal::back_button_rect(Rect t_header) const -> Rect
{
	return rightmost_tool(t_header, tool_width(m_fonts->secondary, K_BACK_LABEL));
}

auto AccountModal::list_layout(const Layout& t_layout) const -> AccountModal::ListLayout
{
	ListLayout list{};
	list.area       = t_layout.main_column;
	list.row_height = row_height(m_fonts);
	list.accounts   = m_list.rows();

	const float track_x = list.area.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN;
	const Rect  track{track_x, list.area.y + K_SCROLLBAR_MARGIN, K_SCROLLBAR_WIDTH, list.area.h - K_SCROLLBAR_MARGIN * 2.0f};
	const float content_height = K_LIST_TOP_PADDING + static_cast<float>(list.accounts.count) * list.row_height + K_LIST_END_PADDING;
	list.scroll                = ScrollGeometry{track, content_height, list.area.h};

	return list;
}

auto AccountModal::list_to_screen(const ListLayout& t_list, float t_list_y) const -> float
{
	return t_list.area.y + K_LIST_TOP_PADDING + t_list_y - m_rows_scroll.offset();
}

auto AccountModal::pointer_in_list(const ListLayout& t_list, float t_y) const -> float
{
	return t_y - list_to_screen(t_list, 0.0f);
}

auto AccountModal::row_rect_at(const Layout& t_layout, const ListLayout& t_list, float t_top_in_list) const -> Rect
{
	const Rect  main = t_layout.main_column;
	const float y    = list_to_screen(t_list, t_top_in_list);

	return Rect{main.x + K_LIST_MARGIN_X, y, main.w - K_LIST_MARGIN_X * 2.0f, t_list.row_height};
}

auto AccountModal::row_rect(const Layout& t_layout, const ListLayout& t_list, u32 t_row) const -> Rect
{
	const float top = static_cast<float>(t_row) * t_list.row_height + m_list.m_offsets[t_row].value.y;

	return row_rect_at(t_layout, t_list, top);
}

auto AccountModal::row_at(const Layout& t_layout, const ListLayout& t_list, Vec2 t_point) const -> std::optional<u32>
{
	if (!t_list.area.contains(t_point)) return std::nullopt;

	for (const u32 row : std::views::iota(0u, t_list.accounts.count)) {
		const Rect rect = row_rect(t_layout, t_list, row);
		if (rect.overlaps_vertically(t_list.area) && rect.contains(t_point)) return row;
	}

	return std::nullopt;
}

auto AccountModal::row_account(std::optional<u32> t_row) const -> std::optional<AccountRef>
{
	const VisibleAccounts shown = m_list.rows();
	if (!t_row || *t_row >= shown.count) return std::nullopt;

	return shown.refs[*t_row];
}

auto AccountModal::login_button_rect(Rect t_row) const -> Rect
{
	const float width = std::ceil(text_width(m_fonts->secondary, K_LOGIN_LABEL) + K_LOGIN_PADDING_X * 2.0f);

	return vertically_centered(t_row, t_row.right() - K_ROW_PADDING_X - width, width, row_button_size(m_fonts));
}

auto AccountModal::favorite_button_rect(Rect t_row) const -> Rect
{
	const float size  = row_button_size(m_fonts);
	const Rect  login = login_button_rect(t_row);

	return vertically_centered(t_row, login.x - K_ROW_COLUMN_GAP - size, size, size);
}

auto AccountModal::region_x(Rect t_row) const -> float
{
	return favorite_button_rect(t_row).x - K_ROW_COLUMN_GAP - K_REGION_COLUMN_WIDTH;
}

auto AccountModal::rank_cell_rect(Rect t_row) const -> Rect
{
	const float width = account_badges::rank_cell_width(m_fonts);

	return Rect{region_x(t_row) - K_ROW_COLUMN_GAP - width, t_row.y, width, t_row.h};
}

auto AccountModal::row_text(Rect t_row, const Account& t_account) const -> AccountModal::RowText
{
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const float avatar    = shows_profiles() ? K_AVATAR_SIZE + K_AVATAR_GAP : 0.0f;
	const float left      = t_row.x + K_ROW_PADDING_X + avatar;
	const float right     = shows_ranks() ? rank_cell_rect(t_row).x : region_x(t_row);
	const bool  two_lines = shows_profiles() || t_account.note[0] != '\0' || t_account.last_played[*m_list.m_game] != 0;
	const float block     = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float top       = t_row.y + (t_row.h - block) * 0.5f;

	RowText text{};
	text.room    = std::max(0.0f, right - K_ROW_COLUMN_GAP - left);
	text.name    = Vec2{left, two_lines ? top + body.ascent : body.centered_baseline(t_row)};
	text.details = Vec2{left, top + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	return text;
}

auto AccountModal::riot_id_link_rect(Rect t_row, const Account& t_account) const -> Rect
{
	if (!shows_profiles() || account_badges::standing(t_account, ranked_game()) != account_badges::Standing::NO_RIOT_ID) return Rect{};

	return account_badges::add_riot_id_rect(m_fonts->secondary, row_text(t_row, t_account).details);
}

auto AccountModal::is_row_button_hit(Rect t_row, const Account& t_account, Vec2 t_point) const -> bool
{
	const bool on_link = riot_id_link_rect(t_row, t_account).contains(t_point);

	return on_link || login_button_rect(t_row).contains(t_point) || favorite_button_rect(t_row).contains(t_point);
}

auto AccountModal::add_button_rect(Rect t_header) const -> Rect
{
	return rightmost_tool(t_header, tool_width(m_fonts->secondary, K_ADD_LABEL));
}

auto AccountModal::sync_label(char (&t_buffer)[48]) const -> std::string_view
{
	const i64 fetched = account_badges::newest_fetch(*m_library, m_library->visible_accounts(*m_list.m_game), ranked_game());

	return controls::sync_pill_label(fetched, t_buffer);
}

auto AccountModal::sync_pill_rect(Rect t_footer) const -> Rect
{
	if (!shows_ranks()) return Rect{};

	char        label[48];
	const float width = controls::sync_pill_width(m_fonts->secondary, sync_label(label));
	const float x     = t_footer.right() - K_CONTENT_PADDING - width;
	const float y     = snapped_to_pixel(t_footer.center().y - K_SYNC_PILL_HEIGHT * 0.5f);

	return Rect{x, y, width, K_SYNC_PILL_HEIGHT};
}

auto AccountModal::search_rect(Rect t_header) const -> Rect
{
	if (!m_list.has_game()) return Rect{};

	const Rect  add         = add_button_rect(t_header);
	const float right       = add.x - K_CONTROL_GAP;
	const float title_x     = t_header.x + K_HEADER_INSET + K_HEADER.icon_size + K_HEADER_ICON_GAP;
	const float title_width = text_width(m_fonts->title, m_library->games[*m_list.m_game].title);
	const float width       = std::floor(std::min(K_SEARCH_MAX_WIDTH, right - title_x - title_width - K_TITLE_GAP));
	if (width < K_SEARCH_MIN_WIDTH) return Rect{};

	return Rect{right - width, add.y, width, K_CONTROL_HEIGHT};
}

auto AccountModal::is_search_visible() const -> bool
{
	return search_rect(layout().header).w > 0.0f;
}

auto AccountModal::lifted_top(const ListLayout& t_list) const -> float
{
	const Vec2 pointer{0.0f, pointer_in_list(t_list, m_mouse.y)};

	return m_list.lifted_position(pointer, SlotGrid::rows(t_list.row_height)).y;
}

auto AccountModal::raised_top(const ListLayout& t_list, u32 t_row) const -> float
{
	const float offset = m_list.m_offsets[t_row].value.y;
	if (!m_list.m_drag.lifted) return static_cast<float>(t_row) * t_list.row_height + offset;

	return lifted_top(t_list) + m_list.block_offset(t_row, SlotGrid::rows(t_list.row_height)).y + offset;
}

auto AccountModal::can_select() const -> bool
{
	return m_mode == Mode::ACCOUNT_LIST && m_list.shows_every_account();
}

auto AccountModal::primary_button_rect(Rect t_footer) const -> Rect
{
	std::string_view label;
	if (asks_for_permission()) {
		label = K_PERMISSION_BUTTON_LABEL;
	} else if (offers_retry()) {
		label = K_RETRY_LABEL;
	}

	const float width = std::max(K_ACTION_BUTTON_WIDTH, text_width(m_fonts->body, label) + K_CANCEL_PADDING);
	const float x     = t_footer.right() - K_CONTENT_PADDING - width;

	return vertically_centered(t_footer, x, width, action_button_height(m_fonts));
}

auto AccountModal::cancel_button_rect(Rect t_primary) const -> Rect
{
	const float width = text_width(m_fonts->body, "Cancel") + K_CANCEL_PADDING;

	return Rect{t_primary.x - K_ACTION_BUTTON_GAP - width, t_primary.y, width, t_primary.h};
}

auto AccountModal::asks_for_permission() const -> bool
{
	return m_mode == Mode::LOGIN_PROGRESS && m_session->asks_for_permission();
}

auto AccountModal::offers_retry() const -> bool
{
	return m_mode == Mode::LOGIN_PROGRESS && !m_session->asks_for_permission() && m_session->is_finished() && m_session->stage() != LoginStage::SUCCESS;
}

auto AccountModal::login_detail() const -> std::string_view
{
	if (!m_session->is_finished()) return K_LOGGING_IN_DETAIL;

	return m_session->stage() == LoginStage::SUCCESS ? K_LOGGED_IN_DETAIL : K_LOGIN_FAILED_DETAIL;
}

auto AccountModal::form_area(Rect t_main) const -> Rect
{
	const float top = t_main.y + K_FORM_TOP_PADDING - m_form_scroll.offset();

	return Rect{t_main.x + K_CONTENT_PADDING, top, std::max(0.0f, t_main.w - K_CONTENT_PADDING * 2.0f), 0.0f};
}

auto AccountModal::form_layout(Rect t_main) const -> FormLayout
{
	return m_form_view.layout(form_area(t_main), FormShape::PANEL, m_form.m_riot_id_shown);
}

auto AccountModal::form_height(Rect t_main, const FormLayout& t_form) const -> float
{
	return t_form.bottom + m_form_scroll.offset() - t_main.y + K_FORM_TOP_PADDING;
}

auto AccountModal::form_scroll(Rect t_main, const FormLayout& t_form) const -> ScrollGeometry
{
	const float track_x = t_main.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN;
	const Rect  track{track_x, t_main.y, K_SCROLLBAR_WIDTH, t_main.h};

	return ScrollGeometry{track, form_height(t_main, t_form), t_main.h};
}

auto AccountModal::form_buttons(Rect t_footer) const -> FormButtons
{
	return m_form_view.buttons(m_form, t_footer, K_CONTENT_PADDING);
}

auto AccountModal::form_hit(const Layout& t_layout, Vec2 t_point) const -> FormHit
{
	if (t_layout.main_column.contains(t_point)) return m_form_view.hit(form_layout(t_layout.main_column), FormButtons{}, t_point);
	if (t_layout.footer.contains(t_point)) return m_form_view.hit(FormLayout{}, form_buttons(t_layout.footer), t_point);

	return FormHit{};
}

auto AccountModal::field_at(const Layout& t_layout, Vec2 t_point) const -> std::optional<EditField>
{
	const FormHit hit = form_hit(t_layout, t_point);
	if (hit.part != FormPart::FIELD) return std::nullopt;

	return hit.field;
}

auto AccountModal::open(u32 t_game) -> void
{
	m_open        = true;
	m_list.m_game = t_game;
	m_mode        = Mode::ACCOUNT_LIST;
	m_after_login = AfterLogin::SHOW_ACCOUNTS;
	m_rows_scroll = Scrollable{};
	m_search.set_focused(false);
	clear_search();
	m_list.reset_motion();
	m_list.m_selection.clear();
}

auto AccountModal::close() -> void
{
	m_open = false;
	m_region_list.close();
	m_search.set_focused(false);
	cancel_row_drag();
	m_list.m_selection.clear();
}

auto AccountModal::quick_login(u32 t_game, AccountRef t_account, AfterLogin t_after) -> void
{
	open(t_game);
	m_after_login = t_after;
	request_login(t_game, t_account);
}

auto AccountModal::edit_account(AccountRef t_account) -> void
{
	open(t_account.game);
	start_form(t_account);
}

auto AccountModal::account_at_row(std::optional<u32> t_row) const -> const Account*
{
	const std::optional<AccountRef> account = row_account(t_row);

	return account ? m_library->account(*account) : nullptr;
}

auto AccountModal::edit_row(std::optional<u32> t_row) -> void
{
	if (const std::optional<AccountRef> account = row_account(t_row)) {
		start_form(account);
	}
}

auto AccountModal::delete_row(std::optional<u32> t_row) -> void
{
	if (const std::optional<AccountRef> account = row_account(t_row)) {
		const AccountRef target = *account;
		delete_accounts(std::span{&target, 1});
	}
}

auto AccountModal::delete_picked() -> void
{
	delete_accounts(m_list.take_picked());
}

auto AccountModal::delete_accounts(std::span<const AccountRef> t_accounts) -> void
{
	if (t_accounts.empty()) return;

	for (const AccountRef removed : m_list.delete_accounts(t_accounts)) {
		shift_after_removal(&m_form.m_account, removed);
	}

	m_list.reset_motion();
}

auto AccountModal::undo_delete() -> void
{
	const std::span<const AccountRef> restored = m_list.undo_delete();

	for (const AccountRef back : restored) {
		shift_after_insert(&m_form.m_account, back);
	}

	if (restored.empty()) return;

	m_list.reset_motion();

	if (restored.size() > 1) {
		m_list.select_accounts(restored);
	}

	reveal_account(restored.front());
}

auto AccountModal::forget_secrets() -> void
{
	m_session->cancel();
	m_list.forget_secrets();
	m_form.clear();
	m_search.set_value("");
	m_search.set_focused(false);

	m_mode        = Mode::ACCOUNT_LIST;
	m_open        = false;
	m_open_amount = 0.0f;
	m_list.m_game.reset();
}

auto AccountModal::start_form(std::optional<AccountRef> t_account) -> void
{
	if (!m_list.has_game()) return;

	m_mode        = Mode::EDIT_ACCOUNT;
	m_form_scroll = Scrollable{};
	m_search.set_focused(false);
	m_list.m_selection.clear();
	m_region_list.close();
	m_form.start(*m_library, t_account, *m_list.m_game, m_settings->ask_for_riot_id);
}

auto AccountModal::save_form() -> void
{
	if (!m_list.has_game() || !m_form.has_changes(*m_library)) return;

	const bool                                   adding = !m_form.m_account;
	const std::expected<AccountRef, SaveProblem> saved  = m_form.save(m_library, *m_list.m_game);
	if (!saved && saved.error() != SaveProblem::NO_ROOM) return;

	m_mode = Mode::ACCOUNT_LIST;

	if (!saved) {
		m_toasts->notify(Notification{.message = "This game can't hold any more accounts."});
		return;
	}

	if (adding) {
		m_list.reset_motion();
		reveal_account(*saved);
	}
}

auto AccountModal::open_region_list() -> void
{
	m_form.focus(std::nullopt);
	m_region_list.open(K_REGION_LABELS, region_index(m_form.m_region));
}

auto AccountModal::reveal_field(EditField t_field) -> void
{
	const Rect       main  = layout().main_column;
	const FormLayout form  = form_layout(main);
	const Rect       input = form.fields[t_field];

	m_form_scroll.reveal(input.y, input.bottom(), main.y, main.bottom(), form_scroll(main, form));
}

auto AccountModal::request_login(u32 t_game, AccountRef t_account) -> void
{
	m_mode = Mode::LOGIN_PROGRESS;
	m_search.set_focused(false);
	m_session->request(t_game, t_account);
}

auto AccountModal::toggle_favorite(AccountRef t_account) -> void
{
	m_list.toggle_favorite(t_account, SlotGrid::rows(row_height(m_fonts)));
}

auto AccountModal::refresh_search() -> void
{
	if (!m_list.set_query(m_search.value())) return;

	m_list.reset_motion();

	if (!m_search.value().empty()) {
		m_rows_scroll.jump_to(0.0f, list_layout(layout()).scroll);
	}
}

auto AccountModal::clear_search() -> void
{
	m_search.set_value("");
	refresh_search();
}

auto AccountModal::reveal_account(AccountRef t_account) -> void
{
	const Layout             layout = this->layout();
	const ListLayout         list   = list_layout(layout);
	const std::optional<u32> row    = list.accounts.row_of(t_account);
	if (!row) return;

	const Rect rect = row_rect(layout, list, *row);
	m_rows_scroll.reveal(rect.y, rect.bottom(), list.area.y, list.area.bottom(), list.scroll);
}

auto AccountModal::lift_row(const ListLayout& t_list, u32 t_row, Vec2 t_point) -> void
{
	const Vec2 pointer{0.0f, pointer_in_list(t_list, t_point.y)};
	m_list.lift(t_list.accounts, t_row, pointer, SlotGrid::rows(t_list.row_height));
	m_search.set_focused(false);
}

auto AccountModal::drop_row() -> void
{
	const ListLayout list = list_layout(layout());
	m_list.drop(Vec2{0.0f, lifted_top(list)}, SlotGrid::rows(list.row_height));
}

auto AccountModal::cancel_row_drag() -> void
{
	const ListLayout list = list_layout(layout());
	m_list.cancel_drag(Vec2{0.0f, lifted_top(list)}, SlotGrid::rows(list.row_height));
}

auto AccountModal::scroll_near_edges(const ListLayout& t_list, float t_delta_seconds) -> void
{
	const float zone  = t_list.row_height * K_AUTO_SCROLL_ZONE;
	const float above = t_list.area.y + zone - m_mouse.y;
	const float below = m_mouse.y - (t_list.area.bottom() - zone);

	if (above > 0.0f) {
		const float speed = K_AUTO_SCROLL_SPEED * std::min(above / zone, 1.0f);
		m_rows_scroll.scroll_by(-speed * t_delta_seconds, t_list.scroll);
	} else if (below > 0.0f) {
		const float speed = K_AUTO_SCROLL_SPEED * std::min(below / zone, 1.0f);
		m_rows_scroll.scroll_by(speed * t_delta_seconds, t_list.scroll);
	}
}

auto AccountModal::update_list(float t_delta_seconds) -> void
{
	m_search.update(t_delta_seconds);

	if (m_list.has_game()) {
		refresh_search();
	}

	const Layout     layout = this->layout();
	const ListLayout list   = list_layout(layout);

	m_list.m_selection.clear_if_rows_changed(list.accounts);
	if (!can_select()) {
		m_list.m_selection.clear();
	}

	m_rows_scroll.update(t_delta_seconds);
	update_marquee(list, t_delta_seconds);

	if (m_list.m_drag.lifted) {
		scroll_near_edges(list, t_delta_seconds);
	}

	m_list.update_motion(list.accounts.count, Vec2{0.0f, lifted_top(list)}, SlotGrid::rows(list.row_height), t_delta_seconds);

	const bool               live    = m_open && !m_list.m_drag.lifted && !m_rows_scroll.m_dragging && !m_list.m_selection.m_box;
	const std::optional<u32> hovered = live ? row_at(layout, list, m_mouse) : std::nullopt;
	m_list.ease_hover(hovered, list.accounts.count, t_delta_seconds);
}

// The box reaches over more rows as the list scrolls under it, so it follows the pointer every frame and not only when it moves.
auto AccountModal::update_marquee(const ListLayout& t_list, float t_delta_seconds) -> void
{
	RowSelection* selection = &m_list.m_selection;
	if (!selection->m_box) return;

	if (!can_select()) {
		selection->cancel_box();
		return;
	}

	if (selection->box_shown()) {
		scroll_near_edges(t_list, t_delta_seconds);
		animation::request_frame();
	}

	selection->drag_box(m_mouse, list_to_screen(t_list, 0.0f), t_list.row_height, t_list.accounts.count);
}

auto AccountModal::request_tooltip() -> void
{
	if (!is_blocking() || !m_list.has_game()) return;

	const Layout layout = this->layout();

	if (m_mode == Mode::EDIT_ACCOUNT) {
		if (!m_region_list.m_open && form_hit(layout, m_mouse).part == FormPart::REVEAL) {
			const bool masked = m_form.m_fields[EditField::PASSWORD].m_masked;
			m_tooltip.request(masked ? "Show password" : "Hide password", form_layout(layout.main_column).reveal);
		}

		return;
	}

	if (m_mode == Mode::ACCOUNT_LIST) {
		request_row_tooltip(layout);
	}
}

auto AccountModal::request_row_tooltip(const Layout& t_layout) -> void
{
	if (m_list.m_drag.lifted || m_list.m_drag.pressed_row || m_list.m_selection.m_box) return;

	const ListLayout         list        = list_layout(t_layout);
	const std::optional<u32> hovered_row = row_at(t_layout, list, m_mouse);
	if (!hovered_row) return;

	const Rect favorite = favorite_button_rect(row_rect(t_layout, list, *hovered_row));
	if (!favorite.contains(m_mouse)) return;

	const bool pinned = m_library->account(list.accounts.refs[*hovered_row])->favorite;
	m_tooltip.request(pinned ? "Unpin" : "Pin to top", favorite);
}

auto AccountModal::update(float t_delta_seconds) -> void
{
	const float open_target    = m_open ? 1.0f : 0.0f;
	const float scale_travel   = m_window->size().x * 0.5f * (1.0f - K_PANEL_CLOSED_SCALE);
	const float settled_amount = animation::K_SETTLED_PIXELS / scale_travel;
	m_open_amount              = animation::ease_toward(m_open_amount, open_target, K_OPEN_EASE_RATE, t_delta_seconds, settled_amount);

	if (!m_open && m_open_amount == 0.0f) {
		m_list.m_game.reset();
	}

	m_list.forget_deleted_without_undo();

	switch (m_mode) {
		using enum Mode;

		case ACCOUNT_LIST: {
			update_list(t_delta_seconds);
			break;
		}

		case LOGIN_PROGRESS: {
			animation::request_frame();
			break;
		}

		case EDIT_ACCOUNT: {
			m_form_scroll.update(t_delta_seconds);
			m_form.update(t_delta_seconds);
			break;
		}
	}

	m_sync_spin.update(m_refreshing, t_delta_seconds);

	const Layout layout = this->layout();

	m_region_list.update(t_delta_seconds, form_layout(layout.main_column).riot_id_box, layout.inner);
	request_tooltip();
	m_tooltip.update(t_delta_seconds);
}

auto AccountModal::on_pointer_down(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	if (m_open_amount < K_INTERACTIVE_OPEN_AMOUNT) {
		m_press_swallowed = true;
		return true;
	}

	const Layout layout = this->layout();

	if (m_mode == Mode::EDIT_ACCOUNT && m_region_list.m_open) {
		m_region_list.on_pointer_down(t_point);
		return true;
	}

	if (m_mode == Mode::EDIT_ACCOUNT) {
		const Rect       main = layout.main_column;
		const FormLayout form = form_layout(main);
		if (m_form_scroll.on_pointer_down(t_point, form_scroll(main, form))) return true;

		if (const std::optional<EditField> pressed = field_at(layout, t_point)) {
			m_form.focus(pressed);
			m_form.m_fields[*pressed].on_pointer_down(m_fonts->body, m_form_view.field_text_rect(form, *pressed), t_point.x);
		}
	} else if (m_mode == Mode::ACCOUNT_LIST && m_list.has_game()) {
		press_in_list(layout, t_point);
	}

	return true;
}

auto AccountModal::press_in_list(const Layout& t_layout, Vec2 t_point) -> void
{
	const ListLayout list = list_layout(t_layout);
	if (m_rows_scroll.on_pointer_down(t_point, list.scroll)) return;

	const Rect search     = search_rect(t_layout.header);
	const bool over_clear = !m_search.value().empty() && controls::search_clear_rect(search).contains(t_point);

	if (search.contains(t_point) && !over_clear) {
		const Rect text_area = controls::search_text_rect(search, K_SEARCH_INSET);

		m_search.set_focused(true);
		m_search.on_pointer_down(m_fonts->secondary, text_area, t_point.x);
		return;
	}

	if (!over_clear) {
		m_search.set_focused(false);
	}

	const std::optional<u32> row = row_at(t_layout, list, t_point);

	if (!row) {
		if (can_select() && list.accounts.count > 0 && list.area.contains(t_point)) {
			const os::Modifiers held     = os::modifiers();
			const bool          additive = held.shortcut || held.shift;
			m_list.m_selection.begin_box(t_point, list_to_screen(list, 0.0f), additive);
		}

		return;
	}

	const Account& account   = *m_library->account(list.accounts.refs[*row]);
	const bool     on_button = is_row_button_hit(row_rect(t_layout, list, *row), account, t_point);
	if (on_button || (can_select() && m_list.select_with_modifiers(*row))) return;

	m_list.m_drag.pressed_row = *row;
	m_list.m_drag.press_point = t_point;
}

auto AccountModal::on_pointer_move(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;

	if (m_region_list.m_open) {
		m_region_list.on_pointer_move(t_point);
		return true;
	}

	const Layout layout = this->layout();
	const Rect   main   = layout.main_column;

	if (m_form.is_selecting_text()) {
		const FormLayout form = form_layout(main);

		for (const EditField field : each<EditField>()) {
			TextInput* input = &m_form.m_fields[field];

			if (input->m_selecting) {
				input->on_pointer_move(m_fonts->body, m_form_view.field_text_rect(form, field), t_point.x);
			}
		}
	}

	if (m_search.m_selecting) {
		const Rect text_area = controls::search_text_rect(search_rect(layout.header), K_SEARCH_INSET);
		m_search.on_pointer_move(m_fonts->secondary, text_area, t_point.x);
	}

	if (m_rows_scroll.m_dragging) {
		m_rows_scroll.on_pointer_move(t_point.y, list_layout(layout).scroll);
	}

	if (m_form_scroll.m_dragging) {
		const FormLayout form = form_layout(main);
		m_form_scroll.on_pointer_move(t_point.y, form_scroll(main, form));
	}

	if (m_list.m_selection.m_box) {
		const ListLayout list = list_layout(layout);
		m_list.m_selection.drag_box(t_point, list_to_screen(list, 0.0f), list.row_height, list.accounts.count);
	}

	const RowDrag& drag = m_list.m_drag;

	if (drag.pressed_row && !drag.lifted && m_search.value().empty()) {
		const float      dx             = t_point.x - drag.press_point.x;
		const float      dy             = t_point.y - drag.press_point.y;
		const bool       past_threshold = dx * dx + dy * dy > K_DRAG_THRESHOLD * K_DRAG_THRESHOLD;
		const ListLayout list           = list_layout(layout);

		if (past_threshold && *drag.pressed_row < list.accounts.count) {
			lift_row(list, *drag.pressed_row, t_point);
		}
	}

	return true;
}

auto AccountModal::on_pointer_up(Vec2 t_point) -> bool
{
	if (std::exchange(m_press_swallowed, false)) return true;

	if (m_region_list.m_open) {
		if (const std::optional<u32> chosen = m_region_list.on_pointer_up(t_point)) {
			m_form.choose_region(*chosen);
		}

		return true;
	}

	if (m_rows_scroll.m_dragging) {
		m_rows_scroll.on_pointer_up();
		return true;
	}

	if (m_form_scroll.m_dragging) {
		m_form_scroll.on_pointer_up();
		return true;
	}

	if (m_list.m_selection.m_box) {
		m_list.m_selection.end_box();
		return true;
	}

	if (m_list.m_drag.lifted) {
		drop_row();
		return true;
	}

	if (m_list.m_drag.pressed_row) {
		m_list.m_selection.clear();
	}

	m_list.m_drag.pressed_row.reset();

	if (!is_blocking()) return false;

	const bool search_was_selecting = m_search.m_selecting;
	m_search.on_pointer_up();

	const bool form_was_selecting = m_form.end_text_selection();
	if (search_was_selecting || form_was_selecting) return true;

	const Layout layout        = this->layout();
	const bool   clicked_away  = !layout.panel.contains(t_point);
	const bool   clicked_close = close_button_rect(layout.header).contains(t_point);

	if (m_mode != Mode::LOGIN_PROGRESS && (clicked_away || clicked_close)) {
		close();
		return true;
	}

	switch (m_mode) {
		using enum Mode;

		case ACCOUNT_LIST: {
			if (m_list.has_game()) {
				click_in_list(layout, t_point);
			}

			break;
		}

		case LOGIN_PROGRESS: {
			click_in_login_progress(layout, t_point);
			break;
		}

		case EDIT_ACCOUNT: {
			click_in_form(layout, t_point);
			break;
		}
	}

	return true;
}

auto AccountModal::click_in_login_progress(const Layout& t_layout, Vec2 t_point) -> void
{
	const Rect primary  = primary_button_rect(t_layout.footer);
	const bool has_back = asks_for_permission() || offers_retry();
	const Rect back     = has_back ? cancel_button_rect(primary) : primary;

	if (asks_for_permission() && primary.contains(t_point)) {
		m_commands->push(Command{.type = CommandType::OPEN_PERMISSION_SETTINGS});
	} else if (offers_retry() && primary.contains(t_point)) {
		m_session->retry();
	} else if (back.contains(t_point)) {
		leave_login();
	}
}

auto AccountModal::leave_login() -> void
{
	m_session->cancel();

	if (m_after_login == AfterLogin::CLOSE) {
		close();
		return;
	}

	m_mode = Mode::ACCOUNT_LIST;
}

auto AccountModal::click_in_list(const Layout& t_layout, Vec2 t_point) -> void
{
	const Rect search = search_rect(t_layout.header);

	if (!m_search.value().empty() && controls::search_clear_rect(search).contains(t_point)) {
		clear_search();
		m_search.set_focused(true);
		return;
	}

	if (search.contains(t_point)) return;

	if (add_button_rect(t_layout.header).contains(t_point)) {
		start_form(std::nullopt);
		return;
	}

	if (sync_pill_rect(t_layout.footer).contains(t_point)) {
		if (!m_refreshing) {
			m_commands->push(Command{.type = CommandType::REFRESH_RANKS, .game = *m_list.m_game});
		}
		return;
	}

	const ListLayout         list = list_layout(t_layout);
	const std::optional<u32> row  = row_at(t_layout, list, t_point);
	if (!row) return;

	const Rect       rect    = row_rect(t_layout, list, *row);
	const AccountRef account = list.accounts.refs[*row];

	if (login_button_rect(rect).contains(t_point)) {
		request_login(*m_list.m_game, account);
	} else if (favorite_button_rect(rect).contains(t_point)) {
		toggle_favorite(account);
	} else if (riot_id_link_rect(rect, *m_library->account(account)).contains(t_point)) {
		start_form(account);
		m_form.focus(EditField::RIOT_ID);
	}
}

auto AccountModal::click_in_form(const Layout& t_layout, Vec2 t_point) -> void
{
	const FormHit hit = form_hit(t_layout, t_point);

	switch (hit.part) {
		using enum FormPart;

		case REVEAL: {
			m_form.toggle_password_shown();
			return;
		}

		case REGION: {
			open_region_list();
			return;
		}

		case GAME: {
			m_form.toggle_game(hit.game);
			return;
		}

		case REMOVE: {
			const AccountRef account = *m_form.m_account;
			m_mode                   = Mode::ACCOUNT_LIST;
			delete_accounts(std::span{&account, 1});
			return;
		}

		case CANCEL: {
			m_mode = Mode::ACCOUNT_LIST;
			return;
		}

		case SAVE: {
			save_form();
			return;
		}

		case NONE:
		case CLOSE:
		case FIELD: {
			break;
		}
	}

	m_form.focus(std::nullopt);

	if (back_button_rect(t_layout.header).contains(t_point)) {
		m_mode = Mode::ACCOUNT_LIST;
	}
}

auto AccountModal::on_right_click(Vec2 t_point) -> bool
{
	if (!is_blocking()) return false;
	if (m_open_amount < K_INTERACTIVE_OPEN_AMOUNT) return true;

	const Layout layout = this->layout();

	if (m_mode == Mode::EDIT_ACCOUNT) {
		if (const std::optional<EditField> clicked = field_at(layout, t_point)) {
			TextInput* input = &m_form.m_fields[*clicked];

			m_form.focus(clicked);
			input->on_right_click(m_fonts->body, m_form_view.field_text_rect(form_layout(layout.main_column), *clicked), t_point.x);
			m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = input});
		}

		return true;
	}

	if (m_mode != Mode::ACCOUNT_LIST || !m_list.has_game() || m_list.m_drag.lifted) return true;

	const Rect search = search_rect(layout.header);

	if (search.contains(t_point)) {
		const Rect text_area = controls::search_text_rect(search, K_SEARCH_INSET);

		m_search.set_focused(true);
		m_search.on_right_click(m_fonts->secondary, text_area, t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_search});
		return true;
	}

	const std::optional<u32> row = row_at(layout, list_layout(layout), t_point);
	if (!row) return true;

	RowSelection* selection = &m_list.m_selection;
	if (!selection->contains(*row)) {
		selection->clear();
	}

	m_commands->push(Command{.type = CommandType::SHOW_ACCOUNT_MENU, .row = row, .position = t_point, .picked = selection->count()});
	return true;
}

auto AccountModal::on_scroll(Vec2, float t_wheel_delta) -> bool
{
	if (!is_blocking()) return false;
	if (m_open_amount < K_INTERACTIVE_OPEN_AMOUNT) return true;

	if (m_region_list.m_open) {
		m_region_list.on_scroll(t_wheel_delta);
		return true;
	}

	if (m_mode == Mode::ACCOUNT_LIST) {
		const ScrollGeometry geometry = list_layout(layout()).scroll;
		m_rows_scroll.on_scroll(t_wheel_delta, geometry);
	} else if (m_mode == Mode::EDIT_ACCOUNT) {
		const Rect main = layout().main_column;
		m_form_scroll.on_scroll(t_wheel_delta, form_scroll(main, form_layout(main)));
	}

	return true;
}

auto AccountModal::key_in_list(os::Key t_key) -> void
{
	if (m_list.m_drag.lifted || m_list.m_selection.m_box) return;

	const bool shortcut = os::modifiers().shortcut;

	if (shortcut && t_key == os::Key::F && is_search_visible()) {
		m_search.set_focused(true);
		m_search.apply(TextEdit::SELECT_ALL);
	} else if (shortcut && t_key == os::Key::A && !m_search.m_focused && can_select()) {
		m_list.m_selection.select_block(0, m_list.rows().count);
	} else if (m_search.m_focused) {
		m_search.on_key_down(t_key);
	} else if (t_key == os::Key::BACKSPACE && !m_search.value().empty() && is_search_visible()) {
		m_search.set_focused(true);
		m_search.on_key_down(t_key);
	}
}

auto AccountModal::key_in_form(os::Key t_key) -> void
{
	if (t_key == os::Key::TAB) {
		const EditField next = m_form.next_field(os::modifiers().shift);
		m_form.focus(next);
		reveal_field(next);
	} else if (t_key == os::Key::ENTER) {
		save_form();
	} else {
		for (TextInput& field : m_form.m_fields) {
			field.on_key_down(t_key);
		}
	}
}

auto AccountModal::escape() -> void
{
	if (m_mode == Mode::EDIT_ACCOUNT) {
		m_mode = Mode::ACCOUNT_LIST;
		return;
	}

	if (m_mode == Mode::LOGIN_PROGRESS) {
		leave_login();
		return;
	}

	if (m_list.m_drag.lifted) {
		cancel_row_drag();
	} else if (m_list.m_selection.m_box) {
		m_list.m_selection.cancel_box();
	} else if (m_list.m_selection.m_rows.any()) {
		m_list.m_selection.clear();
	} else if (!m_search.value().empty()) {
		clear_search();
	} else if (m_search.m_focused) {
		m_search.set_focused(false);
	} else {
		close();
	}
}

auto AccountModal::on_key_down(os::Key t_key) -> bool
{
	if (!is_blocking()) return false;

	if (m_region_list.m_open) {
		if (const std::optional<u32> chosen = m_region_list.on_key_down(t_key)) {
			m_form.choose_region(*chosen);
		}

		return true;
	}

	if (t_key == os::Key::ESCAPE) {
		escape();
	} else if (m_mode == Mode::ACCOUNT_LIST && m_list.has_game()) {
		key_in_list(t_key);
	} else if (m_mode == Mode::EDIT_ACCOUNT) {
		key_in_form(t_key);
	}

	return true;
}

auto AccountModal::on_char(u32 t_character) -> bool
{
	if (!is_blocking()) return false;

	if (m_mode == Mode::EDIT_ACCOUNT) {
		if (m_region_list.m_open) {
			m_region_list.on_char(t_character);
			return true;
		}

		m_form.type(t_character);
	} else if (m_mode == Mode::ACCOUNT_LIST && m_list.has_game() && !m_list.m_drag.lifted) {
		const bool printable = t_character >= 32 && t_character != 127;

		if (printable && !m_search.m_focused && is_search_visible()) {
			m_search.set_focused(true);
		}

		if (m_search.m_focused) {
			m_search.on_char(t_character);
		}
	}

	return true;
}

auto AccountModal::list_cursor(const Layout& t_layout) const -> CursorKind
{
	if (m_list.m_drag.lifted) return CursorKind::MOVE;
	if (m_list.m_selection.m_box) return CursorKind::ARROW;

	const Rect search = search_rect(t_layout.header);

	if (!m_search.value().empty() && controls::search_clear_rect(search).contains(m_mouse)) return CursorKind::HAND;
	if (search.contains(m_mouse)) return CursorKind::I_BEAM;
	if (add_button_rect(t_layout.header).contains(m_mouse)) return CursorKind::HAND;
	if (sync_pill_rect(t_layout.footer).contains(m_mouse)) return m_refreshing ? CursorKind::ARROW : CursorKind::HAND;

	const ListLayout list = list_layout(t_layout);

	if (m_rows_scroll.is_over_track(m_mouse, list.scroll)) return CursorKind::HAND;

	const std::optional<u32> row = row_at(t_layout, list, m_mouse);
	if (!row) return CursorKind::ARROW;

	const Account& account   = *m_library->account(list.accounts.refs[*row]);
	const bool     on_button = is_row_button_hit(row_rect(t_layout, list, *row), account, m_mouse);

	return on_button ? CursorKind::HAND : CursorKind::ARROW;
}

auto AccountModal::form_cursor(const Layout& t_layout) const -> CursorKind
{
	if (m_region_list.m_open) return m_region_list.cursor(m_mouse);

	const Rect main = t_layout.main_column;
	if (m_form_scroll.is_over_track(m_mouse, form_scroll(main, form_layout(main)))) return CursorKind::HAND;
	if (back_button_rect(t_layout.header).contains(m_mouse)) return CursorKind::HAND;

	return m_form_view.cursor(m_form, form_hit(t_layout, m_mouse));
}

auto AccountModal::cursor() const -> CursorKind
{
	if (!is_blocking()) return CursorKind::ARROW;
	if (m_rows_scroll.m_dragging || m_form_scroll.m_dragging) return CursorKind::DRAG;
	if (m_search.m_selecting || m_form.is_selecting_text()) return CursorKind::I_BEAM;

	const Layout layout = this->layout();

	if (m_mode != Mode::LOGIN_PROGRESS && close_button_rect(layout.header).contains(m_mouse)) return CursorKind::HAND;

	switch (m_mode) {
		using enum Mode;

		case ACCOUNT_LIST: {
			return m_list.has_game() ? list_cursor(layout) : CursorKind::ARROW;
		}

		case LOGIN_PROGRESS: {
			const Rect primary   = primary_button_rect(layout.footer);
			const bool on_back   = (asks_for_permission() || offers_retry()) && cancel_button_rect(primary).contains(m_mouse);
			const bool on_button = primary.contains(m_mouse) || on_back;

			return on_button ? CursorKind::HAND : CursorKind::ARROW;
		}

		case EDIT_ACCOUNT: {
			return form_cursor(layout);
		}
	}

	return CursorKind::ARROW;
}

auto AccountModal::draw_chrome(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const RoundnessScope corners{controls::K_POPUP_ROUNDNESS};

	const Game&       game         = m_library->games[*m_list.m_game];
	const Rect        header       = t_layout.header;
	const Rect        sheet        = Rect{header.x, header.bottom(), header.w, t_layout.inner.bottom() - header.bottom()};
	const bool        docked       = is_docked();
	const float       radius       = docked ? 0.0f : K_PANEL_RADIUS;
	const float       inner        = docked ? 0.0f : std::max(0.0f, K_PANEL_RADIUS - K_PANEL_BORDER);
	const CornerRadii header_radii = rounded(inner, inner, 0.0f, 0.0f);
	const CornerRadii sheet_radii  = rounded(0.0f, 0.0f, inner, inner);

	if (!docked) {
		draw_shadow_around(t_draw_list, t_layout.panel, m_open_amount);
	}

	controls::draw_glass(t_draw_list, sheet, sheet_radii, controls::GlassSurface::SHEET, t_alpha, false);

	if (game.banner != nullptr) {
		const UvRect crop = cover_uv_from(header.w / header.h, game.banner->aspect(), game.banner_focus_y);
		t_draw_list->add_image(header, game.banner, faded(K_COLOR_ON_ART, t_alpha), header_radii, crop);
	} else {
		t_draw_list->add_rounded_rect(header, header_radii, faded(game.accent, t_alpha));
	}

	t_draw_list->add_rounded_outline(t_layout.panel, rounded(radius), K_PANEL_BORDER, faded(g_theme.border, t_alpha));
}

auto AccountModal::draw_header(DrawList* t_draw_list, Rect t_header, u8 t_alpha) -> void
{
	float tools_x = t_header.right() - K_HEADER_INSET;

	if (m_mode == Mode::ACCOUNT_LIST) {
		const Rect search = search_rect(t_header);
		tools_x           = search.w > 0.0f ? search.x : add_button_rect(t_header).x;
	} else if (m_mode == Mode::EDIT_ACCOUNT) {
		tools_x = back_button_rect(t_header).x;
	}

	const float text_x = t_header.x + K_HEADER_INSET + header_shape(m_mode == Mode::LOGIN_PROGRESS).icon_size + K_HEADER_ICON_GAP;

	draw_header_fade(t_draw_list, t_header, t_alpha);
	draw_header_title(t_draw_list, t_header, std::max(0.0f, tools_x - K_TITLE_GAP - text_x), t_alpha);
	draw_header_tools(t_draw_list, t_header, t_alpha);
}

auto AccountModal::draw_header_fade(DrawList* t_draw_list, Rect t_header, u8 t_alpha) const -> void
{
	const RoundnessScope corners{controls::K_POPUP_ROUNDNESS};

	const float inner = is_docked() ? 0.0f : std::max(0.0f, K_PANEL_RADIUS - K_PANEL_BORDER);
	const float top   = t_header.y + std::max(t_header.h * K_FADE_START_SHARE, scaled_radius(inner));
	const float depth = t_header.bottom() - top;
	const Rect  below{t_header.x, top, t_header.w, depth};
	const Rect  side{t_header.x, top, t_header.w * K_SIDE_FADE_SHARE, depth};
	const Color clear = with_alpha(g_theme.popup, 0);
	const Color shade = faded(with_alpha(g_theme.popup, K_SIDE_FADE_ALPHA), t_alpha);
	const Color solid = faded(g_theme.popup, t_alpha);

	t_draw_list->add_gradient(side, clear, clear, shade, clear);
	t_draw_list->add_gradient(below, clear, clear, solid, solid);
}

auto AccountModal::draw_header_title(DrawList* t_draw_list, Rect t_header, float t_room, u8 t_alpha) const -> void
{
	const bool         logging_in = m_mode == Mode::LOGIN_PROGRESS;
	const HeaderShape& shape      = header_shape(logging_in);
	const Font&        title      = logging_in ? m_fonts->body : m_fonts->title;
	const Font&        secondary  = m_fonts->secondary;
	const Game&        game       = m_library->games[*m_list.m_game];
	const float        icon_y     = t_header.bottom() - shape.bottom_inset - shape.icon_size;
	const Rect         icon{t_header.x + K_HEADER_INSET, icon_y, shape.icon_size, shape.icon_size};

	controls::draw_popup_shadow(t_draw_list, icon, shape.icon_radius, t_alpha / 255.0f);
	draw_game_icon(t_draw_list, game, icon, shape.icon_radius, t_alpha);

	std::string_view heading = game.title;
	if (m_mode == Mode::EDIT_ACCOUNT) {
		heading = m_form.m_account ? "Edit account" : "Add account";
	}

	const std::string_view detail = m_mode == Mode::LOGIN_PROGRESS ? login_detail() : std::string_view{};
	const float            block  = detail.empty() ? title.line_height() : title.line_height() + K_HEADER_LINE_GAP + secondary.line_height();
	const float            top    = icon.center().y - block * 0.5f;
	const float            text_x = icon.right() + K_HEADER_ICON_GAP;
	const Vec2             heading_baseline{text_x, top + title.ascent};
	const Vec2             detail_baseline{text_x, top + title.line_height() + K_HEADER_LINE_GAP + secondary.ascent};

	draw_text_truncated(t_draw_list, title, heading_baseline, heading, t_room, faded(g_theme.text, t_alpha));
	draw_text_truncated(t_draw_list, secondary, detail_baseline, detail, t_room, faded(g_theme.text_dim, t_alpha));
}

auto AccountModal::draw_header_tools(DrawList* t_draw_list, Rect t_header, u8 t_alpha) -> void
{
	if (m_mode == Mode::LOGIN_PROGRESS) return;

	const RoundnessScope exact{K_EXACT_ROUNDNESS};

	const Font& secondary  = m_fonts->secondary;
	const Rect  close      = close_button_rect(t_header);
	const float icon_inset = (K_CLOSE_SIZE - K_CLOSE_ICON_SIZE) * 0.5f;

	controls::draw_glass_control(t_draw_list, close, K_CLOSE_SIZE * 0.5f, close.contains(m_mouse), t_alpha);
	t_draw_list->add_image(close.inset(icon_inset), m_assets->texture(Asset::ICON_CLOSE), faded(g_theme.text, t_alpha));

	if (m_mode == Mode::EDIT_ACCOUNT) {
		const Rect back = back_button_rect(t_header);
		controls::draw_tool_button(t_draw_list, secondary, back, m_assets->texture(Asset::ICON_ARROW_BACK), K_BACK_LABEL, back.contains(m_mouse), t_alpha);
		return;
	}

	const Rect add = add_button_rect(t_header);
	controls::draw_tool_button(t_draw_list, secondary, add, m_assets->texture(Asset::ICON_ADD), K_ADD_LABEL, add.contains(m_mouse), t_alpha);

	const Rect search = search_rect(t_header);
	if (search.w <= 0.0f) return;

	const bool search_lit = m_search.m_focused || search.contains(m_mouse);
	controls::draw_glass_control(t_draw_list, search, search.h * 0.5f, search_lit, t_alpha);
	controls::draw_search_contents(t_draw_list, secondary, search, K_SEARCH_INSET, &m_search, m_mouse, m_settings->accent, t_alpha);
}

auto AccountModal::draw_account_row(DrawList* t_draw_list, Rect t_row, const Account& t_account, bool t_raised, bool t_selected, float t_hover, u8 t_alpha) const -> void
{
	const bool  interactive = !m_list.m_drag.lifted && !t_raised;
	const float hover       = t_raised ? 0.0f : t_hover;
	const Color accent      = m_settings->accent;

	if (t_raised && m_list.m_lift > 0.0f) {
		const auto lift_alpha = static_cast<u8>(t_alpha * m_list.m_lift);
		t_draw_list->add_bordered_rect(t_row, rounded(K_ROW_RADIUS), faded(g_theme.popup, lift_alpha), faded(g_theme.border, lift_alpha), 1.0f);
	}

	if (t_selected) {
		const Color picked = with_alpha(accent, static_cast<u8>(K_SELECTED_ALPHA * t_alpha / 255.0f));
		t_draw_list->add_rounded_rect(t_row, rounded(K_ROW_RADIUS), picked);
	}

	if (hover > 0.0f) {
		const Color glow = faded(controls::glass_highlight(hover * K_ROW_HOVER_SHARE), t_alpha);
		t_draw_list->add_rounded_rect(t_row, rounded(K_ROW_RADIUS), glow);
	}

	const Font&   body      = m_fonts->body;
	const Font&   secondary = m_fonts->secondary;
	const RowText text      = row_text(t_row, t_account);

	if (shows_profiles()) {
		const float avatar_y = snapped_to_pixel(t_row.center().y - K_AVATAR_SIZE * 0.5f);
		const Rect  avatar{t_row.x + K_ROW_PADDING_X, avatar_y, K_AVATAR_SIZE, K_AVATAR_SIZE};
		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, avatar, t_account, ranked_game(), g_theme.popup, t_alpha);
	}

	if (shows_profiles()) {
		account_badges::draw_name(t_draw_list, body, text.name, text.room, t_account, g_theme.text, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, body, text.name, t_account.username, text.room, faded(g_theme.text, t_alpha));
	}

	if (shows_profiles()) {
		const bool  on_link = interactive && riot_id_link_rect(t_row, t_account).contains(m_mouse);
		const Color link    = on_link ? hovered(accent) : accent;
		account_badges::draw_subline(t_draw_list, secondary, text.details, text.room, t_account, ranked_game(), link, t_alpha);
	} else if (t_account.note[0] != '\0' || t_account.last_played[*m_list.m_game] != 0) {
		controls::draw_account_details(t_draw_list, secondary, text.details, text.room, t_account, *m_list.m_game, t_alpha);
	}

	if (shows_ranks()) {
		account_badges::draw_rank_cell(t_draw_list, m_assets, m_fonts, rank_cell_rect(t_row), t_account, ranked_game(), t_alpha);
	}

	if (t_account.region[0] != '\0') {
		controls::draw_region_chip(t_draw_list, secondary, region_x(t_row), t_row.center().y, t_account.region, t_alpha);
	}

	const Rect favorite         = favorite_button_rect(t_row);
	const bool favorite_hovered = interactive && favorite.contains(m_mouse);
	const Rect favorite_icon    = favorite.inset(K_ROW_ICON_INSET);
	const auto shown            = static_cast<u8>(t_alpha * hover);

	if (favorite_hovered) {
		controls::draw_circular_hover(t_draw_list, favorite, g_theme.shadow, g_theme.control_hover, t_alpha);
	}

	if (t_account.favorite) {
		controls::draw_favorite(t_draw_list, m_assets, favorite_icon, true, faded(accent, t_alpha));
	} else if (hover > 0.0f) {
		const Color outline = favorite_hovered ? g_theme.text : g_theme.text_faint;
		controls::draw_favorite(t_draw_list, m_assets, favorite_icon, false, faded(outline, shown));
	}

	if (hover <= 0.0f) return;

	const Vec2  slide{snapped_to_pixel((1.0f - hover) * K_PILL_SLIDE), 0.0f};
	const Rect  pill    = login_button_rect(t_row).moved(slide);
	const bool  on_pill = interactive && pill.contains(m_mouse);
	const Color fill    = on_pill ? hovered(accent) : accent;
	const Color ink     = faded(controls::contrasting_theme_text(accent), shown);

	t_draw_list->add_rounded_rect(pill, rounded(K_PILL_RADIUS), faded(fill, shown));
	draw_text_centered(t_draw_list, secondary, pill, K_LOGIN_LABEL, ink);
}

auto AccountModal::draw_account_list(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const ListLayout list = list_layout(t_layout);

	if (list.accounts.count > 0) {
		draw_account_rows(t_draw_list, t_layout, list, t_alpha);
	} else if (m_search.value().empty()) {
		controls::draw_empty_message(t_draw_list, m_fonts->body, m_fonts->secondary, list.area, K_EMPTY_TITLE, "", t_alpha);
	} else {
		controls::draw_empty_message(t_draw_list, m_fonts->body, m_fonts->secondary, list.area, K_NO_MATCHES_TITLE, K_NO_MATCHES_HINT, t_alpha);
	}

	const float scrolled = std::clamp(m_rows_scroll.offset() / K_SCROLLED_LINE_DISTANCE, 0.0f, 1.0f);
	if (scrolled > 0.0f) {
		const Rect hairline{list.area.x, list.area.y, list.area.w, 1.0f};
		t_draw_list->add_rect(hairline, faded(g_theme.separator, static_cast<u8>(t_alpha * scrolled)));
	}
}

auto AccountModal::draw_account_rows(DrawList* t_draw_list, const Layout& t_layout, const ListLayout& t_list, u8 t_alpha) -> void
{
	const RowSet& raised = m_list.m_drag.lifted ? m_list.m_drag.rows : m_list.m_raised;

	t_draw_list->push_clip(t_list.area);

	for (const u32 row : std::views::iota(0u, t_list.accounts.count)) {
		if (raised[row]) continue;

		const Rect rect = row_rect(t_layout, t_list, row);
		if (!rect.overlaps_vertically(t_list.area)) continue;

		const Account& account = *m_library->account(t_list.accounts.refs[row]);
		draw_account_row(t_draw_list, rect, account, false, m_list.m_selection.contains(row), m_list.m_hover[row], t_alpha);
	}

	// Lifted rows go on top, with all their shadows first so none falls across another lifted row.
	const float shadow = m_list.m_lift * t_alpha / 255.0f;
	const float growth = m_list.lifted_scale();

	if (m_list.m_lift > 0.0f) {
		for (const u32 row : std::views::iota(0u, t_list.accounts.count)) {
			if (!raised[row]) continue;

			const Rect rect = row_rect_at(t_layout, t_list, raised_top(t_list, row));
			controls::draw_popup_shadow(t_draw_list, rect.centered(rect.w * growth, rect.h * growth), K_ROW_RADIUS, shadow);
		}
	}

	for (const u32 row : std::views::iota(0u, t_list.accounts.count)) {
		if (!raised[row]) continue;

		const Rect     rect    = row_rect_at(t_layout, t_list, raised_top(t_list, row));
		const Account& account = *m_library->account(t_list.accounts.refs[row]);

		t_draw_list->push_scale(rect.center(), growth);
		draw_account_row(t_draw_list, rect, account, true, m_list.m_selection.contains(row), 0.0f, t_alpha);
		t_draw_list->pop_scale();
	}

	t_draw_list->pop_clip();

	m_rows_scroll.draw(t_draw_list, t_list.scroll, m_mouse, t_alpha);

	if (m_list.m_selection.box_shown()) {
		const Rect box = m_list.m_selection.box_rect(list_to_screen(t_list, 0.0f));

		t_draw_list->push_clip(t_list.area);
		controls::draw_marquee(t_draw_list, box, m_settings->accent, t_alpha);
		t_draw_list->pop_clip();
	}
}

auto AccountModal::login_account() const -> const Account*
{
	return m_session->m_shown_account ? m_library->find_account(*m_session->m_shown_account) : nullptr;
}

auto AccountModal::shows_login_rank(const Account& t_account) const -> bool
{
	using account_badges::Standing;

	const Game& game = m_library->games[m_session->m_shown_game];
	if (!account_badges::has_ranks(game)) return false;

	const Standing state = account_badges::standing(t_account, account_badges::ranked_game(game));
	return state == Standing::RANKED || state == Standing::UNRANKED;
}

auto AccountModal::login_icon_size(const Account& t_account, RankedGame t_ranked) const -> float
{
	return account_badges::frame_image(t_account, t_ranked, account_badges::FrameSize::FULL) ? K_LOGIN_FRAMED_ICON : K_LOGIN_AVATAR_SIZE;
}

auto AccountModal::login_identity_height() const -> float
{
	const Account* account = login_account();
	if (account == nullptr) return 0.0f;

	const RankedGame                 ranked = account_badges::ranked_game(m_library->games[m_session->m_shown_game]);
	const account_badges::FrameReach reach  = account_badges::frame_reach(*account, ranked, login_icon_size(*account, ranked));
	const float                      chips  = shows_login_rank(*account) ? K_LOGIN_CHIPS_GAP + K_CHIP_HEIGHT : 0.0f;

	return std::ceil(reach.up + reach.down) + K_LOGIN_NAME_GAP + m_fonts->title.line_height() + chips;
}

auto AccountModal::login_message_lines(float t_width, std::span<std::string_view> t_lines) const -> u32
{
	if (!m_session->is_finished()) return 0;
	if (login_steps::outcome_state(m_session->stage(), m_session->timeline(), WatchClock::now()) == StepState::DONE) return 0;

	return wrap_text(m_fonts->secondary, m_session->m_status, t_width, t_lines);
}

auto AccountModal::draw_login_progress(DrawList* t_draw_list, Rect t_main, u8 t_alpha) const -> void
{
	const float card_width    = std::min(t_main.w - K_CONTENT_PADDING * 2.0f, K_STEPS_CARD_WIDTH);
	const float message_width = card_width - K_STEPS_CARD_PADDING.x * 2.0f - K_STEP_MARK_SIZE - K_STEP_LABEL_GAP;

	std::string_view lines[K_MAX_MESSAGE_LINES];
	const u32        line_count = login_message_lines(message_width, lines);
	const float      message    = line_count > 0 ? message_height(m_fonts->secondary, line_count) * m_session->m_outcome : 0.0f;
	const float      rows       = K_STEP_ROW_HEIGHT * static_cast<float>(m_session->timeline().step_count());
	const float      identity   = login_identity_height();
	const float      card_gap   = identity > 0.0f ? K_STEPS_CARD_GAP : 0.0f;
	const float      card_h     = K_STEPS_CARD_PADDING.y * 2.0f + rows + message;
	const float      block      = identity + card_gap + card_h;
	const float      top        = std::max(t_main.y + K_CONTENT_PADDING, snapped_to_pixel(t_main.center().y - block * 0.5f));
	const Rect       card{snapped_to_pixel(t_main.center().x - card_width * 0.5f), top + identity + card_gap, card_width, card_h};

	t_draw_list->push_clip(t_main);
	draw_login_identity(t_draw_list, t_main.center().x, top, t_main.w - K_CONTENT_PADDING * 2.0f, t_alpha);
	draw_login_steps(t_draw_list, card, std::span{lines, line_count}, t_alpha);
	t_draw_list->pop_clip();
}

auto AccountModal::draw_login_identity(DrawList* t_draw_list, float t_center_x, float t_top, float t_room, u8 t_alpha) const -> void
{
	const Account* account = login_account();
	if (account == nullptr) return;

	const Font&                      title  = m_fonts->title;
	const RankedGame                 ranked = account_badges::ranked_game(m_library->games[m_session->m_shown_game]);
	const QueueRank*                 rank   = shows_login_rank(*account) ? &account->stats.main_rank(ranked) : nullptr;
	const float                      icon   = login_icon_size(*account, ranked);
	const account_badges::FrameReach reach  = account_badges::frame_reach(*account, ranked, icon);
	const float                      center = t_top + reach.up;
	const Rect                       avatar{snapped_to_pixel(t_center_x - icon * 0.5f), snapped_to_pixel(center - icon * 0.5f), icon, icon};
	const float                      name_top   = t_top + std::ceil(reach.up + reach.down) + K_LOGIN_NAME_GAP;
	const float                      name_width = std::min(account_badges::name_width(title, *account), t_room);
	const Vec2                       name_baseline{snapped_to_pixel(t_center_x - name_width * 0.5f), name_top + title.ascent};

	if (account_badges::frame_image(*account, ranked, account_badges::FrameSize::FULL)) {
		account_badges::draw_framed_avatar(t_draw_list, m_assets, m_fonts->caption, avatar, *account, ranked, account_badges::FrameSize::FULL, g_theme.popup, t_alpha);
	} else {
		draw_login_avatar(t_draw_list, avatar, *account, ranked, rank, t_alpha);
	}

	account_badges::draw_name(t_draw_list, title, name_baseline, t_room, *account, g_theme.text, t_alpha);

	if (rank != nullptr) {
		draw_login_chips(t_draw_list, t_center_x, name_top + title.line_height() + K_LOGIN_CHIPS_GAP, ranked, *rank, t_alpha);
	}
}

auto AccountModal::draw_login_avatar(DrawList* t_draw_list, Rect t_avatar, const Account& t_account, RankedGame t_ranked, const QueueRank* t_rank, u8 t_alpha) const -> void
{
	const RoundnessScope exact{K_EXACT_ROUNDNESS};

	const std::optional<Color> tier  = t_rank != nullptr ? account_badges::tier_color(t_rank->tier) : std::nullopt;
	const Rect                 ring  = t_avatar.inset(-(K_LOGIN_RING_GAP + K_LOGIN_RING_THICKNESS));
	const Color                popup = faded(g_theme.popup, t_alpha);
	const Color                edge  = faded(g_theme.border, t_alpha);

	controls::draw_popup_shadow(t_draw_list, ring, ring.w * 0.5f, t_alpha / 255.0f);
	t_draw_list->add_rounded_rect(ring, rounded(ring.w * 0.5f), popup);
	t_draw_list->add_rounded_outline(ring, rounded(ring.w * 0.5f), K_LOGIN_RING_THICKNESS, faded(with_alpha(tier.value_or(g_theme.border), to_alpha(K_LOGIN_RING_OPACITY)), t_alpha));
	account_badges::draw_face(t_draw_list, m_assets, t_avatar, t_account, t_ranked, t_alpha);

	const u32 level = t_account.stats.level_in(t_ranked);
	if (!account_badges::has_blank_face(t_account, t_ranked) && level > 0) {
		const Font&            caption = m_fonts->caption;
		char                   digits[16];
		const std::string_view label = format_into(digits, "{}", level);
		const float            width = std::ceil(text_width(caption, label) + K_LOGIN_LEVEL_PADDING_X * 2.0f);
		const Rect             pill{snapped_to_pixel(t_avatar.center().x - width * 0.5f), t_avatar.bottom() + K_LOGIN_LEVEL_DROP - K_LOGIN_LEVEL_HEIGHT, width, K_LOGIN_LEVEL_HEIGHT};

		t_draw_list->add_rounded_rect(pill, rounded(pill.h * 0.5f), popup);
		t_draw_list->add_rounded_outline(pill, rounded(pill.h * 0.5f), 1.0f, edge);
		draw_text_centered(t_draw_list, caption, pill, label, faded(g_theme.text_dim, t_alpha));
	}
}

auto AccountModal::draw_login_chips(DrawList* t_draw_list, float t_center_x, float t_top, RankedGame t_ranked, const QueueRank& t_rank, u8 t_alpha) const -> void
{
	const Font&            secondary = m_fonts->secondary;
	const bool             unranked  = t_rank.tier == RankTier::UNRANKED;
	const auto             rate      = t_rank.win_rate_percent();
	const bool             detailed  = !unranked && rate.has_value() && t_ranked != RankedGame::VALORANT;
	char                   tier_text[32];
	char                   lp_text[32];
	char                   rate_text[32];
	const std::string_view tier_name = account_badges::tier_label(t_ranked, t_rank, tier_text);
	const std::string_view lp        = format_into(lp_text, "{} LP", t_rank.lp);
	const std::string_view percent   = detailed ? format_into(rate_text, "{}%", *rate) : std::string_view{};
	const std::string_view outcome   = t_ranked == RankedGame::TFT ? "top 4" : "win rate";
	const float            tier_w    = K_CHIP_CREST_INSET + K_CHIP_CREST_SIZE + K_CHIP_CONTENT_GAP + text_width(secondary, tier_name) + K_CHIP_PADDING_X;
	const float            lp_w      = K_CHIP_PADDING_X * 2.0f + text_width(secondary, lp);
	const float            rate_w    = K_CHIP_PADDING_X * 2.0f + text_width(secondary, percent) + K_CHIP_CONTENT_GAP + text_width(secondary, outcome);
	const float            total     = detailed ? tier_w + K_CHIP_GAP + lp_w + K_CHIP_GAP + rate_w : tier_w;
	const float            left      = snapped_to_pixel(t_center_x - total * 0.5f);
	const Rect             tier_chip{left, t_top, std::ceil(tier_w), K_CHIP_HEIGHT};
	const float            baseline = secondary.centered_baseline(tier_chip);
	const Rect             crest{tier_chip.x + K_CHIP_CREST_INSET, snapped_to_pixel(tier_chip.center().y - K_CHIP_CREST_SIZE * 0.5f), K_CHIP_CREST_SIZE, K_CHIP_CREST_SIZE};
	const u8               crest_alpha = unranked ? static_cast<u8>(t_alpha * K_LOGIN_UNRANKED_OPACITY) : t_alpha;
	const Color            tier_ink    = unranked ? g_theme.text_faint : g_theme.text;

	draw_chip(t_draw_list, tier_chip, t_alpha);
	account_badges::draw_rank_image(t_draw_list, m_assets, crest, account_badges::crest_image(t_ranked, t_rank), crest_alpha);
	draw_text(t_draw_list, secondary, Vec2{crest.right() + K_CHIP_CONTENT_GAP, baseline}, tier_name, faded(tier_ink, t_alpha));

	if (!detailed) return;

	const Rect  lp_chip{tier_chip.right() + K_CHIP_GAP, t_top, std::ceil(lp_w), K_CHIP_HEIGHT};
	const Rect  rate_chip{lp_chip.right() + K_CHIP_GAP, t_top, std::ceil(rate_w), K_CHIP_HEIGHT};
	const float outcome_x = rate_chip.x + K_CHIP_PADDING_X + text_width(secondary, percent) + K_CHIP_CONTENT_GAP;

	draw_chip(t_draw_list, lp_chip, t_alpha);
	draw_chip(t_draw_list, rate_chip, t_alpha);
	draw_text(t_draw_list, secondary, Vec2{lp_chip.x + K_CHIP_PADDING_X, baseline}, lp, faded(g_theme.text, t_alpha));
	draw_text(t_draw_list, secondary, Vec2{rate_chip.x + K_CHIP_PADDING_X, baseline}, percent, faded(g_theme.text, t_alpha));
	draw_text(t_draw_list, secondary, Vec2{outcome_x, baseline}, outcome, faded(g_theme.text_faint, t_alpha));
}

auto AccountModal::draw_login_steps(DrawList* t_draw_list, Rect t_card, std::span<const std::string_view> t_lines, u8 t_alpha) const -> void
{
	const Font&                  secondary  = m_fonts->secondary;
	const Font&                  caption    = m_fonts->caption;
	const Color                  accent     = m_settings->accent;
	const LoginTimeline          timeline   = m_session->timeline();
	const WatchClock::time_point now        = WatchClock::now();
	const u32                    count      = timeline.step_count();
	const StepState              outcome    = login_steps::outcome_state(m_session->stage(), timeline, now);
	const u32                    message_at = message_step(timeline, now, outcome);
	const Rect                   rows       = t_card.inset(K_STEPS_CARD_PADDING.x, K_STEPS_CARD_PADDING.y);
	float                        row_y      = rows.y;

	t_draw_list->add_rounded_rect(t_card, rounded(K_STEPS_CARD_RADIUS), faded(with_alpha(g_theme.text, to_alpha(K_STEPS_CARD_FILL_OPACITY)), t_alpha));
	t_draw_list->add_rounded_outline(t_card, rounded(K_STEPS_CARD_RADIUS), 1.0f, faded(g_theme.separator, t_alpha));
	t_draw_list->push_clip(t_card);

	for (const LoginStep step : each<LoginStep>()) {
		const u32 index = enum_index(step);
		if (index >= count) break;

		const TimedStep timed = timeline.step(step, now);
		const Rect      row{rows.x, row_y, rows.w, K_STEP_ROW_HEIGHT};
		const Rect      mark{row.x, snapped_to_pixel(row.center().y - K_STEP_MARK_SIZE * 0.5f), K_STEP_MARK_SIZE, K_STEP_MARK_SIZE};

		if (index + 1 < count) {
			const StepState next   = timeline.step(static_cast<LoginStep>(index + 1), now).state;
			const bool      joined = timed.state == StepState::DONE && next == StepState::DONE;
			const Color     line   = joined ? with_alpha(g_theme.success, to_alpha(K_STEP_DONE_RAIL_OPACITY)) : with_alpha(g_theme.text, to_alpha(K_STEP_RAIL_OPACITY));
			const Rect      rail{snapped_to_pixel(mark.center().x - K_STEP_RAIL_THICKNESS * 0.5f), mark.bottom(), K_STEP_RAIL_THICKNESS, K_STEP_ROW_HEIGHT - K_STEP_MARK_SIZE};

			t_draw_list->add_rect(rail, faded(line, t_alpha));
		}

		login_steps::draw_mark(t_draw_list, m_assets, mark, timed.state, m_session->m_seconds, accent, g_theme.popup, t_alpha);

		Color label_color = g_theme.text_dim;
		if (timed.state == StepState::WAITING) {
			label_color = g_theme.text_faint;
		} else if (timed.state != StepState::DONE) {
			label_color = g_theme.text;
		}

		char                   time_text[16];
		const std::string_view time       = login_steps::time_label(timed, time_text);
		const Color            time_color = timed.state == StepState::RUNNING ? accent : g_theme.text_faint;
		const float            time_x     = snapped_to_pixel(row.right() - text_width(caption, time));
		const float            label_x    = mark.right() + K_STEP_LABEL_GAP;

		draw_text_truncated(t_draw_list, secondary, Vec2{label_x, secondary.centered_baseline(row)}, step_label(step, timed.state), time_x - K_STEP_LABEL_GAP - label_x, faded(label_color, t_alpha));
		draw_text(t_draw_list, caption, Vec2{time_x, caption.centered_baseline(row)}, time, faded(time_color, t_alpha));

		row_y = row.bottom();

		if (index == message_at && !t_lines.empty()) {
			const float outcome_amount = m_session->m_outcome;
			const Color ink            = outcome == StepState::FAILED ? mix(g_theme.error, g_theme.text, K_ERROR_TEXT_MIX) : g_theme.text_dim;
			float       baseline       = row_y - K_MESSAGE_RISE + secondary.ascent;

			for (const std::string_view line : t_lines) {
				draw_text(t_draw_list, secondary, Vec2{label_x, baseline}, line, faded(ink, static_cast<u8>(t_alpha * outcome_amount)));
				baseline += secondary.line_height();
			}

			row_y += message_height(secondary, static_cast<u32>(t_lines.size())) * outcome_amount;
		}
	}

	t_draw_list->pop_clip();
}

auto AccountModal::draw_form(DrawList* t_draw_list, Rect t_main, u8 t_alpha) -> void
{
	const FormLayout form        = form_layout(t_main);
	const bool       region_open = m_region_list.m_open;
	const Vec2       pointer     = region_open || !t_main.contains(m_mouse) ? Vec2{-1.0f, -1.0f} : m_mouse;

	t_draw_list->push_clip(t_main);
	m_form_view.draw(t_draw_list, &m_form, form, m_library->games[*m_list.m_game], pointer, region_open, t_alpha);
	t_draw_list->pop_clip();

	m_form_scroll.draw(t_draw_list, form_scroll(t_main, form), m_mouse, t_alpha);
}

auto AccountModal::draw_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void
{
	if (t_footer.h <= 0.0f) return;

	const Rect top_line{t_footer.x, t_footer.y, t_footer.w, 1.0f};
	t_draw_list->add_rect(top_line, faded(g_theme.separator, t_alpha));

	if (m_mode == Mode::ACCOUNT_LIST) {
		draw_list_footer(t_draw_list, t_footer, t_alpha);
		return;
	}

	if (m_mode == Mode::EDIT_ACCOUNT) {
		m_form_view.draw_buttons(t_draw_list, m_form, form_buttons(t_footer), m_mouse, t_alpha);
		return;
	}

	draw_login_footer(t_draw_list, t_footer, t_alpha);
}

auto AccountModal::draw_login_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void
{
	const Font& body            = m_fonts->body;
	const Font& secondary       = m_fonts->secondary;
	const Color accent          = m_settings->accent;
	const Rect  primary         = primary_button_rect(t_footer);
	const bool  primary_hovered = primary.contains(m_mouse);

	if (asks_for_permission() || offers_retry()) {
		const Rect             back         = cancel_button_rect(primary);
		const bool             back_hovered = back.contains(m_mouse);
		const std::string_view label        = asks_for_permission() ? K_PERMISSION_BUTTON_LABEL : K_RETRY_LABEL;

		controls::draw_button(t_draw_list, body, primary, label, controls::ButtonStyle::ACCENT, accent, true, primary_hovered, t_alpha);
		controls::draw_button(t_draw_list, body, back, K_BACK_LABEL, controls::ButtonStyle::GHOST, accent, true, back_hovered, t_alpha);
		return;
	}

	if (m_session->is_finished()) {
		controls::draw_button(t_draw_list, body, primary, K_BACK_LABEL, controls::ButtonStyle::NEUTRAL, accent, true, primary_hovered, t_alpha);
		return;
	}

	const float cap   = controls::keycap_height(secondary);
	const float cap_y = snapped_to_pixel(t_footer.center().y - cap * 0.5f);
	const float width = controls::keycap_width(secondary, "Esc");
	const Rect  keycap{t_footer.x + K_CONTENT_PADDING, cap_y, width, cap};
	const Vec2  hint_baseline{keycap.right() + K_HINT_KEY_GAP, secondary.centered_baseline(keycap)};

	controls::draw_keycap(t_draw_list, secondary, keycap, "Esc", g_theme.surface, t_alpha);
	draw_text(t_draw_list, secondary, hint_baseline, "cancel", faded(g_theme.text_faint, t_alpha));
	controls::draw_button(t_draw_list, body, primary, "Cancel", controls::ButtonStyle::GHOST, accent, true, primary_hovered, t_alpha);
}

auto AccountModal::draw_list_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const float baseline  = secondary.centered_baseline(t_footer);
	const Color faint     = faded(g_theme.text_faint, t_alpha);

	if (m_list.shows_every_account() && m_list.rows().count > 1) {
		const float icon_y = snapped_to_pixel(t_footer.center().y - K_DRAG_HINT_SIZE * 0.5f);
		const Rect  icon{t_footer.x + K_CONTENT_PADDING, icon_y, K_DRAG_HINT_SIZE, K_DRAG_HINT_SIZE};
		const float chevron_x = icon.center().x - K_DRAG_HINT_CHEVRON.x * 0.5f;
		const Rect  up{chevron_x, icon.y + K_DRAG_HINT_INSET, K_DRAG_HINT_CHEVRON.x, K_DRAG_HINT_CHEVRON.y};
		const Rect  down{chevron_x, icon.bottom() - K_DRAG_HINT_INSET - K_DRAG_HINT_CHEVRON.y, K_DRAG_HINT_CHEVRON.x, K_DRAG_HINT_CHEVRON.y};
		const Vec2  hint_baseline{icon.right() + K_DRAG_HINT_GAP, baseline};

		controls::draw_chevron(t_draw_list, up, true, faint);
		controls::draw_chevron(t_draw_list, down, false, faint);
		draw_text(t_draw_list, secondary, hint_baseline, K_DRAG_HINT, faint);
	}

	const Rect pill = sync_pill_rect(t_footer);
	if (pill.w <= 0.0f) return;

	char                     label[48];
	const controls::SyncPill state{sync_label(label), controls::SyncPillSurface::OUTLINED, pill.contains(m_mouse), m_refreshing, m_sync_spin.turn};

	controls::draw_sync_pill(t_draw_list, m_assets, secondary, pill, state, m_settings->accent, t_alpha);
}

auto AccountModal::draw(DrawList* t_draw_list) -> void
{
	PULSAR_PROFILE_SCOPE("AccountModal.Draw");

	if (m_open_amount <= 0.001f || !m_list.has_game()) return;

	const u8   alpha  = to_alpha(m_open_amount);
	const Vec2 window = m_window->size();
	const bool docked = is_docked();

	if (!docked) {
		const Rect whole_window{0.0f, 0.0f, window.x, window.y};
		controls::draw_popup_backdrop(t_draw_list, whole_window, m_open_amount);
	}

	const Layout layout = this->layout();
	const float  scale  = docked ? 1.0f : K_PANEL_CLOSED_SCALE + (1.0f - K_PANEL_CLOSED_SCALE) * m_open_amount;

	t_draw_list->push_scale(layout.panel.center(), scale);
	draw_chrome(t_draw_list, layout, alpha);

	switch (m_mode) {
		using enum Mode;

		case ACCOUNT_LIST: {
			draw_account_list(t_draw_list, layout, alpha);
			break;
		}

		case LOGIN_PROGRESS: {
			draw_login_progress(t_draw_list, layout.main_column, alpha);
			break;
		}

		case EDIT_ACCOUNT: {
			draw_form(t_draw_list, layout.main_column, alpha);
			break;
		}
	}

	draw_header(t_draw_list, layout.header, alpha);
	draw_footer(t_draw_list, layout.footer, alpha);

	if (m_mode == Mode::EDIT_ACCOUNT) {
		m_region_list.draw(t_draw_list, m_mouse);
	}

	m_tooltip.draw(t_draw_list, m_fonts, layout.panel, alpha);
	t_draw_list->pop_scale();
}
