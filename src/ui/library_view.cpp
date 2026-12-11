#include "ui/library_view.h"

#include <algorithm>
#include <cmath>
#include <numbers>
#include <ctime>
#include <ranges>
#include <span>
#include <utility>

#include "core/animation.h"
#include "core/regions.h"
#include "core/settings.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "ui/account_badges.h"
#include "ui/controls.h"
#include "ui/login_session.h"
#include "ui/text.h"
#include "ui/theme.h"
#include "ui/toasts.h"

namespace {
constexpr float K_PADDING_X          = 36.0f;
constexpr float K_HEAD_TOP           = 22.0f;
constexpr float K_TOOLBAR_GAP        = 18.0f;
constexpr float K_BODY_GAP           = 18.0f;
constexpr float K_PADDING_BOTTOM     = 28.0f;
constexpr float K_TITLE_GAP          = 16.0f;
constexpr float K_CONTROL_HEIGHT     = 32.0f;
constexpr float K_CONTROL_GAP        = 6.0f;
constexpr float K_CONTROL_RADIUS     = 3.0f;
constexpr float K_HEAD_BUTTON_GAP    = 8.0f;
constexpr float K_BUTTON_PAD_X       = 13.0f;
constexpr float K_BUTTON_ICON        = 14.0f;
constexpr float K_BUTTON_ICON_GAP    = 7.0f;
constexpr float K_SEARCH_SHARE       = 0.32f;
constexpr float K_SEARCH_MIN         = 160.0f;
constexpr float K_SEARCH_MAX         = 300.0f;
constexpr float K_SEARCH_INSET       = 10.0f;
constexpr float K_FILTER_PAD_LEFT    = 11.0f;
constexpr float K_FILTER_PAD_RIGHT   = 9.0f;
constexpr float K_FILTER_WORD_GAP    = 5.0f;
constexpr float K_FILTER_CHEVRON_GAP = 7.0f;
constexpr Vec2  K_FILTER_CHEVRON{8.0f, 4.0f};
constexpr float K_FILTER_SET_TINT      = 0.14f;
constexpr float K_VIEW_BUTTON          = 32.0f;
constexpr float K_VIEW_ICON            = 15.0f;
constexpr float K_VIEW_INSET           = 3.0f;
constexpr float K_VIEW_ON_SHARE        = 0.12f;
constexpr float K_TOP_SHADE_HEIGHT     = 64.0f;
constexpr float K_TOP_SHADE_SHARE      = 0.6f;
constexpr float K_CONTROL_SHADOW_DROP  = 2.0f;
constexpr float K_CONTROL_SHADOW_BLUR  = 10.0f;
constexpr float K_CONTROL_SHADOW_SHARE = 0.3f;
constexpr float K_LIFT_SHARE           = 0.04f;
constexpr float K_LIFT_STRONG          = 0.08f;
constexpr float K_HAIR                 = 0.07f;
constexpr float K_HAIR_STRONG          = 0.12f;
constexpr float K_FOCUS_BORDER         = 1.5f;
constexpr float K_FOCUS_GLOW_BLUR      = 8.0f;
constexpr float K_FOCUS_GLOW_SHARE     = 0.24f;
constexpr float K_CHEVRON_SHARE        = 0.7f;
constexpr float K_HOVER_EASE_RATE      = 18.0f;
constexpr float K_REGION_TRACKING      = 0.7f;
constexpr float K_TIER_TRACKING        = 0.8f;
constexpr float K_HEADING_TRACKING     = 0.9f;
constexpr float K_RANK_MENU_WIDTH      = 180.0f;
constexpr float K_CHOICE_MENU_WIDTH    = 160.0f;
constexpr Vec2  K_MENU_EMBLEM{22.0f, 22.0f};

constexpr float K_ART_HEIGHT_SHARE  = 0.56f;
constexpr float K_ART_MIN_HEIGHT    = 300.0f;
constexpr float K_ART_OPACITY       = 0.58f;
constexpr float K_ART_LIGHT_OPACITY = 0.42f;
constexpr float K_ART_MID_STOP      = 0.45f;
constexpr float K_ART_MID_MASK      = 0.7f;
constexpr float K_ART_SIDE_STOP     = 0.55f;
constexpr float K_ART_SIDE_SHADE    = 0.75f;
constexpr float K_ART_COLUMNS[]{0.0f, 0.1375f, 0.275f, 0.4125f, 0.55f, 1.0f};
constexpr float K_ART_ROWS[]{0.0f, 0.1125f, 0.225f, 0.3375f, 0.45f, 0.5875f, 0.725f, 0.8625f, 1.0f};
constexpr float K_BANNER_WHEEL_STEP  = 40.0f;
constexpr float K_BANNER_EDIT_BORDER = 2.0f;

constexpr float K_CARD_MIN_WIDTH  = 210.0f;
constexpr float K_CARD_GAP        = 12.0f;
constexpr float K_CARD_RADIUS     = 4.0f;
constexpr float K_CARD_INSET      = 12.0f;
constexpr float K_CARD_TEXT_INSET = 14.0f;
constexpr float K_CARD_BOTTOM     = 12.0f;
constexpr Vec2  K_CARD_CORNER{10.0f, 8.0f};
constexpr float K_CARD_CORNER_RIGHT  = 6.0f;
constexpr float K_FRAMED_ICON        = 56.0f;
constexpr float K_PLAIN_ICON         = 62.0f;
constexpr float K_STAGE_TOP_ROOM     = 4.0f;
constexpr float K_STAGE_BOTTOM_ROOM  = 8.0f;
constexpr float K_PLAIN_STAGE_TOP    = 26.0f;
constexpr float K_PLAIN_STAGE_BOTTOM = 22.0f;
constexpr float K_GAME_ICON_RADIUS   = 6.0f;
constexpr float K_NAME_GAP           = 3.0f;
constexpr float K_RANKLINE_GAP       = 14.0f;
constexpr float K_RANKLINE_PADDING   = 10.0f;
constexpr float K_RANKLINE_HEIGHT    = 40.0f;
constexpr float K_LOGIN_GAP          = 12.0f;
constexpr float K_LOGIN_HEIGHT       = 32.0f;
constexpr float K_LOGIN_PAD_X        = 14.0f;
constexpr float K_PLAY_SIZE          = 9.0f;
constexpr float K_PLAY_GAP           = 7.0f;
constexpr float K_TOOL_SIZE          = 26.0f;
constexpr float K_TOOL_ICON          = 14.0f;
constexpr float K_CARD_EMBLEM        = 50.0f;
constexpr float K_LIST_EMBLEM        = 46.0f;
constexpr float K_EMBLEM_BOX         = 40.0f;
constexpr float K_EMBLEM_GAP         = 10.0f;
constexpr float K_UNRANKED_EMBLEM    = 0.6f;
constexpr float K_BLANK_EMBLEM       = 0.35f;
constexpr float K_LINE_GAP           = 4.0f;
constexpr float K_LP_BAR_HEIGHT      = 2.0f;
constexpr float K_LP_BAR_GAP         = 8.0f;
constexpr float K_LP_BAR_MIN         = 30.0f;
constexpr float K_LP_BAR_MAX         = 48.0f;
constexpr float K_LP_GLOW_BLUR       = 8.0f;
constexpr u8    K_LP_GLOW_ALPHA      = 60;
constexpr float K_APEX_BAR_START     = 0.4f;
constexpr float K_APEX_LP_SPAN       = 2500.0f;
constexpr float K_DIVISION_LP        = 100.0f;
constexpr u32   K_GOOD_WIN_RATE      = 55;
constexpr Vec2  K_TIER_PLACEHOLDER{76.0f, 10.0f};
constexpr Vec2  K_LP_PLACEHOLDER{40.0f, 9.0f};

constexpr float K_TABLE_PADDING       = 4.0f;
constexpr float K_EDGE_SHADE          = 0.45f;
constexpr float K_THEAD_HEIGHT        = 34.0f;
constexpr float K_ROW_HEIGHT          = 66.0f;
constexpr float K_ROW_RADIUS          = 3.0f;
constexpr float K_ROW_PAD_LEFT        = 12.0f;
constexpr float K_ROW_PAD_RIGHT       = 10.0f;
constexpr float K_AVATAR_COLUMN       = 46.0f;
constexpr float K_LIST_ICON           = 40.0f;
constexpr float K_ACTION_GAP          = 4.0f;
constexpr float K_COLUMN_GAP          = 14.0f;
constexpr float K_MIN_ACCOUNT_WIDTH   = 140.0f;
constexpr float K_ROOMY_ACCOUNT_WIDTH = 240.0f;
constexpr Vec2  K_SORT_CHEVRON{7.0f, 4.0f};
constexpr float K_SORT_CHEVRON_GAP = 5.0f;

constexpr float K_HIGHLIGHT_INSET_Y = 0.0f;
constexpr float K_SELECTED_ALPHA    = 38.0f;
constexpr u8    K_FLASH_ALPHA       = 46;
constexpr float K_EDITED_OUTLINE    = 1.5f;
constexpr float K_SCROLLBAR_MARGIN  = 4.0f;
constexpr float K_APPEAR_SECONDS    = 0.32f;
constexpr float K_ART_FADE_SECONDS  = 0.5f;
constexpr float K_MAX_APPEAR_STEP   = 1.0f / 30.0f;
constexpr float K_ROW_STAGGER       = 0.06f;
constexpr u32   K_STAGGERED_ROWS    = 6;
constexpr float K_DRAG_THRESHOLD    = 4.0f;
constexpr float K_AUTO_SCROLL_ZONE  = 34.0f;
constexpr float K_AUTO_SCROLL_SPEED = 540.0f;
constexpr float K_FLASH_SECONDS     = 1.2f;
constexpr u32   K_SEARCH_MAX_LENGTH = 64;

constexpr float K_FORM_EASE_RATE       = 16.0f;
constexpr float K_RESHAPE_EASE_RATE    = 18.0f;
constexpr float K_DIALOG_WIDTH         = 580.0f;
constexpr float K_DIALOG_MARGIN        = 24.0f;
constexpr float K_DIALOG_PADDING       = 20.0f;
constexpr float K_DIALOG_RADIUS        = 6.0f;
constexpr float K_DIALOG_RISE          = 8.0f;
constexpr float K_DIALOG_FOOTER_MIN    = 56.0f;
constexpr float K_DIALOG_FOOTER_ROOM   = 34.0f;
constexpr float K_DIALOG_SHADOW_BLUR   = 48.0f;
constexpr float K_MESSAGE_BUTTON_GAP   = 18.0f;
constexpr float K_MESSAGE_BUTTON_PAD_X = 14.0f;
constexpr Color K_COLOR_IMAGE{255, 255, 255, 255};

constexpr std::string_view K_LOGIN_LABEL         = "Log in";
constexpr std::string_view K_CANCEL_LABEL        = "Cancel";
constexpr std::string_view K_ADD_LABEL           = "Add account";
constexpr std::string_view K_SEARCH_PLACEHOLDER  = "Search accounts";
constexpr std::string_view K_RANK_WORD           = "Rank";
constexpr std::string_view K_REGION_WORD         = "Region";
constexpr std::string_view K_SORT_WORD           = "Sort";
constexpr std::string_view K_ALL_WORD            = "All";
constexpr std::string_view K_ALL_RANKS           = "All ranks";
constexpr std::string_view K_ALL_REGIONS         = "All regions";
constexpr std::string_view K_NEVER_PLAYED        = "Never played here";
constexpr std::string_view K_NEVER               = "Never";
constexpr std::string_view K_EMPTY_HINT          = "Add one, or show an account you already have here from its edit dialog.";
constexpr std::string_view K_NO_MATCHES_TITLE    = "No accounts match";
constexpr std::string_view K_NO_MATCHES_HINT     = "Nothing here fits the search and filters.";
constexpr std::string_view K_CLEAR_FILTERS_LABEL = "Clear filters";
constexpr std::string_view K_REPOSITION_HINT     = "Drag to reposition";
constexpr std::string_view K_DONE_LABEL          = "Done";
constexpr std::string_view K_CARDS_TIP           = "Cards";
constexpr std::string_view K_LIST_TIP            = "List";
constexpr std::string_view K_EDIT_TIP            = "Edit";
constexpr std::string_view K_SEPARATOR           = " \xC2\xB7 ";
constexpr std::string_view K_WIDEST_LP           = "1000 LP";

struct ColumnTitle {
	std::string_view title;
	AccountSort      sort;
};

[[nodiscard]] auto rank_text_inset(float t_emblem_size) -> float
{
	return (K_EMBLEM_BOX + t_emblem_size) * 0.5f + K_EMBLEM_GAP;
}

[[nodiscard]] auto eased_out(float t_amount) -> float
{
	return 1.0f - std::pow(1.0f - t_amount, 3.0f);
}

[[nodiscard]] auto scaled_alpha(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * std::clamp(t_amount, 0.0f, 1.0f));
}

[[nodiscard]] auto lift_fill(float t_share) -> Color
{
	return with_alpha(g_theme.text, to_alpha(t_share));
}

[[nodiscard]] auto is_light_theme() -> bool
{
	return luminance(g_theme.window) > luminance(g_theme.text);
}

[[nodiscard]] auto art_opacity() -> float
{
	return is_light_theme() ? K_ART_LIGHT_OPACITY : K_ART_OPACITY;
}

[[nodiscard]] auto eased_in_out(float t_amount) -> float
{
	return t_amount * t_amount * (3.0f - 2.0f * t_amount);
}

[[nodiscard]] auto art_left_under(float t_arriving) -> float
{
	return (1.0f - t_arriving) / (1.0f - art_opacity() * t_arriving);
}

[[nodiscard]] auto combined_art(float t_under, float t_over) -> float
{
	const float opacity = art_opacity();

	return (1.0f - (1.0f - opacity * t_under) * (1.0f - opacity * t_over)) / opacity;
}

[[nodiscard]] auto art_mask(float t_y) -> float
{
	if (t_y <= K_ART_MID_STOP) return 1.0f - (1.0f - K_ART_MID_MASK) * t_y / K_ART_MID_STOP;

	return K_ART_MID_MASK * (1.0f - (t_y - K_ART_MID_STOP) / (1.0f - K_ART_MID_STOP));
}

[[nodiscard]] auto art_side(float t_x) -> float
{
	if (t_x >= K_ART_SIDE_STOP) return 1.0f;

	return 1.0f - K_ART_SIDE_SHADE * (1.0f - t_x / K_ART_SIDE_STOP);
}

[[nodiscard]] auto lp_share(const QueueRank& t_rank) -> float
{
	if (has_divisions(t_rank.tier)) return std::clamp(t_rank.lp / K_DIVISION_LP, 0.0f, 1.0f);

	return std::min(1.0f, K_APEX_BAR_START + t_rank.lp / K_APEX_LP_SPAN);
}

[[nodiscard]] auto on_pixels(Rect t_rect) -> Rect
{
	const float left = snapped_to_pixel(t_rect.x);
	const float top  = snapped_to_pixel(t_rect.y);

	return Rect{left, top, snapped_to_pixel(t_rect.right()) - left, snapped_to_pixel(t_rect.bottom()) - top};
}

[[nodiscard]] auto icon_button_rect(Rect t_area, float t_icon) -> Rect
{
	const Rect icon = t_area.centered(t_icon, t_icon);
	return Rect{snapped_to_pixel(icon.x), snapped_to_pixel(icon.y), t_icon, t_icon};
}

auto draw_play(DrawList* t_draw_list, Vec2 t_left_center, Color t_color) -> void
{
	const float half = K_PLAY_SIZE * 0.5f;
	const Vec2  top{t_left_center.x, t_left_center.y - half};
	const Vec2  bottom{t_left_center.x, t_left_center.y + half};
	const Vec2  tip{t_left_center.x + K_PLAY_SIZE * 0.85f, t_left_center.y};

	t_draw_list->add_triangle(top, tip, bottom, t_color);
}

auto draw_control_shadow(DrawList* t_draw_list, Rect t_rect, u8 t_alpha) -> void
{
	const Rect drop = t_rect.moved(Vec2{0.0f, K_CONTROL_SHADOW_DROP});

	t_draw_list->add_shadow(drop, K_CONTROL_RADIUS, K_CONTROL_SHADOW_BLUR, faded(with_alpha(g_theme.shadow, to_alpha(K_CONTROL_SHADOW_SHARE)), t_alpha));
}

auto draw_quiet_surface(DrawList* t_draw_list, Rect t_rect, float t_hover, u8 t_alpha) -> void
{
	const CornerRadii radii = rounded(K_CONTROL_RADIUS);

	draw_control_shadow(t_draw_list, t_rect, t_alpha);
	controls::draw_glass(t_draw_list, t_rect, radii, controls::GlassSurface::SOFT, t_alpha, false);
	t_draw_list->add_rounded_rect(t_rect, radii, faded(g_theme.control, scaled_alpha(t_alpha, t_hover)));
	t_draw_list->add_rounded_outline(t_rect, radii, 1.0f, faded(lift_fill(K_HAIR_STRONG), t_alpha));
}

auto draw_quiet_button(DrawList* t_draw_list, const Font& t_font, Rect t_button, std::string_view t_label, float t_hover, u8 t_alpha) -> void
{
	draw_quiet_surface(t_draw_list, t_button, t_hover, t_alpha);
	draw_text_centered(t_draw_list, t_font, t_button, t_label, faded(g_theme.text, t_alpha));
}

auto draw_caps(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, std::string_view t_text, float t_tracking, float t_room, Color t_color) -> void
{
	if (tracked_text_width(t_font, t_text, t_tracking) <= t_room) {
		draw_tracked_text(t_draw_list, t_font, t_baseline, t_text, t_tracking, t_color);
	} else {
		draw_text_truncated(t_draw_list, t_font, t_baseline, t_text, t_room, t_color);
	}
}

auto draw_lift(DrawList* t_draw_list, Rect t_rect, float t_share, float t_amount, u8 t_alpha) -> void
{
	if (t_amount <= 0.0f) return;

	t_draw_list->add_rounded_rect(t_rect, rounded(K_CONTROL_RADIUS), faded(lift_fill(t_share), scaled_alpha(t_alpha, t_amount)));
}
}

auto LibraryView::is_row_target(Target t_target) -> bool
{
	switch (t_target) {
		using enum Target;

		case ROW:
		case EDIT:
		case LOGIN:
		case ADD_RIOT_ID: {
			return true;
		}

		default: {
			return false;
		}
	}
}

LibraryView::LibraryView(Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands)
	: m_library(t_library)
	, m_settings(t_settings)
	, m_fonts(t_fonts)
	, m_assets(t_assets)
	, m_toasts(t_toasts)
	, m_session(t_session)
	, m_commands(t_commands)
	, m_list(t_library, t_session, t_toasts, CommandType::UNDO_LIBRARY_DELETE)
	, m_form_view(t_library, t_settings, t_fonts, t_assets)
	, m_region_list(t_fonts, t_assets, t_settings, ListPopupOptions{.empty_message = "No regions"})
	, m_rank_menu(t_fonts, t_assets, t_settings, ListPopupOptions{.min_width = K_RANK_MENU_WIDTH, .preview_size = K_MENU_EMBLEM, .draw_preview = [this](DrawList* t_draw_list, Rect t_preview, u32 t_item, Color, u8 t_alpha) {
																	  if (t_item == 0 || t_item > m_menu_tiers.size()) return;

																	  const std::optional<Asset> emblem = account_badges::emblem_image(ranked_game(), QueueRank{.tier = m_menu_tiers[t_item - 1]});
																	  account_badges::draw_rank_image(t_draw_list, m_assets, t_preview, emblem, t_alpha);
																  }})
	, m_choice_menu(t_fonts, t_assets, t_settings, ListPopupOptions{.min_width = K_CHOICE_MENU_WIDTH})
{
	m_search.set_max_length(K_SEARCH_MAX_LENGTH);
	m_search.m_placeholder = K_SEARCH_PLACEHOLDER;
}

auto LibraryView::filter_target(FilterMenu t_menu) -> Target
{
	switch (t_menu) {
		using enum FilterMenu;

		case RANK: {
			return Target::RANK_FILTER;
		}

		case REGION: {
			return Target::REGION_FILTER;
		}

		case SORT: {
			return Target::SORT_FILTER;
		}

		case NONE: {
			break;
		}
	}

	return Target::NONE;
}

auto LibraryView::hover_amount(Target t_target, u32 t_index) const -> float
{
	return m_target_index[t_target] == t_index ? m_target_hover[t_target] : 0.0f;
}

auto LibraryView::show_game(std::optional<u32> t_game) -> void
{
	if (t_game == m_list.m_game) return;

	if (m_banner_edit) {
		finish_banner_edit(false);
	}

	close_form(false);
	m_list.reset_motion();
	unfocus();

	m_leaving_game = m_list.m_game;
	m_leaving_art  = eased_in_out(m_art_appear);
	m_art_appear   = 0.0f;

	m_list.m_game = t_game;

	if (!m_leaving_game) {
		m_ranked_controls = shows_ranks() ? 1.0f : 0.0f;
		m_table_extent.reset();
	}

	m_list.m_selection.clear();
	m_list.set_query("");
	m_list.m_view = AccountView{.sort = m_settings->account_sort};
	m_search.set_value("");

	m_appear      = 0.0f;
	m_game_appear = 0.0f;
	m_shown_grid.reset();
	m_scroll  = Scrollable{};
	m_pressed = Hit{};
	m_hovered = Hit{};
	m_flash_account.reset();
	m_tooltip.reset();
}

auto LibraryView::set_arrangement(AccountArrangement t_arrangement) -> void
{
	if (t_arrangement == m_arrangement) return;

	cancel_drag();
	close_form(false);
	m_list.reset_motion();
	m_list.m_selection.cancel_box();

	m_arrangement = t_arrangement;
	m_appear      = 0.0f;
	m_table_extent.reset();
	m_shown_grid.reset();
	m_scroll  = Scrollable{};
	m_pressed = Hit{};
	m_hovered = Hit{};
}

auto LibraryView::shown_game() const -> const Game*
{
	return m_list.has_game() ? &m_library->games[*m_list.m_game] : nullptr;
}

auto LibraryView::ranked_game() const -> RankedGame
{
	return account_badges::ranked_game(*shown_game());
}

auto LibraryView::shows_profiles() const -> bool
{
	const Game* game = shown_game();

	return game != nullptr && account_badges::has_profile(*game);
}

auto LibraryView::shows_ranks() const -> bool
{
	const Game* game = shown_game();

	return game != nullptr && account_badges::has_ranks(*game);
}

auto LibraryView::sync_label(char (&t_buffer)[48]) const -> std::string_view
{
	const i64 fetched = account_badges::newest_fetch(*m_library, m_library->visible_accounts(*m_list.m_game), ranked_game());

	return controls::sync_pill_label(fetched, t_buffer);
}

auto LibraryView::shows_cards() const -> bool
{
	return m_arrangement == AccountArrangement::CARDS;
}

auto LibraryView::is_filtered() const -> bool
{
	return !m_list.shows_every_account();
}

auto LibraryView::art_rect() const -> Rect
{
	const Rect  area   = m_art_bounds.w > 0.0f ? m_art_bounds : m_bounds;
	const float height = std::min(area.h, std::max(K_ART_MIN_HEIGHT, area.h * K_ART_HEIGHT_SHARE));

	return Rect{area.x, area.y, area.w, height};
}

auto LibraryView::filter_label(FilterMenu t_menu, char (&t_buffer)[48]) const -> std::string_view
{
	const AccountView& view = m_list.m_view;

	switch (t_menu) {
		using enum FilterMenu;

		case RANK: {
			return view.tier ? tier_name(*view.tier) : K_ALL_WORD;
		}

		case REGION: {
			return view.region[0] != '\0' ? format_into(t_buffer, "{}", view.region) : K_ALL_WORD;
		}

		case SORT: {
			return K_ACCOUNT_SORT_LABELS[view.sort].name;
		}

		case NONE: {
			break;
		}
	}

	return {};
}

auto LibraryView::filter_width(FilterMenu t_menu) const -> float
{
	const Font&            font = m_fonts->secondary;
	const std::string_view words[]{{}, K_RANK_WORD, K_REGION_WORD, K_SORT_WORD};
	char                   buffer[48];

	const float text = text_width(font, words[std::to_underlying(t_menu)]) + K_FILTER_WORD_GAP + text_width(m_fonts->secondary_strong, filter_label(t_menu, buffer));

	return std::ceil(K_FILTER_PAD_LEFT + text + K_FILTER_CHEVRON_GAP + K_FILTER_CHEVRON.x + K_FILTER_PAD_RIGHT);
}

auto LibraryView::toolbar_top(float t_pane_top) const -> float
{
	const float head_height = std::max(m_fonts->display_strong.line_height(), K_CONTROL_HEIGHT);

	return snapped_to_pixel(t_pane_top + K_HEAD_TOP + head_height + K_TOOLBAR_GAP);
}

auto LibraryView::content_top(float t_pane_top) const -> float
{
	return toolbar_top(t_pane_top) + K_CONTROL_HEIGHT + K_BODY_GAP;
}

auto LibraryView::layout() const -> LibraryView::Layout
{
	const Font& title     = m_fonts->display_strong;
	const Font& secondary = m_fonts->secondary;
	const float left      = m_bounds.x + K_PADDING_X;
	const float width     = std::max(0.0f, m_bounds.w - K_PADDING_X * 2.0f);
	const float right     = left + width;

	Layout layout{};

	const float head_height = std::max(title.line_height(), K_CONTROL_HEIGHT);
	const Rect  head{left, m_bounds.y + K_HEAD_TOP, width, head_height};
	const float control_y = snapped_to_pixel(head.center().y - K_CONTROL_HEIGHT * 0.5f);

	layout.title_baseline = Vec2{left, title.centered_baseline(head)};

	const auto  button_width = [&](std::string_view t_label) { return std::ceil(text_width(secondary, t_label)) + K_BUTTON_PAD_X * 2.0f; };
	const float done_width   = std::ceil(text_width(m_fonts->secondary_strong, K_DONE_LABEL)) + K_BUTTON_PAD_X * 2.0f;
	const float cancel_width = button_width(K_CANCEL_LABEL);
	layout.banner_done       = on_pixels(Rect{right - done_width, control_y, done_width, K_CONTROL_HEIGHT});
	layout.banner_cancel     = on_pixels(Rect{layout.banner_done.x - K_HEAD_BUTTON_GAP - cancel_width, control_y, cancel_width, K_CONTROL_HEIGHT});
	layout.banner_hint_x     = layout.banner_cancel.x - K_TITLE_GAP - std::ceil(text_width(secondary, K_REPOSITION_HINT));

	const float toolbar_y = toolbar_top(m_bounds.y);
	layout.header         = Rect{m_bounds.x, m_bounds.y, m_bounds.w, toolbar_y - m_bounds.y};

	const float add_width = std::ceil(K_BUTTON_PAD_X * 2.0f + K_BUTTON_ICON + K_BUTTON_ICON_GAP + text_width(m_fonts->secondary_strong, K_ADD_LABEL));
	layout.add            = on_pixels(Rect{right - add_width, toolbar_y, add_width, K_CONTROL_HEIGHT});

	if (m_ranked_controls > 0.0f) {
		layout.sync = on_pixels(Rect{layout.add.x - K_HEAD_BUTTON_GAP - K_CONTROL_HEIGHT, toolbar_y, K_CONTROL_HEIGHT, K_CONTROL_HEIGHT});
	}

	const float sync_room = (K_HEAD_BUTTON_GAP + K_CONTROL_HEIGHT) * m_ranked_controls;
	const float actions_x = layout.add.x - sync_room - K_CONTROL_GAP;
	const float toggle_w  = K_VIEW_BUTTON * 2.0f;
	const float room      = actions_x - toggle_w - left;
	const float search_w  = std::clamp(width * K_SEARCH_SHARE, K_SEARCH_MIN, K_SEARCH_MAX);
	const float filters_w = (filter_width(FilterMenu::RANK) + K_CONTROL_GAP) * m_ranked_controls + filter_width(FilterMenu::REGION) + K_CONTROL_GAP + filter_width(FilterMenu::SORT) + K_CONTROL_GAP;
	const float fitted_w  = std::max(K_SEARCH_MIN, std::min(search_w, room - filters_w));
	layout.search         = Rect{left, toolbar_y, std::min(fitted_w, room), K_CONTROL_HEIGHT};

	float x = layout.search.right() + K_CONTROL_GAP;

	const auto place = [&](FilterMenu t_menu, float t_share, Rect* t_rect) {
		const float filter = filter_width(t_menu);
		if (x + filter + K_CONTROL_GAP + toggle_w > actions_x) return;

		*t_rect = Rect{x, toolbar_y, filter, K_CONTROL_HEIGHT};
		x += (filter + K_CONTROL_GAP) * t_share;
	};

	if (m_ranked_controls > 0.0f) {
		place(FilterMenu::RANK, m_ranked_controls, &layout.rank_filter);
	}

	place(FilterMenu::REGION, 1.0f, &layout.region_filter);
	place(FilterMenu::SORT, 1.0f, &layout.sort_filter);

	layout.cards_view = on_pixels(Rect{x, toolbar_y, K_VIEW_BUTTON, K_VIEW_BUTTON});
	layout.list_view  = on_pixels(Rect{layout.cards_view.right(), toolbar_y, K_VIEW_BUTTON, K_VIEW_BUTTON});

	const float body_top    = content_top(m_bounds.y);
	const float body_bottom = std::max(body_top, m_bounds.bottom());

	if (shows_cards()) {
		const u32   fitting    = static_cast<u32>((width + K_CARD_GAP) / (card_min_width() + K_CARD_GAP));
		const u32   columns    = std::max(fitting, 1u);
		const float gaps       = K_CARD_GAP * static_cast<float>(columns - 1);
		const float card_width = std::floor((width - gaps) / static_cast<float>(columns));
		const float height     = card_height();

		layout.labels    = Rect{left, body_top, width, 0.0f};
		layout.rows_area = Rect{m_bounds.x, body_top, m_bounds.w, body_bottom - body_top};
		layout.slots_x   = left;
		layout.slot_size = Vec2{card_width, height};
		layout.grid      = SlotGrid{.columns = columns, .pitch = Vec2{card_width + K_CARD_GAP, height + K_CARD_GAP}};
		return layout;
	}

	const float row_width = std::max(0.0f, width - K_TABLE_PADDING * 2.0f);

	layout.table     = Rect{left, body_top, width, body_bottom - body_top};
	layout.labels    = Rect{left + K_TABLE_PADDING, body_top + K_TABLE_PADDING, row_width, K_THEAD_HEIGHT};
	layout.rows_area = Rect{m_bounds.x, layout.labels.bottom(), m_bounds.w, std::max(0.0f, body_bottom - layout.labels.bottom())};
	layout.slots_x   = layout.labels.x;
	layout.slot_size = Vec2{row_width, K_ROW_HEIGHT};
	layout.grid      = SlotGrid::rows(K_ROW_HEIGHT);
	layout.columns   = columns(row_width);

	return layout;
}

auto LibraryView::row_actions(const Layout& t_layout, Rect t_row) const -> LibraryView::RowActions
{
	const float login_width = std::ceil(K_LOGIN_PAD_X * 2.0f + K_PLAY_SIZE + K_PLAY_GAP + text_width(m_fonts->secondary_strong, K_LOGIN_LABEL));
	const float tool_y      = snapped_to_pixel(t_row.center().y - K_TOOL_SIZE * 0.5f);

	RowActions actions{};
	actions.login = Rect{t_row.right() - K_ROW_PAD_RIGHT - login_width, snapped_to_pixel(t_row.center().y - K_LOGIN_HEIGHT * 0.5f), login_width, K_LOGIN_HEIGHT};
	actions.edit  = Rect{actions.login.x - K_ACTION_GAP - K_TOOL_SIZE, tool_y, K_TOOL_SIZE, K_TOOL_SIZE};

	return actions;
}

auto LibraryView::measured_widths() const -> const MeasuredWidths&
{
	if (m_widths.fonts_generation == m_fonts->generation) return m_widths;

	const Font& secondary = m_fonts->secondary;
	float       played    = text_width(m_fonts->caption, "LAST PLAYED");

	for (const std::string& label : longest_relative_times()) {
		played = std::max(played, text_width(secondary, label));
	}

	m_widths = MeasuredWidths{
		.fonts_generation = m_fonts->generation,
		.rank_lines       = std::max(account_badges::widest_tier_width(m_fonts->body), text_width(secondary, K_WIDEST_LP) + K_LP_BAR_GAP + K_LP_BAR_MAX),
		.win_rate         = account_badges::win_rate_cell_width(m_fonts),
		.region           = std::max(text_width(m_fonts->caption, "REGION"), text_width(m_fonts->caption, "EUNE")),
		.played           = played,
	};

	return m_widths;
}

auto LibraryView::columns(float t_row_width) const -> LibraryView::Columns
{
	const MeasuredWidths& widths  = measured_widths();
	const bool            ranked  = shows_ranks();
	const float           actions = row_actions(Layout{}, Rect{0.0f, 0.0f, t_row_width, K_ROW_HEIGHT}).edit.x;

	Columns columns{};
	columns.avatar         = K_ROW_PAD_LEFT;
	columns.show_avatar    = true;
	columns.account        = columns.avatar + K_AVATAR_COLUMN + K_COLUMN_GAP;
	columns.actions        = actions;
	columns.played_width   = widths.played;
	columns.region_width   = widths.region;
	columns.rank_width     = std::ceil(K_LIST_EMBLEM + K_EMBLEM_GAP + widths.rank_lines);
	columns.win_rate_width = widths.win_rate;
	columns.show_rank      = ranked;
	columns.show_win_rate  = ranked && ranked_game() != RankedGame::VALORANT;
	columns.show_region    = true;
	columns.show_played    = true;

	const auto place = [&columns](float t_gap) {
		float right = columns.actions;

		const auto take = [&right, t_gap](bool t_shown, float t_width, float* t_x) {
			if (!t_shown) return;

			*t_x  = right - t_gap - t_width;
			right = *t_x;
		};

		take(columns.show_played, columns.played_width, &columns.played);
		take(columns.show_region, columns.region_width, &columns.region);
		take(columns.show_win_rate, columns.win_rate_width, &columns.win_rate);
		take(columns.show_rank, columns.rank_width, &columns.rank);

		columns.account_width = right - t_gap - columns.account;
	};

	place(K_COLUMN_GAP);

	for (bool* shown : {&columns.show_played, &columns.show_region, &columns.show_win_rate, &columns.show_rank}) {
		if (columns.account_width >= K_MIN_ACCOUNT_WIDTH) break;

		*shown = false;
		place(K_COLUMN_GAP);
	}

	const bool  shown[]{columns.show_played, columns.show_region, columns.show_win_rate, columns.show_rank};
	const auto  shown_count = static_cast<float>(std::ranges::count(shown, true));
	const float spare       = columns.account_width - K_ROOMY_ACCOUNT_WIDTH;

	if (spare > 0.0f && shown_count > 0.0f) {
		place(K_COLUMN_GAP + spare / (shown_count + 1.0f));
	}

	columns.account_width = std::max(0.0f, columns.account_width);

	return columns;
}

auto LibraryView::card_stage() const -> LibraryView::CardStage
{
	if (shows_profiles() && account_badges::frames_ranks(ranked_game())) {
		const account_badges::FrameReach reach  = account_badges::widest_frame_reach(K_FRAMED_ICON);
		const float                      center = std::ceil(K_STAGE_TOP_ROOM + reach.up);

		return CardStage{K_FRAMED_ICON, std::ceil(center + reach.down + K_STAGE_BOTTOM_ROOM), center};
	}

	const float center = K_PLAIN_STAGE_TOP + K_PLAIN_ICON * 0.5f;

	return CardStage{K_PLAIN_ICON, center + K_PLAIN_ICON * 0.5f + K_PLAIN_STAGE_BOTTOM, center};
}

auto LibraryView::card_parts(Rect t_card) const -> LibraryView::CardParts
{
	const Font&     body      = m_fonts->body;
	const Font&     secondary = m_fonts->secondary;
	const CardStage stage     = card_stage();
	const float     icon_x    = snapped_to_pixel(t_card.center().x - stage.icon * 0.5f);
	const float     text_w    = std::max(0.0f, t_card.w - K_CARD_TEXT_INSET * 2.0f);
	const float     inner_w   = std::max(0.0f, t_card.w - K_CARD_INSET * 2.0f);

	CardParts parts{};
	parts.avatar = Rect{icon_x, t_card.y + stage.center - stage.icon * 0.5f, stage.icon, stage.icon};
	parts.name   = Rect{t_card.x + K_CARD_TEXT_INSET, t_card.y + stage.height, text_w, body.line_height()};
	parts.sub    = Rect{parts.name.x, parts.name.bottom() + K_NAME_GAP, text_w, secondary.line_height()};

	float below = parts.sub.bottom();

	if (shows_ranks()) {
		parts.standing = Rect{t_card.x + K_CARD_INSET, below + K_RANKLINE_GAP, inner_w, K_RANKLINE_PADDING + K_RANKLINE_HEIGHT};
		below          = parts.standing.bottom();
	}

	parts.login  = Rect{t_card.x + K_CARD_INSET, below + K_LOGIN_GAP, inner_w, K_LOGIN_HEIGHT};
	parts.edit   = Rect{t_card.right() - K_CARD_CORNER_RIGHT - K_TOOL_SIZE, t_card.y + K_CARD_CORNER.y, K_TOOL_SIZE, K_TOOL_SIZE};
	parts.region = Rect{t_card.x + K_CARD_CORNER.x, parts.edit.y, parts.edit.x - t_card.x - K_CARD_CORNER.x, K_TOOL_SIZE};

	return parts;
}

auto LibraryView::card_min_width() const -> float
{
	if (!shows_ranks()) return K_CARD_MIN_WIDTH;

	const MeasuredWidths& widths = measured_widths();
	const float           rate   = ranked_game() == RankedGame::VALORANT ? 0.0f : widths.win_rate + K_EMBLEM_GAP;
	const float           rank   = rank_text_inset(K_CARD_EMBLEM) + widths.rank_lines;

	return std::max(K_CARD_MIN_WIDTH, std::ceil(K_CARD_INSET * 2.0f + rank + rate));
}

auto LibraryView::card_height() const -> float
{
	return std::ceil(card_parts(Rect{0.0f, 0.0f, K_CARD_MIN_WIDTH, 0.0f}).login.bottom() + K_CARD_BOTTOM);
}

auto LibraryView::first_row_y(const Layout& t_layout) const -> float
{
	return t_layout.rows_area.y - m_scroll.offset();
}

auto LibraryView::pointer_in_list(const Layout& t_layout, Vec2 t_point) const -> Vec2
{
	return t_point - Vec2{t_layout.slots_x, first_row_y(t_layout)};
}

auto LibraryView::lifted_position(const Layout& t_layout) const -> Vec2
{
	return m_list.lifted_position(pointer_in_list(t_layout, m_mouse));
}

auto LibraryView::riot_id_link_rect(const Layout& t_layout, Rect t_slot, const Account& t_account) const -> Rect
{
	if (!shows_ranks() || account_badges::standing(t_account, ranked_game()) != account_badges::Standing::NO_RIOT_ID) return Rect{};

	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;

	if (shows_cards()) {
		const Rect  standing = card_parts(t_slot).standing;
		const Rect  line{standing.x, standing.y + K_RANKLINE_PADDING, standing.w, K_RANKLINE_HEIGHT};
		const float text_x = line.x + rank_text_inset(K_CARD_EMBLEM);
		const float top    = snapped_to_pixel(line.center().y - (body.line_height() + K_LINE_GAP + secondary.line_height()) * 0.5f);
		const Vec2  baseline{text_x, top + body.line_height() + K_LINE_GAP + secondary.ascent};

		return account_badges::add_riot_id_rect(secondary, baseline);
	}

	const float block   = body.line_height() + K_LINE_GAP + secondary.line_height();
	const float block_y = t_slot.y + (t_slot.h - block) * 0.5f;
	const Vec2  baseline{t_slot.x + t_layout.columns.account, block_y + body.line_height() + K_LINE_GAP + secondary.ascent};

	return account_badges::add_riot_id_rect(secondary, baseline);
}

auto LibraryView::form_shown() const -> bool
{
	return m_form_open || m_form_amount > 0.0f;
}

auto LibraryView::dialog_parts() const -> LibraryView::DialogParts
{
	const Rect       area     = m_bounds;
	const float      width    = std::max(0.0f, std::min(K_DIALOG_WIDTH, area.w - K_DIALOG_MARGIN * 2.0f));
	const float      footer_h = std::max(K_DIALOG_FOOTER_MIN, m_fonts->body.line_height() + K_DIALOG_FOOTER_ROOM);
	const FormLayout measured = m_form_view.layout(Rect{0.0f, 0.0f, width, area.h}, FormShape::SHEET, m_form.m_riot_id_shown);
	const float      content  = measured.bottom;
	const float      height   = std::max(0.0f, std::min(content + footer_h, area.h - K_DIALOG_MARGIN * 2.0f));
	const float      rise     = (1.0f - eased_out(m_form_amount)) * K_DIALOG_RISE;
	const Rect       dialog{snapped_to_pixel(area.center().x - width * 0.5f), snapped_to_pixel(area.center().y - height * 0.5f + rise), width, height};

	DialogParts parts{};
	parts.dialog  = dialog;
	parts.footer  = Rect{dialog.x, dialog.bottom() - footer_h, dialog.w, footer_h};
	parts.body    = Rect{dialog.x, dialog.y, dialog.w, parts.footer.y - dialog.y};
	parts.form    = m_form_view.layout(parts.body.moved(Vec2{0.0f, -m_dialog_scroll.offset()}), FormShape::SHEET, m_form.m_riot_id_shown);
	parts.buttons = m_form_view.buttons(m_form, parts.footer, K_DIALOG_PADDING);

	return parts;
}

auto LibraryView::dialog_scroll(const DialogParts& t_parts) const -> ScrollGeometry
{
	const Rect  body         = t_parts.body;
	const float track_x      = body.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN;
	const float track_height = std::max(0.0f, body.h - K_SCROLLBAR_MARGIN * 2.0f);
	const Rect  track{track_x, body.y + K_SCROLLBAR_MARGIN, K_SCROLLBAR_WIDTH, track_height};
	const float content = t_parts.form.bottom + m_dialog_scroll.offset() - body.y;

	return ScrollGeometry{track, content, body.h};
}

auto LibraryView::reveal_field(EditField t_field) -> void
{
	const DialogParts parts = dialog_parts();
	const Rect        input = parts.form.fields[t_field];

	m_dialog_scroll.reveal(input.y, input.bottom(), parts.body.y, parts.body.bottom(), dialog_scroll(parts));
}

auto LibraryView::row_rect(const Layout& t_layout, const VisibleAccounts& t_accounts, u32 t_row) const -> Rect
{
	const Vec2 slot = t_layout.grid.position(t_row) + m_list.m_offsets[t_row].value;

	return slot_at(t_layout, slot);
}

auto LibraryView::dragged_rect(const Layout& t_layout, u32 t_row) const -> Rect
{
	const Vec2 slot = lifted_position(t_layout) + m_list.block_offset(t_row, t_layout.grid) + m_list.m_offsets[t_row].value;

	return slot_at(t_layout, slot);
}

auto LibraryView::slot_at(const Layout& t_layout, Vec2 t_slot) const -> Rect
{
	const float left = snapped_to_pixel(t_layout.slots_x + t_slot.x);
	const float top  = snapped_to_pixel(first_row_y(t_layout) + t_slot.y);

	return Rect{left, top, t_layout.slot_size.x, t_layout.slot_size.y};
}

auto LibraryView::content_height(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> float
{
	const u32   columns = t_layout.grid.columns;
	const u32   lines   = (t_accounts.count + columns - 1) / columns;
	const float gap     = shows_cards() && lines > 0 ? K_CARD_GAP : 0.0f;
	const float slots   = static_cast<float>(lines) * t_layout.grid.pitch.y - gap;
	const float bottom  = shows_cards() ? K_PADDING_BOTTOM : K_TABLE_PADDING + K_PADDING_BOTTOM;

	return slots + bottom;
}

auto LibraryView::scroll_geometry(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> ScrollGeometry
{
	const Rect  area         = t_layout.rows_area;
	const float track_x      = m_bounds.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN;
	const float track_height = std::max(0.0f, area.h - K_SCROLLBAR_MARGIN * 2.0f);
	const Rect  track{track_x, area.y + K_SCROLLBAR_MARGIN, K_SCROLLBAR_WIDTH, track_height};

	return ScrollGeometry{track, content_height(t_layout, t_accounts), area.h};
}

auto LibraryView::marquee_area(const Layout& t_layout) const -> Rect
{
	return Rect{m_bounds.x, t_layout.rows_area.y, m_bounds.w, t_layout.rows_area.h};
}

auto LibraryView::clear_filters_rect(const Layout& t_layout) const -> Rect
{
	const Font& secondary = m_fonts->secondary;
	const Font& body      = m_fonts->body;
	const Rect  area      = t_layout.rows_area;
	const float block     = body.line_height() + K_LINE_GAP + secondary.line_height() + K_MESSAGE_BUTTON_GAP + K_CONTROL_HEIGHT;
	const float top       = snapped_to_pixel(area.y + (area.h - block) * 0.5f);
	const float width     = std::ceil(text_width(secondary, K_CLEAR_FILTERS_LABEL) + K_MESSAGE_BUTTON_PAD_X * 2.0f);

	return Rect{snapped_to_pixel(area.center().x - width * 0.5f), top + block - K_CONTROL_HEIGHT, width, K_CONTROL_HEIGHT};
}

auto LibraryView::toolbar_hit(const Layout& t_layout, Vec2 t_point) const -> LibraryView::Hit
{
	const bool searching = !m_search.value().empty();

	if (searching && controls::search_clear_rect(t_layout.search).contains(t_point)) return Hit{Target::SEARCH_CLEAR};
	if (t_layout.search.contains(t_point)) return Hit{Target::SEARCH};
	if (shows_ranks() && t_layout.rank_filter.contains(t_point)) return Hit{Target::RANK_FILTER};
	if (t_layout.region_filter.contains(t_point)) return Hit{Target::REGION_FILTER};
	if (t_layout.sort_filter.contains(t_point)) return Hit{Target::SORT_FILTER};
	if (t_layout.cards_view.contains(t_point)) return Hit{Target::CARDS_VIEW};
	if (t_layout.list_view.contains(t_point)) return Hit{Target::LIST_VIEW};
	if (t_layout.add.contains(t_point)) return Hit{Target::ADD};
	if (shows_ranks() && t_layout.sync.contains(t_point)) return Hit{Target::SYNC};

	return Hit{};
}

auto LibraryView::column_hit(const Layout& t_layout, Vec2 t_point) const -> LibraryView::Hit
{
	const Columns& columns = t_layout.columns;
	const Rect     labels  = t_layout.labels;

	const auto within = [&](bool t_shown, float t_x, float t_width) { return t_shown && t_point.x >= labels.x + t_x && t_point.x < labels.x + t_x + t_width; };

	if (within(true, columns.account, columns.account_width)) return Hit{Target::COLUMN, std::to_underlying(AccountSort::NAME)};
	if (within(columns.show_rank, columns.rank, columns.rank_width)) return Hit{Target::COLUMN, std::to_underlying(AccountSort::RANK)};
	if (within(columns.show_win_rate, columns.win_rate, columns.win_rate_width)) return Hit{Target::COLUMN, std::to_underlying(AccountSort::WIN_RATE)};
	if (within(columns.show_played, columns.played, columns.played_width)) return Hit{Target::COLUMN, std::to_underlying(AccountSort::LAST_PLAYED)};

	return Hit{};
}

auto LibraryView::hit_at(Vec2 t_point) const -> LibraryView::Hit
{
	if (!m_list.has_game() || !m_bounds.contains(t_point)) return Hit{};

	if (m_form_open) {
		const DialogParts parts = dialog_parts();
		if (!parts.dialog.contains(t_point)) return Hit{Target::SCRIM};
		if (m_dialog_scroll.is_over_track(t_point, dialog_scroll(parts))) return Hit{Target::DIALOG};

		const FormLayout reachable = parts.body.contains(t_point) ? parts.form : FormLayout{};
		return Hit{.target = Target::DIALOG, .form = m_form_view.hit(reachable, parts.buttons, t_point)};
	}

	const Layout layout = this->layout();

	if (m_banner_edit) {
		if (layout.banner_done.contains(t_point)) return Hit{Target::BANNER_DONE};
		if (layout.banner_cancel.contains(t_point)) return Hit{Target::BANNER_CANCEL};
		if (art_rect().contains(t_point)) return Hit{Target::BANNER};

		return Hit{};
	}

	if (const Hit toolbar = toolbar_hit(layout, t_point); toolbar.target != Target::NONE) return toolbar;
	if (layout.header.contains(t_point)) return Hit{Target::BANNER};

	const VisibleAccounts accounts = m_list.rows();

	if (accounts.count == 0) {
		const bool clear_shown = is_filtered() && m_library->visible_account_count(*m_list.m_game) > 0;
		if (clear_shown && clear_filters_rect(layout).contains(t_point)) return Hit{Target::CLEAR_FILTERS};

		return Hit{};
	}

	if (!shows_cards() && layout.labels.contains(t_point)) return column_hit(layout, t_point);

	const ScrollGeometry geometry = scroll_geometry(layout, accounts);
	if (!layout.rows_area.contains(t_point) || m_scroll.is_over_track(t_point, geometry)) return Hit{};

	for (const u32 row : std::views::iota(0u, accounts.count)) {
		const Rect rect = row_rect(layout, accounts, row);
		if (rect.contains(t_point)) return row_hit(layout, rect, accounts.refs[row], row, t_point);
	}

	return Hit{};
}

auto LibraryView::row_hit(const Layout& t_layout, Rect t_row, AccountRef t_account, u32 t_index, Vec2 t_point) const -> LibraryView::Hit
{
	const Account& account = *m_library->account(t_account);

	if (shows_cards()) {
		const CardParts parts = card_parts(t_row);

		if (parts.edit.contains(t_point)) return Hit{Target::EDIT, t_index};
		if (parts.login.contains(t_point)) return Hit{Target::LOGIN, t_index};
	} else {
		const RowActions actions = row_actions(t_layout, t_row);

		if (actions.edit.contains(t_point)) return Hit{Target::EDIT, t_index};
		if (actions.login.contains(t_point)) return Hit{Target::LOGIN, t_index};
	}

	if (riot_id_link_rect(t_layout, t_row, account).contains(t_point)) return Hit{Target::ADD_RIOT_ID, t_index};

	return Hit{Target::ROW, t_index};
}

auto LibraryView::row_entrance(u32 t_row) const -> float
{
	constexpr float SPAN = 1.0f - K_ROW_STAGGER * K_STAGGERED_ROWS;

	const float delay = static_cast<float>(std::min(t_row, K_STAGGERED_ROWS)) * K_ROW_STAGGER;
	const float shown = std::clamp((m_appear - delay) / SPAN, 0.0f, 1.0f);

	return eased_out(shown) * (1.0f - m_list.m_arriving[t_row]);
}

auto LibraryView::can_select() const -> bool
{
	return m_list.shows_every_account() && !form_shown();
}

auto LibraryView::click_target(Hit t_hit) -> void
{
	const VisibleAccounts accounts = m_list.rows();
	const bool            on_row   = is_row_target(t_hit.target) && t_hit.index < accounts.count;
	const AccountRef      account  = on_row ? accounts.refs[t_hit.index] : AccountRef{};

	switch (t_hit.target) {
		using enum Target;

		case LOGIN: {
			if (on_row) {
				request_login(account);
			}

			break;
		}

		case EDIT: {
			if (on_row) {
				open_form(account);
			}

			break;
		}

		case ADD_RIOT_ID: {
			if (on_row) {
				edit(account);
				m_form.focus(EditField::RIOT_ID);
			}

			break;
		}

		case ADD: {
			open_form(std::nullopt);
			break;
		}

		case SYNC: {
			if (!m_refreshing) {
				m_commands->push(Command{.type = CommandType::REFRESH_RANKS, .game = m_list.m_game});
			}

			break;
		}

		case SEARCH_CLEAR: {
			m_search.set_value("");
			refresh_search();
			break;
		}

		case RANK_FILTER: {
			open_filter_menu(FilterMenu::RANK);
			break;
		}

		case REGION_FILTER: {
			open_filter_menu(FilterMenu::REGION);
			break;
		}

		case SORT_FILTER: {
			open_filter_menu(FilterMenu::SORT);
			break;
		}

		case CARDS_VIEW: {
			m_commands->push(Command{.type = CommandType::SET_ACCOUNT_ARRANGEMENT, .row = std::to_underlying(AccountArrangement::CARDS)});
			break;
		}

		case LIST_VIEW: {
			m_commands->push(Command{.type = CommandType::SET_ACCOUNT_ARRANGEMENT, .row = std::to_underlying(AccountArrangement::LIST)});
			break;
		}

		case COLUMN: {
			const auto sort = static_cast<AccountSort>(t_hit.index);
			choose_sort(m_list.m_view.sort == sort ? AccountSort::YOUR_ORDER : sort);
			break;
		}

		case CLEAR_FILTERS: {
			clear_filters();
			break;
		}

		case SCRIM: {
			close_form(true);
			break;
		}

		case DIALOG: {
			click_form(t_hit.form);
			break;
		}

		case ROW: {
			m_list.m_selection.clear();
			break;
		}

		case NONE:
		case SEARCH:
		case BANNER:
		case BANNER_DONE:
		case BANNER_CANCEL: {
			break;
		}
	}
}

auto LibraryView::click_form(FormHit t_hit) -> void
{
	switch (t_hit.part) {
		using enum FormPart;

		case CLOSE:
		case CANCEL: {
			close_form(true);
			break;
		}

		case REVEAL: {
			m_form.toggle_password_shown();
			break;
		}

		case REGION: {
			open_region_list();
			break;
		}

		case GAME: {
			if (t_hit.game < m_library->game_count) {
				m_form.toggle_game(t_hit.game);
			}

			break;
		}

		case REMOVE: {
			if (m_form.m_account && m_form.press_remove() == RemovePress::CONFIRMED) {
				delete_account(*m_form.m_account);
			}

			break;
		}

		case SAVE: {
			save_form();
			break;
		}

		case FIELD:
		case NONE: {
			break;
		}
	}
}

auto LibraryView::request_login(AccountRef t_account) -> void
{
	if (!m_list.has_game()) return;

	unfocus();
	m_commands->push(Command{.type = CommandType::LOGIN_ACCOUNT, .game = m_list.m_game, .account = t_account});
}

auto LibraryView::edit(AccountRef t_account) -> void
{
	if (m_library->find_account(t_account) == nullptr) return;

	if (!m_list.rows().row_of(t_account)) {
		clear_filters();
	}

	open_form(t_account);
}

auto LibraryView::open_form(std::optional<AccountRef> t_account) -> void
{
	if (!m_list.has_game()) return;

	if (m_form_open && m_form.m_account == t_account) {
		m_form.focus(EditField::RIOT_ID);
		return;
	}

	cancel_drag();
	m_list.m_selection.clear();

	if (form_shown()) {
		close_form(false);
	}

	m_form_open     = true;
	m_form_amount   = 0.0f;
	m_dialog_scroll = Scrollable{};
	m_region_list.close();
	m_rank_menu.close();
	m_choice_menu.close();
	m_form.start(*m_library, t_account, *m_list.m_game, m_settings->ask_for_riot_id);
	focus_search(false);
}

auto LibraryView::close_form(bool t_animated) -> void
{
	m_form_open = false;
	m_form.focus(std::nullopt);
	m_region_list.close();

	if (!t_animated) {
		m_form_amount = 0.0f;
		m_form.clear();
	}
}

auto LibraryView::save_form() -> void
{
	if (!m_list.has_game() || !m_form_open) return;

	const bool                                   adding = !m_form.m_account;
	const std::expected<AccountRef, SaveProblem> saved  = m_form.save(m_library, *m_list.m_game);

	if (!saved) {
		if (saved.error() == SaveProblem::NO_ROOM) {
			m_toasts->notify(Notification{.message = "This game can't hold any more accounts."});
		}

		return;
	}

	if (adding) {
		m_session->follow_insert(*saved);
	}

	m_flash_account = *saved;
	m_flash         = 1.0f;
	close_form(true);
	reveal_row(*saved);
}

auto LibraryView::delete_account(AccountRef t_account) -> void
{
	delete_accounts(std::span{&t_account, 1});
}

auto LibraryView::delete_picked() -> void
{
	delete_accounts(m_list.take_picked());
}

auto LibraryView::delete_accounts(std::span<const AccountRef> t_accounts) -> void
{
	if (t_accounts.empty()) return;

	const SlotGrid        grid   = layout().grid;
	const VisibleAccounts before = m_list.rows();

	for (const AccountRef removed : m_list.delete_accounts(t_accounts)) {
		shift_after_removal(&m_flash_account, removed);
	}

	close_form(false);
	m_list.slide_from(before, grid);
}

auto LibraryView::undo_delete() -> void
{
	const SlotGrid                    grid     = layout().grid;
	const VisibleAccounts             before   = m_list.rows();
	const std::span<const AccountRef> restored = m_list.undo_delete();

	for (const AccountRef back : restored) {
		shift_after_insert(&m_flash_account, back);
	}

	if (restored.empty()) return;

	m_list.slide_from(before, grid);

	if (restored.size() == 1) {
		m_flash_account = restored.front();
		m_flash         = 1.0f;
	} else {
		m_list.select_accounts(restored);
	}

	reveal_row(restored.front());
}

auto LibraryView::forget_secrets() -> void
{
	close_form(false);
	unfocus();
	m_list.forget_secrets();
	m_search.set_value("");
	m_flash_account.reset();
	m_pressed = Hit{};
}

auto LibraryView::reposition_banner() -> void
{
	if (!m_list.m_game || m_form_open) return;

	unfocus();
	m_banner_edit = BannerEdit{.game = *m_list.m_game, .original = m_library->games[*m_list.m_game].banner_focus_y};
}

auto LibraryView::banner_focus_per_pixel() const -> float
{
	const Game& game = m_library->games[m_banner_edit->game];
	const Rect  art  = art_rect();
	if (game.banner == nullptr || art.h <= 0.0f) return 0.0f;

	const UvRect crop  = cover_uv_from(art.w / art.h, game.banner->aspect(), 0.0f);
	const float  shown = crop.v1 - crop.v0;
	if (shown >= 1.0f) return 0.0f;

	return shown / (art.h * (1.0f - shown));
}

auto LibraryView::set_banner_focus(float t_focus_y) -> void
{
	m_library->games[m_banner_edit->game].banner_focus_y = std::clamp(t_focus_y, 0.0f, 1.0f);
	animation::request_frame();
}

auto LibraryView::finish_banner_edit(bool t_keep) -> void
{
	const BannerEdit edit = *m_banner_edit;
	Game&            game = m_library->games[edit.game];

	m_banner_edit.reset();
	m_pressed = Hit{};
	animation::request_frame();

	if (!t_keep) {
		game.banner_focus_y = edit.original;
	} else if (game.banner_focus_y != edit.original) {
		m_commands->push(Command{.type = CommandType::SAVE_BANNER_POSITION, .game = edit.game});
	}
}

auto LibraryView::press_in_banner_edit(Vec2 t_point) -> void
{
	m_pressed = hit_at(t_point);

	if (m_pressed.target == Target::BANNER) {
		m_banner_edit->grab_y     = t_point.y;
		m_banner_edit->grab_focus = m_library->games[m_banner_edit->game].banner_focus_y;
	}
}

auto LibraryView::release_in_banner_edit(Vec2 t_point) -> void
{
	const Hit pressed     = std::exchange(m_pressed, Hit{});
	m_banner_edit->grab_y = std::nullopt;

	if (hit_at(t_point) != pressed) return;

	if (pressed.target == Target::BANNER_DONE || pressed.target == Target::BANNER_CANCEL) {
		finish_banner_edit(pressed.target == Target::BANNER_DONE);
	}
}

auto LibraryView::banner_edit_cursor() const -> CursorKind
{
	if (m_banner_edit->grab_y) return CursorKind::DRAG;

	switch (hit_at(m_mouse).target) {
		using enum Target;

		case BANNER: {
			return CursorKind::MOVE;
		}

		case BANNER_DONE:
		case BANNER_CANCEL: {
			return CursorKind::HAND;
		}

		default: {
			return CursorKind::ARROW;
		}
	}
}

auto LibraryView::focus_search(bool t_focused) -> void
{
	m_search.set_focused(t_focused);

	if (t_focused) {
		m_form.focus(std::nullopt);
	}
}

auto LibraryView::unfocus() -> void
{
	focus_search(false);
	m_form.focus(std::nullopt);
	m_region_list.close();
	m_rank_menu.close();
	m_choice_menu.close();
}

auto LibraryView::open_region_list() -> void
{
	m_form.focus(std::nullopt);
	m_region_list.open(K_REGION_LABELS, region_index(m_form.m_region));
}

auto LibraryView::open_filter_menu(FilterMenu t_menu) -> void
{
	const AccountView& view = m_list.m_view;

	focus_search(false);
	m_menu_items.clear();
	m_menu = t_menu;

	switch (t_menu) {
		using enum FilterMenu;

		case RANK: {
			m_menu_tiers = m_list.shown_tiers();
			m_menu_items.push_back(K_ALL_RANKS);

			for (const RankTier tier : m_menu_tiers) {
				m_menu_items.push_back(tier_name(tier));
			}

			const auto found    = view.tier ? std::ranges::find(m_menu_tiers, *view.tier) : m_menu_tiers.end();
			const auto position = static_cast<u32>(std::distance(m_menu_tiers.begin(), found));
			const bool chosen   = found != m_menu_tiers.end();
			m_rank_menu.open(m_menu_items, chosen ? std::optional{position + 1} : std::optional{0u});
			break;
		}

		case REGION: {
			m_menu_regions.clear();

			for (const std::string_view code : m_list.region_codes()) {
				m_menu_regions.emplace_back(code);
			}

			m_menu_items.push_back(K_ALL_REGIONS);
			u32 chosen = 0;

			for (const u32 i : std::views::iota(0u, static_cast<u32>(m_menu_regions.size()))) {
				m_menu_items.push_back(m_menu_regions[i]);

				if (m_menu_regions[i] == view.region) {
					chosen = i + 1;
				}
			}

			m_choice_menu.open(m_menu_items, chosen);
			break;
		}

		case SORT: {
			for (const AccountSort sort : each<AccountSort>()) {
				m_menu_items.push_back(K_ACCOUNT_SORT_LABELS[sort].name);
			}

			m_choice_menu.open(m_menu_items, std::to_underlying(view.sort));
			break;
		}

		case NONE: {
			break;
		}
	}
}

auto LibraryView::choose_from_menu(u32 t_item) -> void
{
	AccountView* view = &m_list.m_view;

	switch (m_menu) {
		using enum FilterMenu;

		case RANK: {
			const VisibleAccounts before = m_list.rows();
			view->tier                   = t_item > 0 && t_item <= m_menu_tiers.size() ? std::optional{m_menu_tiers[t_item - 1]} : std::nullopt;
			refresh_view(before);
			break;
		}

		case REGION: {
			const VisibleAccounts before = m_list.rows();
			const bool            picked = t_item > 0 && t_item <= m_menu_regions.size();
			copy_to(picked ? std::string_view{m_menu_regions[t_item - 1]} : std::string_view{}, view->region);
			refresh_view(before);
			break;
		}

		case SORT: {
			if (t_item < K_ENUM_COUNT<AccountSort>) {
				choose_sort(enum_at<AccountSort>(t_item));
			}

			break;
		}

		case NONE: {
			break;
		}
	}
}

auto LibraryView::choose_sort(AccountSort t_sort) -> void
{
	if (t_sort == m_list.m_view.sort) return;

	const VisibleAccounts before = m_list.rows();

	m_list.m_view.sort = t_sort;
	m_commands->push(Command{.type = CommandType::SET_ACCOUNT_SORT, .row = std::to_underlying(t_sort)});
	refresh_view(before);
}

auto LibraryView::clear_filters() -> void
{
	const VisibleAccounts before = m_list.rows();

	m_search.set_value("");
	m_list.set_query("");
	m_list.m_view.tier = std::nullopt;
	copy_to("", m_list.m_view.region);
	refresh_view(before);
}

auto LibraryView::refresh_view(const VisibleAccounts& t_before) -> void
{
	cancel_drag();
	m_list.m_selection.clear();
	m_list.slide_from(t_before, layout().grid);
	m_scroll  = Scrollable{};
	m_pressed = Hit{};
}

auto LibraryView::refresh_search() -> void
{
	if (m_search.value() == std::string_view{m_list.m_query}) return;

	const VisibleAccounts before = m_list.rows();
	m_list.set_query(m_search.value());
	m_list.slide_from(before, layout().grid);
	m_scroll  = Scrollable{};
	m_pressed = Hit{};
}

auto LibraryView::reveal_row(AccountRef t_account) -> void
{
	const Layout             layout   = this->layout();
	const VisibleAccounts    accounts = m_list.rows();
	const std::optional<u32> row      = accounts.row_of(t_account);
	if (!row) return;

	const Rect           rect     = row_rect(layout, accounts, *row);
	const ScrollGeometry geometry = scroll_geometry(layout, accounts);
	m_scroll.reveal(rect.y, rect.bottom(), layout.rows_area.y, layout.rows_area.bottom(), geometry);
}

auto LibraryView::lift_row(u32 t_row, Vec2 t_point) -> void
{
	const Layout layout = this->layout();

	if (m_list.m_view.sort != AccountSort::YOUR_ORDER) {
		m_list.keep_shown_order();
		m_commands->push(Command{.type = CommandType::SET_ACCOUNT_SORT, .row = std::to_underlying(AccountSort::YOUR_ORDER)});
	}

	if (shows_cards()) {
		m_list.m_selection.clear();
	}

	m_list.lift(m_list.rows(), t_row, pointer_in_list(layout, t_point), layout.grid);
	m_pressed = Hit{};
	unfocus();
}

auto LibraryView::drop_row() -> void
{
	const Layout layout = this->layout();
	m_list.drop(lifted_position(layout), layout.grid);
}

auto LibraryView::cancel_drag() -> void
{
	const Layout layout = this->layout();
	m_list.cancel_drag(lifted_position(layout), layout.grid);
}

auto LibraryView::scroll_near_edges(const Layout& t_layout, const VisibleAccounts& t_accounts, float t_delta_seconds) -> void
{
	const float          zone     = K_AUTO_SCROLL_ZONE;
	const float          above    = t_layout.rows_area.y + zone - m_mouse.y;
	const float          below    = m_mouse.y - (t_layout.rows_area.bottom() - zone);
	const ScrollGeometry geometry = scroll_geometry(t_layout, t_accounts);

	if (above > 0.0f) {
		const float speed = K_AUTO_SCROLL_SPEED * std::min(above / zone, 1.0f);
		m_scroll.scroll_by(-speed * t_delta_seconds, geometry);
	} else if (below > 0.0f) {
		const float speed = K_AUTO_SCROLL_SPEED * std::min(below / zone, 1.0f);
		m_scroll.scroll_by(speed * t_delta_seconds, geometry);
	}
}

auto LibraryView::update_drag(float t_delta_seconds) -> void
{
	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	if (m_list.m_drag.lifted) {
		scroll_near_edges(layout, accounts, t_delta_seconds);
	}

	m_list.update_motion(accounts.count, lifted_position(layout), layout.grid, std::min(t_delta_seconds, K_MAX_APPEAR_STEP));
}

// The box reaches over more rows as the list scrolls under it, so it follows the pointer every frame and not only when it moves.
auto LibraryView::update_marquee(float t_delta_seconds) -> void
{
	RowSelection* selection = &m_list.m_selection;
	if (!selection->m_box) return;

	if (!can_select() || shows_cards()) {
		selection->cancel_box();
		return;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	if (selection->box_shown()) {
		scroll_near_edges(layout, accounts, t_delta_seconds);
		animation::request_frame();
	}

	selection->drag_box(m_mouse, first_row_y(layout), layout.slot_size.y, accounts.count);
}

auto LibraryView::update_tooltip(const Layout& t_layout) -> void
{
	const VisibleAccounts accounts = m_list.rows();

	switch (m_hovered.target) {
		using enum Target;

		case SYNC: {
			char label[48];
			m_tooltip.request(m_refreshing ? controls::K_UPDATING_RANKS_LABEL : sync_label(label), t_layout.sync);
			break;
		}

		case CARDS_VIEW: {
			m_tooltip.request(K_CARDS_TIP, t_layout.cards_view);
			break;
		}

		case LIST_VIEW: {
			m_tooltip.request(K_LIST_TIP, t_layout.list_view);
			break;
		}

		case EDIT: {
			if (m_hovered.index >= accounts.count) break;

			const Rect slot = row_rect(t_layout, accounts, m_hovered.index);
			m_tooltip.request(K_EDIT_TIP, shows_cards() ? card_parts(slot).edit : row_actions(t_layout, slot).edit);
			break;
		}

		default: {
			break;
		}
	}
}

auto LibraryView::open_menu() -> ListPopup*
{
	if (m_rank_menu.m_open) return &m_rank_menu;
	if (m_choice_menu.m_open) return &m_choice_menu;
	if (m_region_list.m_open) return &m_region_list;

	return nullptr;
}

auto LibraryView::menu_anchor(const Layout& t_layout) const -> Rect
{
	return m_menu == FilterMenu::REGION ? t_layout.region_filter : t_layout.sort_filter;
}

auto LibraryView::update(float t_delta_seconds) -> void
{
	const float appear_step = std::min(t_delta_seconds, K_MAX_APPEAR_STEP);

	m_appear      = animation::step_toward(m_appear, 1.0f, K_APPEAR_SECONDS, appear_step);
	m_game_appear = animation::step_toward(m_game_appear, 1.0f, K_APPEAR_SECONDS, appear_step);
	m_art_appear  = animation::step_toward(m_art_appear, 1.0f, K_ART_FADE_SECONDS, appear_step);

	if (m_art_appear >= 1.0f) {
		m_leaving_game.reset();
	}

	m_scroll.update(t_delta_seconds);
	m_dialog_scroll.update(t_delta_seconds);
	m_sync_spin.update(m_refreshing, t_delta_seconds);
	m_search.update(t_delta_seconds);
	m_form.update(t_delta_seconds);

	refresh_search();
	m_list.forget_deleted_without_undo();

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	m_list.m_selection.clear_if_rows_changed(accounts);

	const float table_target = content_height(layout, accounts);
	m_table_extent           = m_table_extent ? animation::ease_toward(*m_table_extent, table_target, K_RESHAPE_EASE_RATE, appear_step, animation::K_SETTLED_PIXELS) : table_target;
	m_ranked_controls        = animation::ease_toward(m_ranked_controls, shows_ranks() ? 1.0f : 0.0f, K_RESHAPE_EASE_RATE, appear_step);

	if (m_shown_grid && m_shown_grid->columns != layout.grid.columns && !m_list.m_drag.lifted) {
		m_list.reflow(accounts.count, *m_shown_grid, layout.grid);
	}

	m_shown_grid = layout.grid;
	if (!can_select()) {
		m_list.m_selection.clear();
	}

	if (m_form_open && m_form.m_account && m_library->find_account(*m_form.m_account) == nullptr) {
		close_form(false);
	}

	if (form_shown()) {
		const float target_amount  = m_form_open ? 1.0f : 0.0f;
		const float settled_amount = animation::K_SETTLED_PIXELS / K_DIALOG_WIDTH;
		m_form_amount              = animation::ease_toward(m_form_amount, target_amount, K_FORM_EASE_RATE, t_delta_seconds, settled_amount);
		m_dialog_scroll.scroll_by(0.0f, dialog_scroll(dialog_parts()));

		if (!m_form_open && m_form_amount == 0.0f) {
			m_form.clear();
		}
	}

	if (m_flash_account) {
		m_flash = animation::step_toward(m_flash, 0.0f, K_FLASH_SECONDS, t_delta_seconds);

		if (m_flash == 0.0f) {
			m_flash_account.reset();
		}
	}

	update_marquee(t_delta_seconds);

	const bool busy = m_scroll.m_dragging || m_list.m_drag.lifted || m_list.m_selection.m_box.has_value() || open_menu() != nullptr;
	m_hovered       = busy ? Hit{} : hit_at(m_mouse);

	for (const Target target : each<Target>()) {
		const bool lit = m_hovered.target == target;

		if (lit) {
			m_target_index[target] = m_hovered.index;
		}

		m_target_hover[target] = animation::ease_toward(m_target_hover[target], lit ? 1.0f : 0.0f, K_HOVER_EASE_RATE, t_delta_seconds);
	}

	const std::optional<u32> hovered_row = is_row_target(m_hovered.target) ? std::optional{m_hovered.index} : std::nullopt;
	m_list.ease_hover(hovered_row, accounts.count, t_delta_seconds);

	update_drag(t_delta_seconds);
	update_tooltip(layout);
	m_tooltip.update(t_delta_seconds);

	const Rect region_anchor = form_shown() ? dialog_parts().form.riot_id_box : Rect{};
	m_region_list.update(t_delta_seconds, region_anchor, m_bounds);
	m_rank_menu.update(t_delta_seconds, layout.rank_filter, m_bounds);
	m_choice_menu.update(t_delta_seconds, menu_anchor(layout), m_bounds);
}

auto LibraryView::on_pointer_down(Vec2 t_point) -> void
{
	if (ListPopup* menu = open_menu()) {
		menu->on_pointer_down(t_point);
		return;
	}

	if (m_banner_edit) {
		press_in_banner_edit(t_point);
		return;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	if (!m_form_open && m_scroll.on_pointer_down(t_point, scroll_geometry(layout, accounts))) return;
	if (m_form_open && m_dialog_scroll.on_pointer_down(t_point, dialog_scroll(dialog_parts()))) return;

	const Hit hit = hit_at(t_point);
	m_pressed     = hit;

	const bool on_search = hit.target == Target::SEARCH || hit.target == Target::SEARCH_CLEAR;
	const bool on_form   = hit.target == Target::DIALOG && (hit.form.part == FormPart::FIELD || hit.form.part == FormPart::REVEAL || hit.form.part == FormPart::NONE);

	if (!on_search) {
		focus_search(false);
	}

	if (!on_form) {
		m_form.focus(std::nullopt);
	}

	switch (hit.target) {
		using enum Target;

		case SEARCH: {
			const Rect text_area = controls::search_text_rect(layout.search, K_SEARCH_INSET);

			focus_search(true);
			m_search.on_pointer_down(m_fonts->secondary, text_area, t_point.x);
			break;
		}

		case DIALOG: {
			if (hit.form.part == FormPart::FIELD) {
				const FormLayout form = dialog_parts().form;

				m_form.focus(hit.form.field);
				m_form.m_fields[hit.form.field].on_pointer_down(m_fonts->body, m_form_view.field_text_rect(form, hit.form.field), t_point.x);
			}

			break;
		}

		case ROW: {
			if (can_select() && m_list.select_with_modifiers(hit.index)) {
				m_pressed = Hit{};
				break;
			}

			m_list.m_drag.pressed_row = hit.index;
			m_list.m_drag.press_point = t_point;
			break;
		}

		case NONE: {
			if (can_select() && !shows_cards() && accounts.count > 0 && marquee_area(layout).contains(t_point)) {
				const os::Modifiers held     = os::modifiers();
				const bool          additive = held.shortcut || held.shift;
				m_list.m_selection.begin_box(t_point, first_row_y(layout), additive);
			}

			break;
		}

		default: {
			break;
		}
	}
}

auto LibraryView::on_pointer_move(Vec2 t_point) -> bool
{
	if (ListPopup* menu = open_menu()) {
		menu->on_pointer_move(t_point);
		return true;
	}

	if (m_banner_edit && m_banner_edit->grab_y) {
		set_banner_focus(m_banner_edit->grab_focus - (t_point.y - *m_banner_edit->grab_y) * banner_focus_per_pixel());
		return true;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	bool                  handled  = false;

	if (m_search.m_selecting) {
		const Rect text_area = controls::search_text_rect(layout.search, K_SEARCH_INSET);
		m_search.on_pointer_move(m_fonts->secondary, text_area, t_point.x);
		handled = true;
	}

	if (form_shown() && m_form.is_selecting_text()) {
		const FormLayout form = dialog_parts().form;

		for (const EditField field : each<EditField>()) {
			TextInput* input = &m_form.m_fields[field];
			if (!input->m_selecting) continue;

			input->on_pointer_move(m_fonts->body, m_form_view.field_text_rect(form, field), t_point.x);
			handled = true;
		}
	}

	if (m_scroll.m_dragging) {
		m_scroll.on_pointer_move(t_point.y, scroll_geometry(layout, accounts));
		return true;
	}

	if (m_dialog_scroll.m_dragging) {
		m_dialog_scroll.on_pointer_move(t_point.y, dialog_scroll(dialog_parts()));
		return true;
	}

	if (m_list.m_selection.m_box) {
		m_list.m_selection.drag_box(t_point, first_row_y(layout), layout.slot_size.y, accounts.count);
		return true;
	}

	const RowDrag& drag = m_list.m_drag;

	if (drag.pressed_row && !drag.lifted && can_select() && m_list.can_reorder()) {
		const float dx             = t_point.x - drag.press_point.x;
		const float dy             = t_point.y - drag.press_point.y;
		const bool  past_threshold = dx * dx + dy * dy > K_DRAG_THRESHOLD * K_DRAG_THRESHOLD;

		if (past_threshold && *drag.pressed_row < accounts.count) {
			lift_row(*drag.pressed_row, drag.press_point);
		}
	}

	return handled || m_list.m_drag.lifted;
}

auto LibraryView::on_pointer_up(Vec2 t_point) -> bool
{
	if (m_region_list.m_open) {
		if (const std::optional<u32> chosen = m_region_list.on_pointer_up(t_point)) {
			m_form.choose_region(*chosen);
		}

		m_pressed = Hit{};
		return true;
	}

	if (m_rank_menu.m_open || m_choice_menu.m_open) {
		ListPopup* menu = open_menu();

		if (const std::optional<u32> chosen = menu->on_pointer_up(t_point)) {
			choose_from_menu(*chosen);
		}

		m_pressed = Hit{};
		return true;
	}

	if (m_banner_edit) {
		release_in_banner_edit(t_point);
		return true;
	}

	m_search.on_pointer_up();
	m_form.end_text_selection();

	if (m_scroll.m_dragging) {
		m_scroll.on_pointer_up();
		m_pressed     = Hit{};
		m_list.m_drag = RowDrag{};
		return true;
	}

	if (m_dialog_scroll.m_dragging) {
		m_dialog_scroll.on_pointer_up();
		m_pressed = Hit{};
		return true;
	}

	if (m_list.m_selection.m_box) {
		m_list.m_selection.end_box();
		m_pressed = Hit{};
		return true;
	}

	if (m_list.m_drag.lifted) {
		drop_row();
		m_pressed = Hit{};
		return true;
	}

	m_list.m_drag.pressed_row.reset();

	const Hit pressed = std::exchange(m_pressed, Hit{});
	if (pressed.target == Target::NONE) return false;

	if (hit_at(t_point) == pressed) {
		click_target(pressed);
	}

	return true;
}

auto LibraryView::on_right_click(Vec2 t_point) -> void
{
	if (m_banner_edit || open_menu() != nullptr) return;

	const Hit             hit      = hit_at(t_point);
	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	if (hit.target == Target::BANNER) {
		m_commands->push(Command{.type = CommandType::SHOW_BANNER_MENU, .game = m_list.m_game, .position = t_point});
		return;
	}

	if (hit.target == Target::SEARCH) {
		const Rect text_area = controls::search_text_rect(layout.search, K_SEARCH_INSET);

		focus_search(true);
		m_search.on_right_click(m_fonts->secondary, text_area, t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_search});
		return;
	}

	if (hit.target == Target::DIALOG && hit.form.part == FormPart::FIELD) {
		const FormLayout form      = dialog_parts().form;
		const Rect       text_area = m_form_view.field_text_rect(form, hit.form.field);
		TextInput*       input     = &m_form.m_fields[hit.form.field];

		m_form.focus(hit.form.field);
		input->on_right_click(m_fonts->body, text_area, t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = input});
		return;
	}

	if (is_row_target(hit.target) && hit.index < accounts.count && !m_list.m_drag.lifted) {
		RowSelection* selection = &m_list.m_selection;

		if (!selection->contains(hit.index)) {
			selection->clear();
		}

		const Command menu{.type = CommandType::SHOW_ACCOUNT_MENU, .position = t_point, .account = accounts.refs[hit.index], .picked = selection->count()};
		m_commands->push(menu);
	}
}

auto LibraryView::on_scroll(float t_wheel_delta) -> void
{
	if (ListPopup* menu = open_menu()) {
		menu->on_scroll(t_wheel_delta);
		return;
	}

	if (m_banner_edit) {
		if (art_rect().contains(m_mouse) && !m_banner_edit->grab_y) {
			set_banner_focus(m_library->games[m_banner_edit->game].banner_focus_y - t_wheel_delta * K_BANNER_WHEEL_STEP * banner_focus_per_pixel());
		}

		return;
	}

	if (m_form_open) {
		m_dialog_scroll.on_scroll(t_wheel_delta, dialog_scroll(dialog_parts()));
		return;
	}

	const ScrollGeometry geometry = scroll_geometry(layout(), m_list.rows());
	m_scroll.on_scroll(t_wheel_delta, geometry);
}

auto LibraryView::on_key_down(os::Key t_key) -> bool
{
	if (m_region_list.m_open) {
		if (const std::optional<u32> chosen = m_region_list.on_key_down(t_key)) {
			m_form.choose_region(*chosen);
		}

		return true;
	}

	if (m_rank_menu.m_open || m_choice_menu.m_open) {
		if (const std::optional<u32> chosen = open_menu()->on_key_down(t_key)) {
			choose_from_menu(*chosen);
		}

		return true;
	}

	if (m_banner_edit) {
		if (t_key == os::Key::ENTER || t_key == os::Key::ESCAPE) {
			finish_banner_edit(t_key == os::Key::ENTER);
		}

		return true;
	}

	if (m_list.m_drag.lifted) {
		if (t_key == os::Key::ESCAPE) {
			cancel_drag();
		}

		return true;
	}

	if (m_list.m_selection.m_box) {
		if (t_key == os::Key::ESCAPE) {
			m_list.m_selection.cancel_box();
		}

		return true;
	}

	if (const std::optional<EditField> field = m_form.focused_field()) {
		switch (t_key) {
			using enum os::Key;

			case TAB: {
				const EditField next = m_form.next_field(os::modifiers().shift);
				m_form.focus(next);
				reveal_field(next);
				return true;
			}

			case ENTER: {
				save_form();
				return true;
			}

			case ESCAPE: {
				close_form(true);
				return true;
			}

			default: {
				m_form.m_fields[*field].on_key_down(t_key);
				return true;
			}
		}
	}

	if (m_search.m_focused) {
		const bool escape = t_key == os::Key::ESCAPE;

		if (escape && !m_search.value().empty()) {
			m_search.set_value("");
		} else if (escape || t_key == os::Key::ENTER) {
			focus_search(false);
		} else {
			m_search.on_key_down(t_key);
		}

		refresh_search();
		return true;
	}

	if (m_form_open) {
		switch (t_key) {
			using enum os::Key;

			case ESCAPE: {
				close_form(true);
				return true;
			}

			case ENTER: {
				save_form();
				return true;
			}

			case TAB: {
				m_form.focus(EditField::RIOT_ID);
				return true;
			}

			default: {
				break;
			}
		}
	}

	if (t_key == os::Key::ESCAPE && m_list.m_selection.m_rows.any()) {
		m_list.m_selection.clear();
		return true;
	}

	if (t_key == os::Key::A && os::modifiers().shortcut && can_select()) {
		m_list.m_selection.select_block(0, m_list.rows().count);
		return true;
	}

	return false;
}

auto LibraryView::on_char(u32 t_character) -> bool
{
	if (ListPopup* menu = open_menu()) {
		menu->on_char(t_character);
		return true;
	}

	if (const std::optional<EditField> field = m_form.focused_field()) {
		m_form.type(t_character);
		return true;
	}

	if (!m_search.m_focused) {
		const bool printable = t_character > ' ' && t_character != 0x7F;
		if (!m_list.has_game() || m_form_open || m_list.m_drag.lifted || !printable) return false;

		focus_search(true);
	}

	m_search.on_char(t_character);
	refresh_search();

	return true;
}

auto LibraryView::cancel_press() -> void
{
	m_pressed = Hit{};
	m_list.m_selection.end_box();

	if (m_list.m_drag.lifted) {
		drop_row();
	} else {
		m_list.m_drag = RowDrag{};
	}

	if (m_scroll.m_dragging) {
		m_scroll.on_pointer_up();
	}

	if (m_dialog_scroll.m_dragging) {
		m_dialog_scroll.on_pointer_up();
	}
}

auto LibraryView::cursor() const -> CursorKind
{
	if (m_region_list.m_open) return m_region_list.cursor(m_mouse);
	if (m_rank_menu.m_open) return m_rank_menu.cursor(m_mouse);
	if (m_choice_menu.m_open) return m_choice_menu.cursor(m_mouse);
	if (m_banner_edit) return banner_edit_cursor();
	if (m_list.m_drag.lifted) return CursorKind::MOVE;
	if (m_list.m_selection.m_box) return CursorKind::ARROW;
	if (m_scroll.m_dragging || m_dialog_scroll.m_dragging) return CursorKind::DRAG;
	if (m_search.m_selecting || m_form.is_selecting_text()) return CursorKind::I_BEAM;

	const Hit hit = hit_at(m_mouse);

	switch (hit.target) {
		using enum Target;

		case SEARCH: {
			return CursorKind::I_BEAM;
		}

		case SYNC: {
			return m_refreshing ? CursorKind::ARROW : CursorKind::HAND;
		}

		case DIALOG: {
			if (m_dialog_scroll.is_over_track(m_mouse, dialog_scroll(dialog_parts()))) return CursorKind::HAND;

			return m_form_view.cursor(m_form, hit.form);
		}

		case BANNER:
		case SCRIM: {
			return CursorKind::ARROW;
		}

		case NONE:
		case ROW: {
			const ScrollGeometry geometry   = scroll_geometry(layout(), m_list.rows());
			const bool           over_track = m_scroll.is_over_track(m_mouse, geometry);
			return over_track ? CursorKind::HAND : CursorKind::ARROW;
		}

		default: {
			return CursorKind::HAND;
		}
	}
}

auto LibraryView::draw_backdrop(DrawList* t_draw_list, u8 t_alpha) const -> void
{
	const Game* arriving  = shown_game();
	const Game* leaving   = m_leaving_game ? &m_library->games[*m_leaving_game] : nullptr;
	const bool  new_shown = arriving != nullptr && arriving->banner != nullptr;
	const bool  old_shown = leaving != nullptr && leaving->banner != nullptr;
	const float appear    = eased_in_out(m_art_appear);
	const float alpha     = static_cast<float>(t_alpha) / 255.0f;
	const float new_art   = new_shown ? appear * alpha : 0.0f;
	const float old_art   = old_shown ? m_leaving_art * (new_shown ? art_left_under(appear) : 1.0f - appear) * alpha : 0.0f;

	if (old_art > 0.0f) {
		draw_art(t_draw_list, *leaving, art_rect(), old_art);
	}

	if (new_art > 0.0f) {
		draw_art(t_draw_list, *arriving, art_rect(), new_art);
	}

	const float shown = combined_art(old_art, new_art);
	if (shown <= 0.0f) return;

	const Rect  art       = art_rect();
	const Color shade_top = with_alpha(g_theme.window, to_alpha(K_TOP_SHADE_SHARE * shown));
	const Color clear     = with_alpha(g_theme.window, 0);
	t_draw_list->add_gradient(Rect{m_bounds.x, art.y, art.right() - m_bounds.x, K_TOP_SHADE_HEIGHT}, shade_top, shade_top, clear, clear);
}

auto LibraryView::draw_art(DrawList* t_draw_list, const Game& t_game, Rect t_art, float t_amount) const -> void
{
	const float  opacity = art_opacity() * t_amount;
	const UvRect crop    = cover_uv_from(t_art.w / t_art.h, t_game.banner->aspect(), t_game.banner_focus_y);

	const auto shade = [&](float t_x, float t_y) { return with_alpha(K_COLOR_IMAGE, to_alpha(opacity * art_mask(t_y) * art_side(t_x))); };
	const auto u_at  = [&](float t_x) { return crop.u0 + (crop.u1 - crop.u0) * t_x; };
	const auto v_at  = [&](float t_y) { return crop.v0 + (crop.v1 - crop.v0) * t_y; };

	t_draw_list->push_clip(t_art);

	for (const usize row : std::views::iota(usize{1}, std::size(K_ART_ROWS))) {
		const float top    = K_ART_ROWS[row - 1];
		const float bottom = K_ART_ROWS[row];

		for (const usize column : std::views::iota(usize{1}, std::size(K_ART_COLUMNS))) {
			const float  left  = K_ART_COLUMNS[column - 1];
			const float  right = K_ART_COLUMNS[column];
			const Rect   cell{t_art.x + t_art.w * left, t_art.y + t_art.h * top, t_art.w * (right - left), t_art.h * (bottom - top)};
			const UvRect uv{u_at(left), v_at(top), u_at(right), v_at(bottom)};

			t_draw_list->add_shaded_image(cell, t_game.banner, uv, shade(left, top), shade(right, top), shade(left, bottom), shade(right, bottom));
		}
	}

	t_draw_list->pop_clip();
}

auto LibraryView::sample_head_height() const -> float
{
	return std::max(m_fonts->display_strong.line_height(), K_CONTROL_HEIGHT);
}

auto LibraryView::sample_height() const -> float
{
	return K_HEAD_TOP + sample_head_height() + K_BODY_GAP + card_height() + K_HEAD_TOP;
}

auto LibraryView::draw_sample(DrawList* t_draw_list, Rect t_area, u8 t_alpha) const -> void
{
	const Game* game = shown_game();
	if (game == nullptr) return;

	const Font& title = m_fonts->display_strong;
	const float left  = t_area.x + K_PADDING_X;
	const float width = std::max(0.0f, t_area.w - K_PADDING_X * 2.0f);
	const Rect  head{left, t_area.y + K_HEAD_TOP, width, sample_head_height()};

	t_draw_list->push_clip(t_area);

	if (game->banner != nullptr) {
		draw_art(t_draw_list, *game, t_area, static_cast<float>(t_alpha) / 255.0f);
	}

	draw_text_truncated(t_draw_list, title, Vec2{left, title.centered_baseline(head)}, game->title, width, faded(g_theme.text, t_alpha));

	const VisibleAccounts accounts   = m_list.rows();
	const u32             columns    = std::max(static_cast<u32>((width + K_CARD_GAP) / (card_min_width() + K_CARD_GAP)), 1u);
	const float           card_width = std::floor((width - K_CARD_GAP * static_cast<float>(columns - 1)) / static_cast<float>(columns));
	const float           top        = head.bottom() + K_BODY_GAP;
	const Layout          shown      = layout();

	for (const u32 index : std::views::iota(0u, std::min(columns, accounts.count))) {
		const Rect card = on_pixels(Rect{left + static_cast<float>(index) * (card_width + K_CARD_GAP), top, card_width, card_height()});
		controls::draw_glass_blur(t_draw_list, card, rounded(K_CARD_RADIUS), controls::GlassSurface::CARD, t_alpha);
		draw_card(t_draw_list, shown, card, accounts.refs[index], K_MAX_VISIBLE_ACCOUNTS, true, t_alpha);
	}

	t_draw_list->pop_clip();
}

auto LibraryView::draw_header(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const Font& title     = m_fonts->display_strong;
	const Font& label     = m_fonts->secondary_strong;
	const Game& game      = m_library->games[*m_list.m_game];
	const Color accent    = m_settings->accent;
	const float title_end = m_banner_edit ? t_layout.banner_hint_x : t_layout.header.right() - K_PADDING_X;
	const float room      = std::max(0.0f, title_end - K_TITLE_GAP - t_layout.title_baseline.x);

	draw_text_truncated(t_draw_list, title, t_layout.title_baseline, game.title, room, faded(g_theme.text, scaled_alpha(t_alpha, eased_out(m_game_appear))));

	if (m_banner_edit) {
		draw_banner_edit(t_draw_list, t_layout, t_alpha);
		return;
	}

	const Rect add = t_layout.add;
	const Rect add_icon{snapped_to_pixel(add.x + K_BUTTON_PAD_X), snapped_to_pixel(add.center().y - K_BUTTON_ICON * 0.5f), K_BUTTON_ICON, K_BUTTON_ICON};

	draw_quiet_surface(t_draw_list, add, m_target_hover[Target::ADD], t_alpha);
	t_draw_list->add_image(add_icon, m_assets->texture(Asset::ICON_ADD), faded(g_theme.text, t_alpha));
	draw_text(t_draw_list, label, Vec2{snapped_to_pixel(add_icon.right() + K_BUTTON_ICON_GAP), label.centered_baseline(add)}, K_ADD_LABEL, faded(g_theme.text, t_alpha));

	if (t_layout.sync.w <= 0.0f) return;

	const Rect  sync  = t_layout.sync;
	const float hover = m_refreshing ? 0.0f : m_target_hover[Target::SYNC];
	const Color ink   = m_refreshing ? accent : g_theme.text;
	const Rect  icon  = icon_button_rect(sync, K_BUTTON_ICON);
	const float angle = m_sync_spin.turn * std::numbers::pi_v<float> * 2.0f;

	const u8 sync_alpha = scaled_alpha(t_alpha, m_ranked_controls);

	draw_quiet_surface(t_draw_list, sync, hover, sync_alpha);
	t_draw_list->add_rotated_image(icon, angle, m_assets->texture(Asset::ICON_SYNC), faded(ink, sync_alpha));
}

auto LibraryView::draw_filter(DrawList* t_draw_list, Rect t_rect, FilterMenu t_menu, u8 t_alpha) const -> void
{
	if (t_rect.w <= 0.0f) return;

	const Font&            font   = m_fonts->secondary;
	const Font&            strong = m_fonts->secondary_strong;
	const std::string_view words[]{{}, K_RANK_WORD, K_REGION_WORD, K_SORT_WORD};
	const Target           owner  = filter_target(t_menu);
	const bool             open   = m_menu == t_menu && (m_rank_menu.m_open || m_choice_menu.m_open);
	const float            lit    = open ? 1.0f : m_target_hover[owner];
	const bool             set    = t_menu == FilterMenu::RANK ? m_list.m_view.tier.has_value() : (t_menu == FilterMenu::REGION && m_list.m_view.region[0] != '\0');
	const Color            accent = m_settings->accent;
	char                   buffer[48];

	draw_quiet_surface(t_draw_list, t_rect, lit, t_alpha);

	if (set) {
		t_draw_list->add_rounded_rect(t_rect, rounded(K_CONTROL_RADIUS), faded(with_alpha(accent, to_alpha(K_FILTER_SET_TINT)), t_alpha));
	}

	const float            baseline = font.centered_baseline(t_rect);
	const std::string_view word     = words[std::to_underlying(t_menu)];
	const std::string_view value    = filter_label(t_menu, buffer);
	const Vec2             word_at{t_rect.x + K_FILTER_PAD_LEFT, baseline};
	const Vec2             value_at{word_at.x + text_width(font, word) + K_FILTER_WORD_GAP, baseline};
	const Color            word_ink  = set ? g_theme.text : mix(g_theme.text_dim, g_theme.text, lit);
	const Color            value_ink = set ? accent : g_theme.text;
	const Rect             chevron{t_rect.right() - K_FILTER_PAD_RIGHT - K_FILTER_CHEVRON.x, t_rect.center().y - K_FILTER_CHEVRON.y * 0.5f, K_FILTER_CHEVRON.x, K_FILTER_CHEVRON.y};

	draw_text(t_draw_list, font, word_at, word, faded(word_ink, t_alpha));
	draw_text(t_draw_list, strong, value_at, value, faded(value_ink, t_alpha));
	controls::draw_chevron(t_draw_list, chevron, false, faded(word_ink, scaled_alpha(t_alpha, K_CHEVRON_SHARE)));
}

auto LibraryView::draw_view_button(DrawList* t_draw_list, Rect t_rect, Asset t_icon, bool t_on, u8 t_alpha) const -> void
{
	const Target target = t_icon == Asset::ICON_GRID ? Target::CARDS_VIEW : Target::LIST_VIEW;
	const float  hover  = m_target_hover[target];
	const Rect   face   = t_rect.inset(K_VIEW_INSET);

	if (t_on) {
		draw_lift(t_draw_list, face, K_VIEW_ON_SHARE, 1.0f, t_alpha);
	} else {
		draw_lift(t_draw_list, face, K_LIFT_STRONG, hover, t_alpha);
	}

	const Color ink = t_on ? g_theme.text : mix(g_theme.text_dim, g_theme.text, hover);
	t_draw_list->add_image(icon_button_rect(t_rect, K_VIEW_ICON), m_assets->texture(t_icon), faded(ink, t_alpha));
}

auto LibraryView::draw_search(DrawList* t_draw_list, Rect t_search, u8 t_alpha) -> void
{
	const CornerRadii radii  = rounded(K_CONTROL_RADIUS);
	const Color       accent = m_settings->accent;
	const float       focus  = m_search.focus_amount();
	const Color       border = mix_with_alpha(lift_fill(K_HAIR_STRONG), accent, focus);

	draw_control_shadow(t_draw_list, t_search, t_alpha);
	controls::draw_focus_glow(t_draw_list, t_search, K_CONTROL_RADIUS, K_FOCUS_GLOW_BLUR, faded(with_alpha(accent, to_alpha(K_FOCUS_GLOW_SHARE)), t_alpha), focus);
	controls::draw_glass(t_draw_list, t_search, radii, controls::GlassSurface::SOFT, t_alpha, false);
	t_draw_list->add_rounded_outline(t_search, radii, lerp(1.0f, K_FOCUS_BORDER, focus), faded(border, t_alpha));

	controls::draw_search_contents(t_draw_list, m_fonts->secondary, t_search, K_SEARCH_INSET, &m_search, m_mouse, accent, t_alpha, controls::PlaceholderPlacement::LEADING);
}

auto LibraryView::draw_toolbar(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	draw_search(t_draw_list, t_layout.search, t_alpha);

	draw_filter(t_draw_list, t_layout.rank_filter, FilterMenu::RANK, scaled_alpha(t_alpha, m_ranked_controls));
	draw_filter(t_draw_list, t_layout.region_filter, FilterMenu::REGION, t_alpha);
	draw_filter(t_draw_list, t_layout.sort_filter, FilterMenu::SORT, t_alpha);

	const Rect toggle{t_layout.cards_view.x, t_layout.cards_view.y, t_layout.list_view.right() - t_layout.cards_view.x, t_layout.cards_view.h};
	draw_quiet_surface(t_draw_list, toggle, 0.0f, t_alpha);

	draw_view_button(t_draw_list, t_layout.cards_view, Asset::ICON_GRID, shows_cards(), t_alpha);
	draw_view_button(t_draw_list, t_layout.list_view, Asset::ICON_LIST, !shows_cards(), t_alpha);
}

auto LibraryView::draw_banner_edit(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const Color accent    = m_settings->accent;
	const Rect  cancel    = t_layout.banner_cancel;
	const Rect  done      = t_layout.banner_done;
	const Rect  art       = art_rect();
	const Rect  frame{m_bounds.x, art.y, m_bounds.w, art.h};

	t_draw_list->add_rect_outline(frame.inset(K_BANNER_EDIT_BORDER * 0.5f), K_BANNER_EDIT_BORDER, faded(accent, t_alpha));
	draw_text(t_draw_list, secondary, Vec2{t_layout.banner_hint_x, secondary.centered_baseline(cancel)}, K_REPOSITION_HINT, faded(g_theme.text, t_alpha));

	draw_quiet_button(t_draw_list, secondary, cancel, K_CANCEL_LABEL, m_target_hover[Target::BANNER_CANCEL], t_alpha);
	controls::draw_button(t_draw_list, m_fonts->secondary_strong, done, K_DONE_LABEL, controls::ButtonStyle::ACCENT, accent, true, done.contains(m_mouse), t_alpha);
}

auto LibraryView::draw_tool(DrawList* t_draw_list, Rect t_tool, Asset t_icon, Color t_ink, float t_hover, u8 t_alpha) const -> void
{
	draw_lift(t_draw_list, t_tool, K_LIFT_STRONG, t_hover, t_alpha);
	t_draw_list->add_image(icon_button_rect(t_tool, K_TOOL_ICON), m_assets->texture(t_icon), faded(mix(t_ink, g_theme.text, t_hover), t_alpha));
}

auto LibraryView::draw_login_button(DrawList* t_draw_list, Rect t_button, float t_hover, u8 t_alpha) const -> void
{
	const Font&       font   = m_fonts->secondary_strong;
	const Color       accent = m_settings->accent;
	const CornerRadii radii  = rounded(K_CONTROL_RADIUS);
	const Color       ink    = mix(g_theme.text, controls::contrasting_theme_text(accent), t_hover);

	t_draw_list->add_rounded_rect(t_button, radii, faded(lift_fill(K_LIFT_SHARE), t_alpha));
	t_draw_list->add_rounded_outline(t_button, radii, 1.0f, faded(lift_fill(K_HAIR), t_alpha));
	t_draw_list->add_rounded_rect(t_button, radii, faded(accent, scaled_alpha(t_alpha, t_hover)));

	const float label_w = text_width(font, K_LOGIN_LABEL);
	const float total   = K_PLAY_SIZE + K_PLAY_GAP + label_w;
	const float left    = snapped_to_pixel(t_button.center().x - total * 0.5f);

	draw_play(t_draw_list, Vec2{left, t_button.center().y}, faded(ink, t_alpha));
	draw_text(t_draw_list, font, Vec2{left + K_PLAY_SIZE + K_PLAY_GAP, font.centered_baseline(t_button)}, K_LOGIN_LABEL, faded(ink, t_alpha));
}

auto LibraryView::draw_labels(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const Font&    caption  = m_fonts->caption_strong;
	const Rect     labels   = t_layout.labels;
	const Columns& columns  = t_layout.columns;
	const float    baseline = caption.centered_baseline(labels);
	const char*    rate     = account_badges::win_rate_title(*shown_game()) == "Top 4" ? "TOP 4" : "WIN RATE";

	const auto label = [&](bool t_shown, float t_x, std::string_view t_text, std::optional<AccountSort> t_sort) {
		if (!t_shown) return;

		const bool  active = t_sort && *t_sort == m_list.m_view.sort;
		const float lit    = t_sort ? hover_amount(Target::COLUMN, std::to_underlying(*t_sort)) : 0.0f;
		const Color ink    = active ? g_theme.text : mix(g_theme.text_faint, g_theme.text_dim, lit);
		const Vec2  at{labels.x + t_x, baseline};

		draw_tracked_text(t_draw_list, caption, at, t_text, K_HEADING_TRACKING, faded(ink, t_alpha));

		if (!active) return;

		const float x = at.x + tracked_text_width(caption, t_text, K_HEADING_TRACKING) + K_SORT_CHEVRON_GAP;
		controls::draw_chevron(t_draw_list, Rect{x, labels.center().y - K_SORT_CHEVRON.y * 0.5f, K_SORT_CHEVRON.x, K_SORT_CHEVRON.y}, false, faded(ink, t_alpha));
	};

	const float rank_heading = columns.rank + std::round((K_EMBLEM_BOX - tracked_text_width(caption, "RANK", K_HEADING_TRACKING)) * 0.5f);

	label(true, columns.account, "ACCOUNT", AccountSort::NAME);
	label(columns.show_rank, rank_heading, "RANK", AccountSort::RANK);
	label(columns.show_win_rate, columns.win_rate, rate, AccountSort::WIN_RATE);
	label(columns.show_region, columns.region, "REGION", std::nullopt);
	label(columns.show_played, columns.played, "LAST PLAYED", AccountSort::LAST_PLAYED);
}

auto LibraryView::draw_slot(DrawList* t_draw_list, const Layout& t_layout, Rect t_slot, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	if (shows_cards()) {
		draw_card(t_draw_list, t_layout, t_slot, t_account, t_index, t_raised, t_alpha);
	} else {
		draw_row(t_draw_list, t_layout, t_slot, t_account, t_index, t_raised, t_alpha);
	}
}

auto LibraryView::draw_slot_highlights(DrawList* t_draw_list, Rect t_slot, float t_radius, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	const Color accent    = m_settings->accent;
	const Rect  highlight = shows_cards() ? t_slot : t_slot.inset(0.0f, K_HIGHLIGHT_INSET_Y);

	if (m_list.m_selection.contains(t_index)) {
		const Color picked = with_alpha(accent, static_cast<u8>(K_SELECTED_ALPHA * t_alpha / 255.0f));
		t_draw_list->add_rounded_rect(highlight, rounded(t_radius), picked);
	}

	if (m_flash_account == t_account && m_flash > 0.0f) {
		const Color flash = with_alpha(accent, static_cast<u8>(K_FLASH_ALPHA * m_flash * t_alpha / 255.0f));
		t_draw_list->add_rounded_rect(t_slot, rounded(t_radius), flash);
	}

	if (form_shown() && m_form.m_account == t_account && !t_raised) {
		t_draw_list->add_rounded_outline(highlight, rounded(t_radius), K_EDITED_OUTLINE, faded(accent, scaled_alpha(t_alpha, m_form_amount)));
	}
}

auto LibraryView::draw_rank_block(DrawList* t_draw_list, Rect t_area, float t_emblem_size, const Account& t_account, u8 t_alpha) const -> void
{
	using account_badges::Standing;

	const Font&     caption   = m_fonts->caption;
	const Font&     secondary = m_fonts->secondary;
	const Standing  state     = account_badges::standing(t_account, ranked_game());
	const QueueRank rank      = t_account.stats.main_rank(ranked_game());
	const Rect      emblem_box{t_area.x, t_area.center().y - K_EMBLEM_BOX * 0.5f, K_EMBLEM_BOX, K_EMBLEM_BOX};
	const Rect      emblem = emblem_box.centered(t_emblem_size, t_emblem_size);
	const float     text_x = t_area.x + rank_text_inset(t_emblem_size);
	const float     room   = std::max(0.0f, t_area.right() - text_x);
	const float     block  = caption.line_height() + K_LINE_GAP + secondary.line_height();
	const float     top    = snapped_to_pixel(t_area.center().y - block * 0.5f);
	const Vec2      first{text_x, top + caption.ascent};
	const Vec2      second{text_x, top + caption.line_height() + K_LINE_GAP + secondary.ascent};
	char            first_text[32];
	char            second_text[32];

	if (state == Standing::LOOKING_UP) {
		account_badges::draw_placeholder(t_draw_list, emblem_box, t_alpha);
		account_badges::draw_placeholder(t_draw_list, Rect{text_x, top + caption.line_height() - K_TIER_PLACEHOLDER.y, K_TIER_PLACEHOLDER.x, K_TIER_PLACEHOLDER.y}, t_alpha);
		account_badges::draw_placeholder(t_draw_list, Rect{text_x, top + caption.line_height() + K_LINE_GAP, K_LP_PLACEHOLDER.x, K_LP_PLACEHOLDER.y}, t_alpha);
		return;
	}

	const std::optional<Asset> unranked = account_badges::emblem_image(ranked_game(), QueueRank{});

	if (state != Standing::RANKED) {
		const u32              level_number = t_account.stats.level_in(ranked_game());
		const std::string_view level        = level_number > 0 ? format_into(second_text, "Level {}", level_number) : std::string_view{};

		account_badges::draw_rank_image(t_draw_list, m_assets, emblem, unranked, scaled_alpha(t_alpha, K_UNRANKED_EMBLEM));
		draw_caps(t_draw_list, m_fonts->caption_strong, first, uppercased("Unranked", first_text), K_TIER_TRACKING, room, faded(g_theme.text_faint, t_alpha));
		draw_text_truncated(t_draw_list, secondary, second, level, room, faded(g_theme.text_dim, t_alpha));
		return;
	}

	const Color            tier  = account_badges::tier_color(rank.tier).value_or(g_theme.text);
	const Color            shown = is_light_theme() ? mix(tier, g_theme.text, 0.28f) : tier;
	char                   label[32];
	const std::string_view title = uppercased(account_badges::tier_label(ranked_game(), rank, label), first_text);
	const std::string_view lp    = account_badges::rank_detail(ranked_game(), rank, second_text);

	account_badges::draw_rank_image(t_draw_list, m_assets, emblem, account_badges::emblem_image(ranked_game(), rank), t_alpha);
	draw_caps(t_draw_list, m_fonts->caption_strong, first, title, K_TIER_TRACKING, room, faded(shown, t_alpha));

	draw_text_truncated(t_draw_list, secondary, second, lp, room, faded(g_theme.text_dim, t_alpha));

	if (ranked_game() == RankedGame::VALORANT) return;

	const float bar_x = second.x + text_width(secondary, K_WIDEST_LP) + K_LP_BAR_GAP;
	const float bar_w = std::min(t_area.right() - bar_x, K_LP_BAR_MAX);
	if (bar_w < K_LP_BAR_MIN) return;

	const float bar_y = snapped_to_pixel(second.y - secondary.ascent * 0.5f - K_LP_BAR_HEIGHT * 0.5f);
	const Rect  track{bar_x, bar_y, bar_w, K_LP_BAR_HEIGHT};

	const Rect fill{bar_x, bar_y, snapped_to_pixel(bar_w * lp_share(rank)), K_LP_BAR_HEIGHT};

	t_draw_list->add_rect(track, faded(lift_fill(K_LIFT_STRONG * 2.0f), t_alpha));

	if (fill.w > 0.0f) {
		t_draw_list->add_shadow(fill, K_LP_BAR_HEIGHT * 0.5f, K_LP_GLOW_BLUR, faded(with_alpha(tier, K_LP_GLOW_ALPHA), t_alpha));
	}

	t_draw_list->add_rect(fill, faded(tier, t_alpha));
}

auto LibraryView::draw_win_rate_block(DrawList* t_draw_list, Rect t_area, const Account& t_account, bool t_right_aligned, u8 t_alpha) const -> void
{
	const Font&              body    = m_fonts->body_strong;
	const Font&              caption = m_fonts->caption;
	const QueueRank&         rank    = t_account.stats.main_rank(ranked_game());
	const bool               ranked  = account_badges::standing(t_account, ranked_game()) == account_badges::Standing::RANKED;
	const std::optional<u32> percent = ranked ? rank.win_rate_percent() : std::nullopt;

	if (!percent) {
		if (!t_right_aligned) {
			draw_text(t_draw_list, m_fonts->secondary, Vec2{t_area.x, m_fonts->secondary.centered_baseline(t_area)}, "-", faded(g_theme.text_faint, t_alpha));
		}

		return;
	}

	char                   rate_text[16];
	char                   record_text[32];
	const std::string_view rate   = format_into(rate_text, "{}%", *percent);
	const std::string_view record = account_badges::record_label(ranked_game(), rank, record_text);
	const float            block  = body.line_height() + K_LINE_GAP + caption.line_height();
	const float            top    = snapped_to_pixel(t_area.center().y - block * 0.5f);
	const float            rate_x = t_right_aligned ? t_area.right() - text_width(body, rate) : t_area.x;
	const float            rec_x  = t_right_aligned ? t_area.right() - text_width(caption, record) : t_area.x;
	const Color            ink    = *percent >= K_GOOD_WIN_RATE ? g_theme.success : g_theme.text;

	draw_text(t_draw_list, body, Vec2{snapped_to_pixel(rate_x), top + body.ascent}, rate, faded(ink, t_alpha));
	draw_text(t_draw_list, caption, Vec2{snapped_to_pixel(rec_x), top + body.line_height() + K_LINE_GAP + caption.ascent}, record, faded(g_theme.text_faint, t_alpha));
}

auto LibraryView::draw_row(DrawList* t_draw_list, const Layout& t_layout, Rect t_row, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	const Font&      body      = m_fonts->body;
	const Font&      secondary = m_fonts->secondary;
	const Font&      caption   = m_fonts->caption;
	const Columns&   columns   = t_layout.columns;
	const Account&   account   = *m_library->account(t_account);
	const Game&      game      = *shown_game();
	const Color      accent    = m_settings->accent;
	const float      hover     = t_raised ? 0.0f : m_list.m_hover[t_index];
	const RowActions actions   = row_actions(t_layout, t_row);

	if (t_raised && m_list.m_lift > 0.0f) {
		const u8 lift_alpha = scaled_alpha(t_alpha, m_list.m_lift);
		t_draw_list->add_bordered_rect(t_row, rounded(K_ROW_RADIUS), faded(g_theme.popup, lift_alpha), faded(g_theme.border, lift_alpha), 1.0f);
	}

	if (hover > 0.0f) {
		t_draw_list->add_rounded_rect(t_row, rounded(K_ROW_RADIUS), faded(lift_fill(K_LIFT_SHARE), scaled_alpha(t_alpha, hover)));
	}

	draw_slot_highlights(t_draw_list, t_row, K_ROW_RADIUS, t_account, t_index, t_raised, t_alpha);

	const Rect avatar_column{t_row.x + columns.avatar, t_row.y, K_AVATAR_COLUMN, t_row.h};
	const Rect icon = avatar_column.centered(K_LIST_ICON, K_LIST_ICON);

	if (shows_profiles()) {
		account_badges::draw_ringed_avatar(t_draw_list, m_assets, caption, icon, account, ranked_game(), g_theme.popup, t_alpha);
	} else if (game.icon != nullptr) {
		t_draw_list->add_image(icon, game.icon, faded(K_COLOR_IMAGE, t_alpha), rounded(K_GAME_ICON_RADIUS));
	}

	const float x          = t_row.x + columns.account;
	const bool  sub_line   = shows_profiles() || account.note[0] != '\0';
	const float block      = body.line_height() + K_LINE_GAP + secondary.line_height();
	const float block_y    = t_row.y + (t_row.h - block) * 0.5f;
	const float username_y = sub_line ? block_y + body.ascent : body.centered_baseline(t_row);
	const Vec2  sub_baseline{x, block_y + body.line_height() + K_LINE_GAP + secondary.ascent};

	if (shows_profiles()) {
		const Color link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index} ? hovered(accent) : accent;

		account_badges::draw_name(t_draw_list, m_fonts->body_strong, body, Vec2{x, username_y}, columns.account_width, account, g_theme.text, t_alpha);
		account_badges::draw_subline(t_draw_list, secondary, sub_baseline, columns.account_width, account, ranked_game(), link, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, m_fonts->body_strong, Vec2{x, username_y}, account.username, columns.account_width, faded(g_theme.text, t_alpha));

		if (account.note[0] != '\0') {
			draw_text_truncated(t_draw_list, secondary, sub_baseline, account.note, columns.account_width, faded(g_theme.text_dim, t_alpha));
		}
	}

	if (columns.show_rank) {
		const auto state = account_badges::standing(account, ranked_game());
		const bool known = state == account_badges::Standing::RANKED || state == account_badges::Standing::UNRANKED || state == account_badges::Standing::LOOKING_UP;

		if (known) {
			draw_rank_block(t_draw_list, Rect{t_row.x + columns.rank, t_row.y, columns.rank_width, t_row.h}, K_LIST_EMBLEM, account, t_alpha);
		}
	}

	if (columns.show_win_rate) {
		draw_win_rate_block(t_draw_list, Rect{t_row.x + columns.win_rate, t_row.y, columns.win_rate_width, t_row.h}, account, false, t_alpha);
	}

	if (columns.show_region && account.region[0] != '\0') {
		const Font& region = m_fonts->caption_strong;
		draw_tracked_text(t_draw_list, region, Vec2{t_row.x + columns.region, region.centered_baseline(t_row)}, account.region, K_REGION_TRACKING, faded(g_theme.text_faint, t_alpha));
	}

	if (columns.show_played) {
		char             relative[32];
		std::string_view played = K_NEVER;
		Color            color  = g_theme.text_faint;

		if (const i64 when = account.last_played[*m_list.m_game]; when != 0) {
			played = relative_time(when, std::time(nullptr), relative);
			color  = g_theme.text_dim;
		}

		draw_text_truncated(t_draw_list, secondary, Vec2{t_row.x + columns.played, secondary.centered_baseline(t_row)}, played, columns.played_width, faded(color, t_alpha));
	}

	if (hover > 0.0f) {
		draw_tool(t_draw_list, actions.edit, Asset::ICON_EDIT, g_theme.text_faint, hover_amount(Target::EDIT, t_index), scaled_alpha(t_alpha, hover));
	}

	draw_login_button(t_draw_list, actions.login, t_raised ? 0.0f : hover_amount(Target::LOGIN, t_index), t_alpha);
}

auto LibraryView::draw_card(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	const Font&       body      = m_fonts->body_strong;
	const Font&       secondary = m_fonts->secondary;
	const Font&       caption   = m_fonts->caption;
	const Account&    account   = *m_library->account(t_account);
	const Game&       game      = *shown_game();
	const float       hover     = t_raised ? 0.0f : m_list.m_hover[t_index];
	const CardParts   parts     = card_parts(t_card);
	const CornerRadii radii     = rounded(K_CARD_RADIUS);
	const Color       border    = lift_fill(K_HAIR + (K_HAIR_STRONG - K_HAIR) * hover);

	controls::draw_glass_tint(t_draw_list, t_card, radii, controls::GlassSurface::CARD, t_alpha);

	if (t_raised && m_list.m_lift > 0.0f) {
		t_draw_list->add_rounded_rect(t_card, radii, faded(g_theme.popup, scaled_alpha(t_alpha, m_list.m_lift)));
	}

	t_draw_list->add_rounded_outline(t_card, radii, 1.0f, faded(border, t_alpha));
	draw_slot_highlights(t_draw_list, t_card, K_CARD_RADIUS, t_account, t_index, t_raised, t_alpha);

	if (account.region[0] != '\0') {
		const Font& region = m_fonts->caption_strong;
		draw_tracked_text(t_draw_list, region, Vec2{parts.region.x, region.centered_baseline(parts.region)}, account.region, K_REGION_TRACKING, faded(g_theme.text_faint, t_alpha));
	}

	if (hover > 0.0f) {
		draw_tool(t_draw_list, parts.edit, Asset::ICON_EDIT, g_theme.text_faint, hover_amount(Target::EDIT, t_index), scaled_alpha(t_alpha, hover));
	}

	if (shows_profiles()) {
		account_badges::draw_framed_avatar(t_draw_list, m_assets, caption, parts.avatar, account, ranked_game(), g_theme.popup, t_alpha);
	} else if (game.icon != nullptr) {
		t_draw_list->add_image(parts.avatar, game.icon, faded(K_COLOR_IMAGE, t_alpha), rounded(K_GAME_ICON_RADIUS));
	}

	const float name_width = std::min(shows_profiles() ? account_badges::name_width(body, m_fonts->body, account) : text_width(body, account.username), parts.name.w);
	const Vec2  name_at{snapped_to_pixel(parts.name.center().x - name_width * 0.5f), parts.name.y + body.ascent};

	if (shows_profiles()) {
		account_badges::draw_name(t_draw_list, body, m_fonts->body, name_at, parts.name.w, account, g_theme.text, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, body, name_at, account.username, parts.name.w, faded(g_theme.text, t_alpha));
	}

	char             played_text[32];
	char             sub_text[160];
	std::string_view played = K_NEVER_PLAYED;

	if (const i64 when = account.last_played[*m_list.m_game]; when != 0) {
		played = relative_time(when, std::time(nullptr), played_text);
	}

	const std::string_view sub   = account.note[0] != '\0' ? format_into(sub_text, "{}{}{}", account.note, K_SEPARATOR, played) : played;
	const float            sub_w = std::min(text_width(secondary, sub), parts.sub.w);
	const Vec2             sub_at{snapped_to_pixel(parts.sub.center().x - sub_w * 0.5f), parts.sub.y + secondary.ascent};

	draw_text_truncated(t_draw_list, secondary, sub_at, sub, parts.sub.w, faded(g_theme.text_dim, t_alpha));

	if (shows_ranks()) {
		draw_card_standing(t_draw_list, t_layout, t_card, parts.standing, account, t_index, t_alpha);
	}

	draw_login_button(t_draw_list, parts.login, t_raised ? 0.0f : hover_amount(Target::LOGIN, t_index), t_alpha);
}

auto LibraryView::draw_card_standing(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, Rect t_area, const Account& t_account, u32 t_index, u8 t_alpha) const -> void
{
	using account_badges::Standing;

	const Font&    body      = m_fonts->body;
	const Font&    secondary = m_fonts->secondary;
	const Standing state     = account_badges::standing(t_account, ranked_game());
	const Rect     line{t_area.x, t_area.y + K_RANKLINE_PADDING, t_area.w, K_RANKLINE_HEIGHT};

	t_draw_list->add_rect(Rect{t_area.x, t_area.y, t_area.w, 1.0f}, faded(g_theme.separator, t_alpha));

	const Rect  emblem_box{line.x, line.center().y - K_EMBLEM_BOX * 0.5f, K_EMBLEM_BOX, K_EMBLEM_BOX};
	const float text_x = line.x + rank_text_inset(K_CARD_EMBLEM);
	const float room   = std::max(0.0f, line.right() - text_x);
	const float top    = snapped_to_pixel(line.center().y - (body.line_height() + K_LINE_GAP + secondary.line_height()) * 0.5f);
	const Vec2  first{text_x, top + body.ascent};
	const Vec2  second{text_x, top + body.line_height() + K_LINE_GAP + secondary.ascent};

	const std::optional<Asset> unranked = account_badges::emblem_image(ranked_game(), QueueRank{});
	const Rect                 emblem   = emblem_box.centered(K_CARD_EMBLEM, K_CARD_EMBLEM);

	switch (state) {
		using enum Standing;

		case NO_RIOT_ID: {
			const bool  on_link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index};
			const Color link    = on_link ? hovered(m_settings->accent) : m_settings->accent;
			const Rect  target  = riot_id_link_rect(t_layout, t_card, t_account);

			account_badges::draw_rank_image(t_draw_list, m_assets, emblem, unranked, scaled_alpha(t_alpha, K_BLANK_EMBLEM));
			draw_text_truncated(t_draw_list, body, first, "No Riot ID", room, faded(g_theme.text_dim, t_alpha));
			draw_text(t_draw_list, secondary, Vec2{target.x, second.y}, account_badges::K_ADD_RIOT_ID_LABEL, faded(link, t_alpha));
			break;
		}

		case NO_REGION: {
			account_badges::draw_rank_image(t_draw_list, m_assets, emblem, unranked, scaled_alpha(t_alpha, K_BLANK_EMBLEM));
			draw_text_truncated(t_draw_list, body, first, "Rank unknown", room, faded(g_theme.text_dim, t_alpha));
			draw_text_truncated(t_draw_list, secondary, second, "Pick a region to look it up", room, faded(g_theme.text_faint, t_alpha));
			break;
		}

		case NOT_FOUND: {
			const Vec2 notice_at{text_x, snapped_to_pixel(line.center().y - secondary.line_height() * 0.5f)};

			account_badges::draw_rank_image(t_draw_list, m_assets, emblem, unranked, scaled_alpha(t_alpha, K_BLANK_EMBLEM));
			controls::draw_notice(t_draw_list, secondary, notice_at, controls::NoticeKind::ALERT, account_badges::K_NOT_FOUND_LABEL, faded(controls::caution_color(), t_alpha));
			break;
		}

		case LOOKING_UP:
		case UNRANKED: {
			draw_rank_block(t_draw_list, line, K_CARD_EMBLEM, t_account, t_alpha);
			break;
		}

		case RANKED: {
			const float rate_width = ranked_game() == RankedGame::VALORANT ? 0.0f : measured_widths().win_rate;
			const Rect  rank_area{line.x, line.y, std::max(0.0f, line.w - rate_width - K_EMBLEM_GAP), line.h};
			const Rect  rate_area{line.right() - rate_width, line.y, rate_width, line.h};

			draw_rank_block(t_draw_list, rate_width > 0.0f ? rank_area : line, K_CARD_EMBLEM, t_account, t_alpha);

			if (rate_width > 0.0f) {
				draw_win_rate_block(t_draw_list, rate_area, t_account, true, t_alpha);
			}

			break;
		}
	}
}

auto LibraryView::draw_dialog(DrawList* t_draw_list, u8 t_alpha) -> void
{
	const DialogParts parts       = dialog_parts();
	const u8          shown       = scaled_alpha(t_alpha, m_form_amount);
	const bool        region_open = m_region_list.m_open;
	const Vec2        pointer     = region_open ? Vec2{-1.0f, -1.0f} : m_mouse;
	const Rect        dialog      = parts.dialog;

	controls::draw_popup_backdrop(t_draw_list, m_art_bounds.w > 0.0f ? m_art_bounds : m_bounds, m_form_amount);
	t_draw_list->push_clip(m_bounds);
	t_draw_list->add_shadow(dialog, K_DIALOG_RADIUS, K_DIALOG_SHADOW_BLUR, faded(g_theme.shadow, shown));
	controls::draw_glass(t_draw_list, dialog, rounded(K_DIALOG_RADIUS), controls::GlassSurface::MENU, shown);
	t_draw_list->add_rounded_rect(parts.footer, rounded(0.0f, 0.0f, K_DIALOG_RADIUS, K_DIALOG_RADIUS), faded(lift_fill(K_LIFT_SHARE), shown));
	t_draw_list->add_rect(Rect{dialog.x, parts.footer.y, dialog.w, 1.0f}, faded(g_theme.separator, shown));

	const ScrollGeometry scroll       = dialog_scroll(parts);
	const Vec2           form_pointer = parts.body.contains(m_mouse) ? m_mouse : Vec2{-1.0f, -1.0f};

	t_draw_list->push_clip(parts.body);
	m_form_view.draw(t_draw_list, &m_form, parts.form, m_library->games[*m_list.m_game], form_pointer, region_open, shown);
	m_dialog_scroll.draw_edge_shadows(t_draw_list, parts.body, scroll, faded(g_theme.shadow, shown));
	t_draw_list->pop_clip();

	m_dialog_scroll.draw(t_draw_list, scroll, m_mouse, shown);

	m_form_view.draw_buttons(t_draw_list, m_form, parts.buttons, pointer, shown);
	t_draw_list->pop_clip();
}

auto LibraryView::draw_message(DrawList* t_draw_list, const Layout& t_layout, std::string_view t_title, std::string_view t_hint, bool t_clear_button, u8 t_alpha) const -> void
{
	if (!t_clear_button) {
		controls::draw_empty_message(t_draw_list, m_fonts->body, m_fonts->secondary, t_layout.rows_area, t_title, t_hint, t_alpha);
		return;
	}

	const Rect button = clear_filters_rect(t_layout);
	const Rect text_area{t_layout.rows_area.x, t_layout.rows_area.y, t_layout.rows_area.w, std::max(0.0f, (button.y - K_MESSAGE_BUTTON_GAP - t_layout.rows_area.y) * 2.0f)};

	controls::draw_empty_message(t_draw_list, m_fonts->body, m_fonts->secondary, Rect{text_area.x, button.y - K_MESSAGE_BUTTON_GAP - m_fonts->body.line_height() * 2.0f - K_LINE_GAP, text_area.w, m_fonts->body.line_height() * 2.0f}, t_title, t_hint, t_alpha);
	draw_quiet_button(t_draw_list, m_fonts->secondary, button, K_CLEAR_FILTERS_LABEL, m_target_hover[Target::CLEAR_FILTERS], t_alpha);
}

auto LibraryView::draw(DrawList* t_draw_list, u8 t_alpha) -> void
{
	if (!m_list.has_game() || t_alpha == 0) return;

	const Layout          layout     = this->layout();
	const VisibleAccounts accounts   = m_list.rows();
	const u8              game_alpha = scaled_alpha(t_alpha, eased_out(m_game_appear));

	draw_header(t_draw_list, layout, t_alpha);

	if (!m_banner_edit) {
		draw_toolbar(t_draw_list, layout, t_alpha);
	}

	if (accounts.count == 0) {
		char title[96];

		if (!is_filtered()) {
			draw_message(t_draw_list, layout, format_into(title, "No {} accounts yet", shown_game()->title), K_EMPTY_HINT, false, game_alpha);
		} else {
			draw_message(t_draw_list, layout, K_NO_MATCHES_TITLE, K_NO_MATCHES_HINT, m_library->visible_account_count(*m_list.m_game) > 0, game_alpha);
		}
	} else {
		draw_accounts(t_draw_list, layout, accounts, game_alpha, t_alpha);
	}

	if (form_shown()) {
		draw_dialog(t_draw_list, t_alpha);
	}

	m_rank_menu.draw(t_draw_list, m_mouse);
	m_choice_menu.draw(t_draw_list, m_mouse);
	m_region_list.draw(t_draw_list, m_mouse);
	m_tooltip.draw(t_draw_list, m_fonts, m_bounds, t_alpha);
}

auto LibraryView::draw_accounts(DrawList* t_draw_list, const Layout& t_layout, const VisibleAccounts& t_accounts, u8 t_game_alpha, u8 t_alpha) const -> void
{
	const ScrollGeometry geometry  = scroll_geometry(t_layout, t_accounts);
	Rect                 rows_clip = t_layout.rows_area;

	if (!shows_cards()) {
		const float       content_bottom = first_row_y(t_layout) + m_table_extent.value_or(content_height(t_layout, t_accounts)) - K_PADDING_BOTTOM;
		const float       table_bottom   = std::min(t_layout.rows_area.bottom(), content_bottom);
		const Rect        table{t_layout.table.x, t_layout.table.y, t_layout.table.w, std::max(t_layout.labels.bottom(), table_bottom) - t_layout.table.y};
		const CornerRadii radii = rounded(K_CARD_RADIUS);

		controls::draw_glass(t_draw_list, table, radii, controls::GlassSurface::CARD, t_alpha, false);
		t_draw_list->add_rounded_outline(table, radii, 1.0f, faded(lift_fill(K_HAIR), t_alpha));
		draw_labels(t_draw_list, t_layout, t_game_alpha);

		rows_clip.h = std::clamp(content_bottom - K_TABLE_PADDING - rows_clip.y, 0.0f, t_layout.rows_area.h);
	}

	const RowSet& raised = m_list.m_drag.lifted ? m_list.m_drag.rows : m_list.m_raised;

	const auto resting_rect = [&](u32 t_row) -> std::optional<Rect> {
		const float entrance = row_entrance(t_row);
		const Rect  rect     = row_rect(t_layout, t_accounts, t_row);
		if (raised[t_row] || entrance <= 0.0f || !rect.overlaps_vertically(t_layout.rows_area)) return std::nullopt;

		return rect;
	};

	t_draw_list->push_clip(rows_clip);

	if (shows_cards()) {
		for (const u32 row : std::views::iota(0u, t_accounts.count)) {
			if (const std::optional<Rect> rect = resting_rect(row)) {
				controls::draw_glass_blur(t_draw_list, *rect, rounded(K_CARD_RADIUS), controls::GlassSurface::CARD, scaled_alpha(t_alpha, row_entrance(row)));
			}
		}
	}

	for (const u32 row : std::views::iota(0u, t_accounts.count)) {
		if (const std::optional<Rect> rect = resting_rect(row)) {
			draw_slot(t_draw_list, t_layout, *rect, t_accounts.refs[row], row, false, scaled_alpha(t_alpha, row_entrance(row)));
		}
	}

	const Color edge_shade = faded(with_alpha(g_theme.shadow, to_alpha(K_EDGE_SHADE)), t_alpha);

	if (shows_cards()) {
		for (const u32 row : std::views::iota(0u, t_accounts.count)) {
			if (const std::optional<Rect> rect = resting_rect(row)) {
				t_draw_list->push_clip(*rect);
				m_scroll.draw_edge_shadows(t_draw_list, Rect{rect->x, t_layout.rows_area.y, rect->w, t_layout.rows_area.h}, geometry, edge_shade);
				t_draw_list->pop_clip();
			}
		}
	} else {
		const Rect inside{t_layout.labels.x, t_layout.rows_area.y, t_layout.labels.w, t_layout.rows_area.h};
		m_scroll.draw_edge_shadows(t_draw_list, inside, geometry, edge_shade);
	}

	// Lifted rows go on top, with all their shadows first so none falls across another lifted row.
	const auto  raised_rect = [&](u32 t_row) { return m_list.m_drag.lifted ? dragged_rect(t_layout, t_row) : row_rect(t_layout, t_accounts, t_row); };
	const float shadow      = m_list.m_lift * t_alpha / 255.0f;
	const float growth      = m_list.lifted_scale();
	const float radius      = shows_cards() ? K_CARD_RADIUS : K_ROW_RADIUS;

	if (m_list.m_lift > 0.0f) {
		for (const u32 row : std::views::iota(0u, t_accounts.count)) {
			if (!raised[row]) continue;

			const Rect rect = raised_rect(row);
			controls::draw_popup_shadow(t_draw_list, rect.centered(rect.w * growth, rect.h * growth), radius, shadow);
		}
	}

	for (const u32 row : std::views::iota(0u, t_accounts.count)) {
		if (!raised[row]) continue;

		const Rect rect = raised_rect(row);

		t_draw_list->push_scale(rect.center(), growth);

		if (shows_cards()) {
			controls::draw_glass_blur(t_draw_list, rect, rounded(K_CARD_RADIUS), controls::GlassSurface::CARD, t_alpha);
		}

		draw_slot(t_draw_list, t_layout, rect, t_accounts.refs[row], row, true, t_alpha);
		t_draw_list->pop_scale();
	}

	t_draw_list->pop_clip();

	m_scroll.draw(t_draw_list, geometry, m_mouse, t_alpha);

	if (m_list.m_selection.box_shown()) {
		const Rect box = m_list.m_selection.box_rect(first_row_y(t_layout));

		t_draw_list->push_clip(marquee_area(t_layout));
		controls::draw_marquee(t_draw_list, box, m_settings->accent, t_alpha);
		t_draw_list->pop_clip();
	}
}
