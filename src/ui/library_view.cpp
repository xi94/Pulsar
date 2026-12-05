#include "ui/library_view.h"

#include <algorithm>
#include <cmath>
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
#include "ui/login_steps.h"
#include "ui/text.h"
#include "ui/theme.h"
#include "ui/toasts.h"

namespace {
constexpr float K_PADDING_X          = 28.0f;
constexpr float K_PADDING_TOP        = 20.0f;
constexpr float K_PADDING_BOTTOM     = 16.0f;
constexpr float K_HEADER_GAP         = 16.0f;
constexpr float K_TITLE_GAP          = 16.0f;
constexpr float K_LABELS_PADDING_Y   = 4.0f;
constexpr float K_ROWS_BLEED         = 8.0f;
constexpr float K_FILTER_SHARE       = 0.28f;
constexpr float K_FILTER_MIN_WIDTH   = 120.0f;
constexpr float K_FILTER_MAX_WIDTH   = 200.0f;
constexpr float K_FILTER_INSET       = 10.0f;
constexpr float K_CONTROL_HEIGHT     = 30.0f;
constexpr float K_CONTROL_GAP        = 8.0f;
constexpr float K_BANNER_HEIGHT      = 128.0f;
constexpr float K_BANNER_RADIUS      = 12.0f;
constexpr float K_BANNER_INSET       = 14.0f;
constexpr float K_BANNER_WHEEL_STEP  = 40.0f;
constexpr float K_BANNER_EDIT_BORDER = 2.0f;
constexpr float K_BANNER_BUTTON_PAD  = 16.0f;
constexpr float K_BANNER_SCRIM_SHARE = 0.7f;
constexpr u8    K_BANNER_SCRIM_ALPHA = 150;
constexpr float K_BANNER_ICON_SIZE   = 40.0f;
constexpr float K_BANNER_ICON_RADIUS = 10.0f;
constexpr float K_BANNER_ICON_GAP    = 12.0f;
constexpr float K_ROW_PADDING_Y      = 10.0f;
constexpr float K_ROW_LINE_GAP       = 3.0f;
constexpr float K_AVATAR_SIZE        = 42.0f;
constexpr float K_AVATAR_GAP         = 12.0f;
constexpr float K_CARDS_TOP_GAP      = 16.0f;
constexpr float K_CARD_MIN_WIDTH     = 240.0f;
constexpr float K_CARD_MAX_WIDTH     = 320.0f;
constexpr float K_CARD_GAP           = 12.0f;
constexpr float K_CARD_PADDING       = 14.0f;
constexpr float K_CARD_RADIUS        = 12.0f;
constexpr float K_CARD_AVATAR_SIZE   = 46.0f;
constexpr float K_CARD_AVATAR_GAP    = 11.0f;
constexpr float K_CARD_ICON_RADIUS   = 10.0f;
constexpr float K_CARD_SECTION_GAP   = 12.0f;
constexpr float K_CARD_HOVER_TINT    = 0.08f;
constexpr float K_CARD_FOOTER_HEIGHT = 26.0f;
constexpr float K_CARD_FOOTER_GAP    = 8.0f;
constexpr Vec2  K_CARD_STAR_INSET{10.0f, 12.0f};
constexpr float K_STANDING_PADDING_X       = 12.0f;
constexpr float K_STANDING_PADDING_Y       = 10.0f;
constexpr float K_STANDING_RADIUS          = 10.0f;
constexpr float K_STANDING_TINT            = 0.04f;
constexpr float K_STANDING_TIER_TINT       = 0.09f;
constexpr float K_STANDING_LIGHT_TIER_TINT = 0.12f;
constexpr Vec2  K_EMBLEM_SIZE{60.0f, 46.0f};
constexpr float K_EMBLEM_GAP       = 12.0f;
constexpr float K_UNRANKED_EMBLEM  = 0.6f;
constexpr float K_BLANK_EMBLEM     = 0.35f;
constexpr float K_AUTO_SCROLL_ZONE = 34.0f;
constexpr Vec2  K_TIER_PLACEHOLDER{76.0f, 11.0f};
constexpr Vec2  K_LP_PLACEHOLDER{40.0f, 9.0f};
constexpr float K_ROW_RADIUS                 = 8.0f;
constexpr float K_ROW_INSET                  = 10.0f;
constexpr float K_STAR_SIZE                  = 24.0f;
constexpr float K_STAR_ICON_INSET            = 4.0f;
constexpr float K_ROW_HOVER_SHARE            = 0.3f;
constexpr float K_HIGHLIGHT_INSET_Y          = 2.0f;
constexpr float K_SELECTED_ALPHA             = 38.0f;
constexpr float K_COLUMN_GAP                 = 16.0f;
constexpr float K_MIN_ACCOUNT_WIDTH          = 140.0f;
constexpr float K_ROOMY_ACCOUNT_WIDTH        = 240.0f;
constexpr float K_PILL_PADDING_X             = 12.0f;
constexpr float K_PILL_HEIGHT                = 26.0f;
constexpr float K_PILL_RADIUS                = 7.0f;
constexpr float K_PILL_SLIDE                 = 6.0f;
constexpr float K_ACTION_GAP                 = 6.0f;
constexpr float K_CHECK_SIZE                 = 18.0f;
constexpr float K_LOGIN_MARK_SIZE            = 14.0f;
constexpr float K_LOGIN_MARK_GAP             = 7.0f;
constexpr float K_LOGIN_TIME_GAP             = 6.0f;
constexpr float K_LOGIN_OUTLINE_OPACITY      = 0.55f;
constexpr u8    K_FLASH_ALPHA                = 46;
constexpr float K_SCROLLBAR_MARGIN           = 4.0f;
constexpr float K_APPEAR_SECONDS             = 0.32f;
constexpr float K_ROW_STAGGER                = 0.06f;
constexpr u32   K_STAGGERED_ROWS             = 6;
constexpr float K_ROW_RISE                   = 6.0f;
constexpr float K_DRAG_THRESHOLD             = 4.0f;
constexpr float K_AUTO_SCROLL_SPEED          = 540.0f;
constexpr float K_FORM_EASE_RATE             = 16.0f;
constexpr float K_SHEET_WIDTH                = 392.0f;
constexpr float K_SHEET_PADDING              = 20.0f;
constexpr float K_SHEET_FOOTER_MIN_HEIGHT    = 56.0f;
constexpr float K_SHEET_FOOTER_ROOM          = 34.0f;
constexpr float K_SHEET_SHADOW_BLUR          = 48.0f;
constexpr float K_SCRIM_OPACITY              = 0.45f;
constexpr float K_EDITED_OUTLINE             = 1.5f;
constexpr float K_EDITED_ROW_TINT            = 0.1f;
constexpr float K_EDITED_ROW_OUTLINE_OPACITY = 0.5f;
constexpr float K_SUCCESS_LINGER_SECONDS     = 2.5f;
constexpr float K_FAILURE_LINGER_SECONDS     = 8.0f;
constexpr float K_FLASH_SECONDS              = 1.2f;
constexpr u32   K_FILTER_MAX_LENGTH          = 64;
constexpr Color K_COLOR_IMAGE{255, 255, 255, 255};

constexpr std::string_view K_LOGIN_LABEL      = "Login";
constexpr std::string_view K_CANCEL_LABEL     = "Cancel";
constexpr std::string_view K_RETRY_LABEL      = "Try again";
constexpr std::string_view K_PERMISSION_LABEL = "Open settings";
constexpr std::string_view K_ADD_LABEL        = "Add account";
constexpr std::string_view K_WIDEST_RATE      = "100%";
constexpr std::string_view K_WIDEST_LP        = "1000 LP";
constexpr std::string_view K_EMPTY_TITLE      = "No accounts yet";
constexpr std::string_view K_NO_MATCHES_TITLE = "No matches";
constexpr std::string_view K_NO_MATCHES_HINT  = "Try a different name, note or region.";
constexpr std::string_view K_REPOSITION_HINT  = "Drag to reposition";
constexpr std::string_view K_DONE_LABEL       = "Done";

[[nodiscard]] auto eased_out(float t_amount) -> float
{
	return 1.0f - std::pow(1.0f - t_amount, 3.0f);
}

[[nodiscard]] auto scaled_alpha(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * std::clamp(t_amount, 0.0f, 1.0f));
}

auto draw_pill(DrawList* t_draw_list, const Font& t_font, Rect t_rect, std::string_view t_label, Color t_fill, Color t_ink, u8 t_alpha) -> void
{
	t_draw_list->add_rounded_rect(t_rect, rounded(K_PILL_RADIUS), faded(t_fill, t_alpha));
	draw_text_centered(t_draw_list, t_font, t_rect, t_label, faded(t_ink, t_alpha));
}

auto draw_banner_art(DrawList* t_draw_list, const Game& t_game, Rect t_banner, u8 t_alpha) -> void
{
	const CornerRadii corners = rounded(K_BANNER_RADIUS);
	const float       solid   = corners.bottom_left * 2.0f;
	const float       top     = t_banner.bottom() - t_banner.h * K_BANNER_SCRIM_SHARE;
	const Color       shade   = faded(Color{0, 0, 0, K_BANNER_SCRIM_ALPHA}, t_alpha);
	const Color       clear   = with_alpha(shade, 0);
	const Rect        fade{t_banner.x, top, t_banner.w, t_banner.bottom() - solid - top};
	const Rect        base{t_banner.x, t_banner.bottom() - solid, t_banner.w, solid};

	if (t_game.banner != nullptr) {
		const UvRect crop = cover_uv_from(t_banner.w / t_banner.h, t_game.banner->aspect(), t_game.banner_focus_y);
		t_draw_list->add_image(t_banner, t_game.banner, faded(K_COLOR_IMAGE, t_alpha), corners, crop);
	} else {
		t_draw_list->add_rounded_rect(t_banner, corners, faded(t_game.accent, t_alpha));
	}

	t_draw_list->add_gradient(fade, clear, clear, shade, shade);
	t_draw_list->add_rounded_rect(base, CornerRadii{0.0f, 0.0f, corners.bottom_right, corners.bottom_left}, shade);
	t_draw_list->add_rounded_outline(t_banner, corners, 1.0f, faded(g_theme.separator, t_alpha));
}

auto draw_banner_icon(DrawList* t_draw_list, const Game& t_game, Rect t_icon, u8 t_alpha) -> void
{
	controls::draw_popup_shadow(t_draw_list, t_icon, K_BANNER_ICON_RADIUS, t_alpha / 255.0f);

	if (t_game.icon != nullptr) {
		t_draw_list->add_image(t_icon, t_game.icon, faded(K_COLOR_IMAGE, t_alpha), rounded(K_BANNER_ICON_RADIUS));
	} else {
		t_draw_list->add_rounded_rect(t_icon, rounded(K_BANNER_ICON_RADIUS), faded(t_game.accent, t_alpha));
	}
}
}

auto LibraryView::is_row_target(Target t_target) -> bool
{
	switch (t_target) {
		using enum Target;

		case ROW:
		case STAR:
		case LOGIN:
		case ADD_RIOT_ID:
		case CANCEL_LOGIN:
		case PERMISSION: {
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
{
	m_filter.set_max_length(K_FILTER_MAX_LENGTH);
	m_filter.m_placeholder = "Filter accounts";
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

	m_list.m_game = t_game;
	m_list.m_selection.clear();
	m_list.set_query("");
	m_filter.set_value("");

	m_appear  = 0.0f;
	m_scroll  = Scrollable{};
	m_pressed = Hit{};
	m_hovered = Hit{};
	m_flash_account.reset();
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
	m_scroll      = Scrollable{};
	m_pressed     = Hit{};
	m_hovered     = Hit{};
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

auto LibraryView::shows_cards() const -> bool
{
	return m_arrangement == AccountArrangement::CARDS;
}

auto LibraryView::layout() const -> LibraryView::Layout
{
	const Font& title     = m_fonts->title;
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const Font& caption   = m_fonts->caption;
	const float left      = m_bounds.x + K_PADDING_X;
	const float width     = std::max(0.0f, m_bounds.w - K_PADDING_X * 2.0f);

	Layout layout{};

	layout.header         = Rect{left, m_bounds.y + K_PADDING_TOP, width, K_BANNER_HEIGHT};
	layout.banner_icon    = Rect{left + K_BANNER_INSET, layout.header.bottom() - K_BANNER_INSET - K_BANNER_ICON_SIZE, K_BANNER_ICON_SIZE, K_BANNER_ICON_SIZE};
	layout.title_baseline = title.centered_baseline(layout.banner_icon);

	const float add_width    = controls::tool_button_width(secondary, K_ADD_LABEL);
	const float filter_width = std::clamp(width * K_FILTER_SHARE, K_FILTER_MIN_WIDTH, K_FILTER_MAX_WIDTH);
	const float control_y    = snapped_to_pixel(layout.banner_icon.center().y - K_CONTROL_HEIGHT * 0.5f);

	layout.add    = Rect{layout.header.right() - K_BANNER_INSET - add_width, control_y, add_width, K_CONTROL_HEIGHT};
	layout.filter = Rect{layout.add.x - K_CONTROL_GAP - filter_width, control_y, filter_width, K_CONTROL_HEIGHT};

	const auto  button_width = [&](std::string_view t_label) { return std::ceil(text_width(secondary, t_label)) + K_BANNER_BUTTON_PAD * 2.0f; };
	const float done_width   = button_width(K_DONE_LABEL);
	const float cancel_width = button_width(K_CANCEL_LABEL);
	layout.banner_done       = Rect{layout.header.right() - K_BANNER_INSET - done_width, control_y, done_width, K_CONTROL_HEIGHT};
	layout.banner_cancel     = Rect{layout.banner_done.x - K_CONTROL_GAP - cancel_width, control_y, cancel_width, K_CONTROL_HEIGHT};
	layout.banner_hint_x     = layout.banner_cancel.x - K_TITLE_GAP - std::ceil(text_width(secondary, K_REPOSITION_HINT));

	const float labels_top    = layout.header.bottom() + (shows_cards() ? K_CARDS_TOP_GAP : K_HEADER_GAP);
	const float labels_height = shows_cards() ? 0.0f : caption.line_height() + K_LABELS_PADDING_Y * 2.0f;
	layout.labels             = Rect{left - K_ROWS_BLEED, labels_top, width + K_ROWS_BLEED * 2.0f, labels_height};

	const float rows_top    = layout.labels.bottom();
	const float rows_height = std::max(0.0f, m_bounds.bottom() - rows_top);
	layout.rows_area        = Rect{layout.labels.x, rows_top, layout.labels.w, rows_height};

	if (shows_cards()) {
		const float min_width  = card_min_width();
		const u32   fitting    = static_cast<u32>((width + K_CARD_GAP) / (min_width + K_CARD_GAP));
		const u32   columns    = std::max(fitting, 1u);
		const float gaps       = K_CARD_GAP * static_cast<float>(columns - 1);
		const float card_width = std::min(std::max(K_CARD_MAX_WIDTH, min_width), std::floor((width - gaps) / static_cast<float>(columns)));
		const float height     = card_height();

		layout.slots_x     = left;
		layout.slots_width = width;
		layout.slot_size   = Vec2{card_width, height};
		layout.grid        = SlotGrid{.columns = columns, .pitch = Vec2{card_width + K_CARD_GAP, height + K_CARD_GAP}};
		return layout;
	}

	const float text_height = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float avatar      = shows_profiles() ? K_AVATAR_SIZE : 0.0f;
	const float content     = std::max({text_height, avatar, K_PILL_HEIGHT});
	const float row_height  = snapped_to_pixel(content + K_ROW_PADDING_Y * 2.0f);

	layout.slots_x     = layout.rows_area.x;
	layout.slots_width = layout.rows_area.w;
	layout.slot_size   = Vec2{layout.rows_area.w, row_height};
	layout.grid        = SlotGrid::rows(row_height);
	layout.columns     = columns(layout.rows_area.w);

	return layout;
}

auto LibraryView::columns(float t_row_width) const -> LibraryView::Columns
{
	const Font& secondary   = m_fonts->secondary;
	const Font& caption     = m_fonts->caption;
	const float login_width = text_width(secondary, K_LOGIN_LABEL) + K_PILL_PADDING_X * 2.0f;
	const bool  ranked      = shows_ranks();

	Columns columns{};
	columns.avatar         = K_ROW_INSET;
	columns.show_avatar    = shows_profiles();
	columns.account        = columns.show_avatar ? columns.avatar + K_AVATAR_SIZE + K_AVATAR_GAP : columns.avatar;
	columns.star           = t_row_width - K_ROW_INSET - login_width - K_ACTION_GAP - K_STAR_SIZE;
	columns.actions        = columns.star;
	columns.played_width   = std::max(text_width(caption, "Last played"), text_width(secondary, "11 months ago"));
	columns.region_width   = std::max(text_width(caption, "Region"), controls::region_chip_width(secondary, "EUNE"));
	columns.rank_width     = account_badges::rank_cell_width(m_fonts);
	columns.win_rate_width = account_badges::win_rate_cell_width(m_fonts);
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

auto LibraryView::card_min_width() const -> float
{
	const float tier_line   = account_badges::widest_tier_width(m_fonts->body) + K_EMBLEM_GAP + text_width(m_fonts->body, K_WIDEST_RATE);
	const float detail_line = text_width(m_fonts->secondary, K_WIDEST_LP) + K_EMBLEM_GAP + account_badges::widest_record_width(m_fonts->caption);
	const float standing    = K_STANDING_PADDING_X * 2.0f + K_EMBLEM_SIZE.x + K_EMBLEM_GAP + std::max(tier_line, detail_line);

	return std::max(K_CARD_MIN_WIDTH, std::ceil(K_CARD_PADDING * 2.0f + standing));
}

auto LibraryView::card_height() const -> float
{
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const float names     = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float top       = std::max(K_CARD_AVATAR_SIZE, names);
	const float standing  = K_STANDING_PADDING_Y * 2.0f + std::max(K_EMBLEM_SIZE.y, names);
	const float ranked    = shows_ranks() ? standing + K_CARD_SECTION_GAP : 0.0f;

	return std::ceil(K_CARD_PADDING * 2.0f + top + K_CARD_SECTION_GAP + ranked + K_CARD_FOOTER_HEIGHT);
}

auto LibraryView::card_parts(Rect t_card) const -> LibraryView::CardParts
{
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const Rect  inner     = t_card.inset(K_CARD_PADDING);
	const float names     = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float top       = std::max(K_CARD_AVATAR_SIZE, names);
	const float names_x   = inner.x + K_CARD_AVATAR_SIZE + K_CARD_AVATAR_GAP;
	const float names_end = t_card.right() - K_CARD_STAR_INSET.x - K_STAR_SIZE - K_ACTION_GAP;

	CardParts parts{};
	parts.avatar   = Rect{inner.x, inner.y + (top - K_CARD_AVATAR_SIZE) * 0.5f, K_CARD_AVATAR_SIZE, K_CARD_AVATAR_SIZE};
	parts.names    = Rect{names_x, inner.y + (top - names) * 0.5f, std::max(0.0f, names_end - names_x), names};
	parts.footer   = Rect{inner.x, inner.bottom() - K_CARD_FOOTER_HEIGHT, inner.w, K_CARD_FOOTER_HEIGHT};
	parts.standing = Rect{inner.x, inner.y + top + K_CARD_SECTION_GAP, inner.w, parts.footer.y - K_CARD_SECTION_GAP - (inner.y + top + K_CARD_SECTION_GAP)};

	return parts;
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
	return m_list.lifted_position(pointer_in_list(t_layout, m_mouse), t_layout.grid);
}

auto LibraryView::riot_id_link_rect(const Layout& t_layout, Rect t_slot, const Account& t_account) const -> Rect
{
	if (!shows_ranks() || account_badges::standing(t_account, ranked_game()) != account_badges::Standing::NO_RIOT_ID) return Rect{};

	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;

	if (shows_cards()) {

		const Rect  standing = card_parts(t_slot).standing;
		const float text_x   = standing.x + K_STANDING_PADDING_X + K_EMBLEM_SIZE.x + K_EMBLEM_GAP;
		const float top      = standing.center().y - (body.line_height() + K_ROW_LINE_GAP + secondary.line_height()) * 0.5f;
		const Vec2  baseline{text_x, top + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

		return account_badges::add_riot_id_rect(secondary, baseline);
	}

	if (!shows_profiles()) return Rect{};

	const float block   = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float block_y = t_slot.y + (t_slot.h - block) * 0.5f;
	const Vec2  baseline{t_slot.x + t_layout.columns.account, block_y + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	return account_badges::add_riot_id_rect(secondary, baseline);
}

auto LibraryView::form_shown() const -> bool
{
	return m_form_open || m_form_amount > 0.0f;
}

auto LibraryView::sheet_rect() const -> Rect
{
	const float width = std::min(K_SHEET_WIDTH, m_bounds.w);
	const float x     = snapped_to_pixel(m_bounds.right() - width * m_form_amount);

	return Rect{x, m_bounds.y, width, m_bounds.h};
}

auto LibraryView::sheet_parts(Rect t_sheet) const -> LibraryView::SheetParts
{
	const float footer_height = std::max(K_SHEET_FOOTER_MIN_HEIGHT, m_fonts->body.line_height() + K_SHEET_FOOTER_ROOM);

	SheetParts parts{};
	parts.footer  = Rect{t_sheet.x, t_sheet.bottom() - footer_height, t_sheet.w, footer_height};
	parts.body    = Rect{t_sheet.x, t_sheet.y, t_sheet.w, parts.footer.y - t_sheet.y};
	parts.form    = m_form_view.layout(parts.body.inset(K_SHEET_PADDING), FormShape::SHEET, m_form.m_riot_id_shown);
	parts.buttons = m_form_view.buttons(m_form, parts.footer, K_SHEET_PADDING);

	return parts;
}

auto LibraryView::row_rect(const Layout& t_layout, const VisibleAccounts& t_accounts, u32 t_row) const -> Rect
{
	const Vec2 slot = t_layout.grid.position(t_row) + m_list.m_offsets[t_row].value;

	return Rect{t_layout.slots_x + slot.x, first_row_y(t_layout) + slot.y, t_layout.slot_size.x, t_layout.slot_size.y};
}

auto LibraryView::dragged_rect(const Layout& t_layout, u32 t_row) const -> Rect
{
	const Vec2 slot = lifted_position(t_layout) + m_list.block_offset(t_row, t_layout.grid) + m_list.m_offsets[t_row].value;

	return Rect{t_layout.slots_x + slot.x, first_row_y(t_layout) + slot.y, t_layout.slot_size.x, t_layout.slot_size.y};
}

auto LibraryView::star_rect(const Layout& t_layout, Rect t_row) const -> Rect
{
	if (shows_cards()) return Rect{t_row.right() - K_CARD_STAR_INSET.x - K_STAR_SIZE, t_row.y + K_CARD_STAR_INSET.y, K_STAR_SIZE, K_STAR_SIZE};

	const float x = t_row.x + t_layout.columns.star;
	const float y = snapped_to_pixel(t_row.center().y - K_STAR_SIZE * 0.5f);

	return Rect{x, y, K_STAR_SIZE, K_STAR_SIZE};
}

auto LibraryView::login_rect(Rect t_row, std::string_view t_label) const -> Rect
{
	const float width = text_width(m_fonts->secondary, t_label) + K_PILL_PADDING_X * 2.0f;

	if (shows_cards()) {
		const Rect footer = card_parts(t_row).footer;
		return Rect{footer.right() - width, snapped_to_pixel(footer.center().y - K_PILL_HEIGHT * 0.5f), width, K_PILL_HEIGHT};
	}

	const float x = t_row.right() - K_ROW_INSET - width;
	const float y = snapped_to_pixel(t_row.center().y - K_PILL_HEIGHT * 0.5f);

	return Rect{x, y, width, K_PILL_HEIGHT};
}

auto LibraryView::content_height(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> float
{
	const u32   columns = t_layout.grid.columns;
	const u32   lines   = (t_accounts.count + columns - 1) / columns;
	const float gap     = shows_cards() && lines > 0 ? K_CARD_GAP : 0.0f;
	const float slots   = static_cast<float>(lines) * t_layout.grid.pitch.y - gap;

	return slots + K_PADDING_BOTTOM;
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

auto LibraryView::shows_login(AccountRef t_account) const -> bool
{
	if (!m_list.has_game() || !m_session->shows(*m_list.m_game, t_account)) return false;
	if (!m_session->is_finished() || m_session->asks_for_permission()) return true;

	const float linger = m_session->stage() == LoginStage::SUCCESS ? K_SUCCESS_LINGER_SECONDS : K_FAILURE_LINGER_SECONDS;

	return m_session->m_finished_seconds < linger;
}

auto LibraryView::login_button_label(AccountRef t_account) const -> std::string_view
{
	if (!shows_login(t_account)) return "";
	if (!m_session->is_finished()) return K_CANCEL_LABEL;
	if (m_session->asks_for_permission()) return K_PERMISSION_LABEL;
	if (m_session->stage() == LoginStage::SUCCESS) return "";

	return K_RETRY_LABEL;
}

auto LibraryView::hit_at(Vec2 t_point) const -> LibraryView::Hit
{
	if (!m_list.has_game() || !m_bounds.contains(t_point)) return Hit{};

	if (m_form_open) {
		const Rect sheet = sheet_rect();
		if (!sheet.contains(t_point)) return Hit{Target::SCRIM};

		const SheetParts parts = sheet_parts(sheet);
		return Hit{.target = Target::SHEET, .form = m_form_view.hit(parts.form, parts.buttons, t_point)};
	}

	const Layout layout    = this->layout();
	const bool   filtering = !m_filter.value().empty();

	if (m_banner_edit) {
		if (layout.banner_done.contains(t_point)) return Hit{Target::BANNER_DONE};
		if (layout.banner_cancel.contains(t_point)) return Hit{Target::BANNER_CANCEL};
		if (layout.header.contains(t_point)) return Hit{Target::BANNER};

		return Hit{};
	}

	if (filtering && controls::search_clear_rect(layout.filter).contains(t_point)) return Hit{Target::FILTER_CLEAR};
	if (layout.filter.contains(t_point)) return Hit{Target::FILTER};
	if (layout.add.contains(t_point)) return Hit{Target::ADD};
	if (layout.header.contains(t_point)) return Hit{Target::BANNER};

	const VisibleAccounts accounts = m_list.rows();

	if (accounts.count == 0) {
		return Hit{};
	}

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
	if (shows_login(t_account)) {
		const std::string_view label = login_button_label(t_account);
		if (label.empty() || !login_rect(t_row, label).contains(t_point)) return Hit{Target::ROW, t_index};
		if (label == K_CANCEL_LABEL) return Hit{Target::CANCEL_LOGIN, t_index};
		if (label == K_PERMISSION_LABEL) return Hit{Target::PERMISSION, t_index};

		return Hit{Target::LOGIN, t_index};
	}

	const Account& account = *m_library->account(t_account);

	if (star_rect(t_layout, t_row).contains(t_point)) return Hit{Target::STAR, t_index};
	if (login_rect(t_row, K_LOGIN_LABEL).contains(t_point)) return Hit{Target::LOGIN, t_index};
	if (riot_id_link_rect(t_layout, t_row, account).contains(t_point)) return Hit{Target::ADD_RIOT_ID, t_index};

	return Hit{Target::ROW, t_index};
}

auto LibraryView::row_entrance(u32 t_row) const -> float
{
	constexpr float SPAN = 1.0f - K_ROW_STAGGER * K_STAGGERED_ROWS;

	const float delay = static_cast<float>(std::min(t_row, K_STAGGERED_ROWS)) * K_ROW_STAGGER;
	const float shown = std::clamp((m_appear - delay) / SPAN, 0.0f, 1.0f);

	return eased_out(shown);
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

		case STAR: {
			if (on_row) {
				toggle_favorite(account);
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

		case CANCEL_LOGIN: {
			m_session->cancel();
			break;
		}

		case PERMISSION: {
			m_commands->push(Command{.type = CommandType::OPEN_PERMISSION_SETTINGS});
			break;
		}

		case ADD: {
			open_form(std::nullopt);
			break;
		}

		case FILTER_CLEAR: {
			m_filter.set_value("");
			refresh_filter();
			break;
		}

		case SCRIM: {
			close_form(true);
			break;
		}

		case SHEET: {
			click_form(t_hit.form);
			break;
		}

		case ROW: {
			m_list.m_selection.clear();
			break;
		}

		case NONE:
		case FILTER: {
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
			if (m_form.m_account) {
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
	m_session->request(*m_list.m_game, t_account);
}

auto LibraryView::toggle_favorite(AccountRef t_account) -> void
{
	m_list.toggle_favorite(t_account, layout().grid);
}

auto LibraryView::edit(AccountRef t_account) -> void
{
	if (m_library->find_account(t_account) == nullptr) return;

	if (!m_list.rows().row_of(t_account)) {
		m_filter.set_value("");
		refresh_filter();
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

	m_form_open   = true;
	m_form_amount = 0.0f;
	m_region_list.close();
	m_form.start(*m_library, t_account, *m_list.m_game, m_settings->ask_for_riot_id);
	focus_filter(false);

	if (t_account) {
		reveal_row(*t_account);
	}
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

	if (adding) {
		reveal_row(*saved);
	}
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
	m_filter.set_value("");
	m_flash_account.reset();
	m_pressed = Hit{};
}

auto LibraryView::reposition_banner() -> void
{
	if (!m_list.m_game || m_form_open) return;

	unfocus();
	m_banner_edit = BannerEdit{.game = *m_list.m_game, .original = m_library->games[*m_list.m_game].banner_focus_y};
}

auto LibraryView::banner_focus_per_pixel(Rect t_banner) const -> float
{
	const Game& game = m_library->games[m_banner_edit->game];
	if (game.banner == nullptr || t_banner.h <= 0.0f) return 0.0f;

	const UvRect crop  = cover_uv_from(t_banner.w / t_banner.h, game.banner->aspect(), 0.0f);
	const float  shown = crop.v1 - crop.v0;
	if (shown >= 1.0f) return 0.0f;

	return shown / (t_banner.h * (1.0f - shown));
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

auto LibraryView::focus_filter(bool t_focused) -> void
{
	m_filter.set_focused(t_focused);

	if (t_focused) {
		m_form.focus(std::nullopt);
	}
}

auto LibraryView::unfocus() -> void
{
	focus_filter(false);
	m_form.focus(std::nullopt);
	m_region_list.close();
}

auto LibraryView::open_region_list() -> void
{
	m_form.focus(std::nullopt);
	m_region_list.open(K_REGION_LABELS, region_index(m_form.m_region));
}

auto LibraryView::refresh_filter() -> void
{
	if (!m_list.set_query(m_filter.value())) return;

	m_list.reset_motion();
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

	m_list.update_motion(accounts.count, lifted_position(layout), layout.grid, t_delta_seconds);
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

auto LibraryView::update(float t_delta_seconds) -> void
{
	m_appear = animation::step_toward(m_appear, 1.0f, K_APPEAR_SECONDS, t_delta_seconds);
	m_scroll.update(t_delta_seconds);
	m_filter.update(t_delta_seconds);
	m_form.update(t_delta_seconds);

	refresh_filter();
	m_list.forget_deleted_without_undo();

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	m_list.m_selection.clear_if_rows_changed(accounts);
	if (!can_select()) {
		m_list.m_selection.clear();
	}

	if (m_form_open && m_form.m_account && !accounts.row_of(*m_form.m_account)) {
		close_form(false);
	}

	if (form_shown()) {
		const float target_amount  = m_form_open ? 1.0f : 0.0f;
		const float settled_amount = animation::K_SETTLED_PIXELS / K_SHEET_WIDTH;
		m_form_amount              = animation::ease_toward(m_form_amount, target_amount, K_FORM_EASE_RATE, t_delta_seconds, settled_amount);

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

	if (m_session->is_finished() && m_list.has_game()) {
		const float linger = m_session->stage() == LoginStage::SUCCESS ? K_SUCCESS_LINGER_SECONDS : K_FAILURE_LINGER_SECONDS;

		if (m_session->m_finished_seconds < linger) {
			animation::request_frame_after(linger - m_session->m_finished_seconds);
		}
	}

	update_marquee(t_delta_seconds);

	const bool busy = m_scroll.m_dragging || m_list.m_drag.lifted || m_list.m_selection.m_box.has_value();
	m_hovered       = busy ? Hit{} : hit_at(m_mouse);

	const std::optional<u32> hovered_row = is_row_target(m_hovered.target) ? std::optional{m_hovered.index} : std::nullopt;
	m_list.ease_hover(hovered_row, accounts.count, t_delta_seconds);

	update_drag(t_delta_seconds);

	const Rect region_anchor = form_shown() ? sheet_parts(sheet_rect()).form.riot_id_box : Rect{};
	m_region_list.update(t_delta_seconds, region_anchor, m_bounds);
}

auto LibraryView::on_pointer_down(Vec2 t_point) -> void
{
	if (m_region_list.m_open) {
		m_region_list.on_pointer_down(t_point);
		return;
	}

	if (m_banner_edit) {
		press_in_banner_edit(t_point);
		return;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	if (!m_form_open && m_scroll.on_pointer_down(t_point, scroll_geometry(layout, accounts))) return;

	const Hit hit = hit_at(t_point);
	m_pressed     = hit;

	const bool on_filter = hit.target == Target::FILTER || hit.target == Target::FILTER_CLEAR;
	const bool on_form   = hit.target == Target::SHEET && (hit.form.part == FormPart::FIELD || hit.form.part == FormPart::REVEAL || hit.form.part == FormPart::NONE);

	if (!on_filter) {
		focus_filter(false);
	}

	if (!on_form) {
		m_form.focus(std::nullopt);
	}

	switch (hit.target) {
		using enum Target;

		case FILTER: {
			const Rect text_area = controls::search_text_rect(layout.filter, K_FILTER_INSET);

			focus_filter(true);
			m_filter.on_pointer_down(m_fonts->secondary, text_area, t_point.x);
			break;
		}

		case SHEET: {
			if (hit.form.part == FormPart::FIELD) {
				const FormLayout form = sheet_parts(sheet_rect()).form;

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
	if (m_region_list.m_open) {
		m_region_list.on_pointer_move(t_point);
		return true;
	}

	if (m_banner_edit && m_banner_edit->grab_y) {
		set_banner_focus(m_banner_edit->grab_focus - (t_point.y - *m_banner_edit->grab_y) * banner_focus_per_pixel(layout().header));
		return true;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	bool                  handled  = false;

	if (m_filter.m_selecting) {
		const Rect text_area = controls::search_text_rect(layout.filter, K_FILTER_INSET);
		m_filter.on_pointer_move(m_fonts->secondary, text_area, t_point.x);
		handled = true;
	}

	if (form_shown() && m_form.is_selecting_text()) {
		const FormLayout form = sheet_parts(sheet_rect()).form;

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

	if (m_list.m_selection.m_box) {
		m_list.m_selection.drag_box(t_point, first_row_y(layout), layout.slot_size.y, accounts.count);
		return true;
	}

	const RowDrag& drag = m_list.m_drag;

	if (drag.pressed_row && !drag.lifted && can_select()) {
		const float dx             = t_point.x - drag.press_point.x;
		const float dy             = t_point.y - drag.press_point.y;
		const bool  past_threshold = dx * dx + dy * dy > K_DRAG_THRESHOLD * K_DRAG_THRESHOLD;

		if (past_threshold && *drag.pressed_row < accounts.count) {
			lift_row(*drag.pressed_row, t_point);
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

	if (m_banner_edit) {
		release_in_banner_edit(t_point);
		return true;
	}

	m_filter.on_pointer_up();
	m_form.end_text_selection();

	if (m_scroll.m_dragging) {
		m_scroll.on_pointer_up();
		m_pressed     = Hit{};
		m_list.m_drag = RowDrag{};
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
	const Hit             hit      = hit_at(t_point);
	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();

	if (m_banner_edit) return;

	if (hit.target == Target::BANNER) {
		m_commands->push(Command{.type = CommandType::SHOW_BANNER_MENU, .game = m_list.m_game, .position = t_point});
		return;
	}

	if (hit.target == Target::FILTER) {
		const Rect text_area = controls::search_text_rect(layout.filter, K_FILTER_INSET);

		focus_filter(true);
		m_filter.on_right_click(m_fonts->secondary, text_area, t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_filter});
		return;
	}

	if (hit.target == Target::SHEET && hit.form.part == FormPart::FIELD) {
		const FormLayout form      = sheet_parts(sheet_rect()).form;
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
	if (m_region_list.m_open) {
		m_region_list.on_scroll(t_wheel_delta);
		return;
	}

	if (m_banner_edit) {
		const Rect banner = layout().header;

		if (banner.contains(m_mouse) && !m_banner_edit->grab_y) {
			set_banner_focus(m_library->games[m_banner_edit->game].banner_focus_y - t_wheel_delta * K_BANNER_WHEEL_STEP * banner_focus_per_pixel(banner));
		}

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
				m_form.focus(m_form.next_field(os::modifiers().shift));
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

	if (m_filter.m_focused) {
		const bool escape = t_key == os::Key::ESCAPE;

		if (escape && !m_filter.value().empty()) {
			m_filter.set_value("");
		} else if (escape || t_key == os::Key::ENTER) {
			focus_filter(false);
		} else {
			m_filter.on_key_down(t_key);
		}

		refresh_filter();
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
	if (m_region_list.m_open) {
		m_region_list.on_char(t_character);
		return true;
	}

	if (const std::optional<EditField> field = m_form.focused_field()) {
		m_form.type(t_character);
		return true;
	}

	if (!m_filter.m_focused) {
		const bool printable = t_character > ' ' && t_character != 0x7F;
		if (!m_list.has_game() || m_form_open || m_list.m_drag.lifted || !printable) return false;

		focus_filter(true);
	}

	m_filter.on_char(t_character);
	refresh_filter();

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
}

auto LibraryView::cursor() const -> CursorKind
{
	if (m_region_list.m_open) return m_region_list.cursor(m_mouse);
	if (m_banner_edit) return banner_edit_cursor();
	if (m_list.m_drag.lifted) return CursorKind::MOVE;
	if (m_list.m_selection.m_box) return CursorKind::ARROW;
	if (m_scroll.m_dragging) return CursorKind::DRAG;
	if (m_filter.m_selecting || m_form.is_selecting_text()) return CursorKind::I_BEAM;

	const Hit hit = hit_at(m_mouse);

	switch (hit.target) {
		using enum Target;

		case FILTER: {
			return CursorKind::I_BEAM;
		}

		case SHEET: {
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

auto LibraryView::draw_header(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void
{
	const Font& title      = m_fonts->title;
	const Font& secondary  = m_fonts->secondary;
	const Game& game       = m_library->games[*m_list.m_game];
	const Rect  filter     = t_layout.filter;
	const Rect  add        = t_layout.add;
	const bool  filter_lit = m_filter.m_focused || filter.contains(m_mouse);
	const float title_end  = m_banner_edit ? t_layout.banner_hint_x : filter.x;

	const Vec2  title_baseline{t_layout.banner_icon.right() + K_BANNER_ICON_GAP, t_layout.title_baseline};
	const float title_room = std::max(0.0f, title_end - K_TITLE_GAP - title_baseline.x);

	draw_banner_art(t_draw_list, game, t_layout.header, t_alpha);
	draw_banner_icon(t_draw_list, game, t_layout.banner_icon, t_alpha);
	draw_text_truncated(t_draw_list, title, title_baseline, game.title, title_room, faded(K_COLOR_IMAGE, t_alpha));

	if (m_banner_edit) {
		draw_banner_edit(t_draw_list, t_layout, t_alpha);
		return;
	}

	controls::draw_glass_control(t_draw_list, filter, filter.h * 0.5f, filter_lit, t_alpha);
	controls::draw_search_contents(t_draw_list, secondary, filter, K_FILTER_INSET, &m_filter, m_mouse, m_settings->accent, t_alpha);
	controls::draw_tool_button(t_draw_list, secondary, add, m_assets->texture(Asset::ICON_ADD), K_ADD_LABEL, add.contains(m_mouse), t_alpha);
}

auto LibraryView::draw_banner_edit(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const Color accent    = m_settings->accent;
	const Rect  cancel    = t_layout.banner_cancel;
	const Rect  done      = t_layout.banner_done;

	t_draw_list->add_rounded_outline(t_layout.header, rounded(K_BANNER_RADIUS), K_BANNER_EDIT_BORDER, faded(accent, t_alpha));
	draw_text(t_draw_list, secondary, Vec2{t_layout.banner_hint_x, secondary.centered_baseline(cancel)}, K_REPOSITION_HINT, faded(K_COLOR_IMAGE, t_alpha));

	controls::draw_glass_control(t_draw_list, cancel, cancel.h * 0.5f, cancel.contains(m_mouse), t_alpha);
	draw_text_centered(t_draw_list, secondary, cancel, K_CANCEL_LABEL, faded(K_COLOR_IMAGE, t_alpha));
	controls::draw_button(t_draw_list, secondary, done, K_DONE_LABEL, controls::ButtonStyle::ACCENT, accent, true, done.contains(m_mouse), t_alpha);
}

auto LibraryView::draw_labels(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void
{
	const Font&    caption  = m_fonts->caption;
	const Rect     labels   = t_layout.labels;
	const Columns& columns  = t_layout.columns;
	const float    baseline = caption.centered_baseline(labels);
	const Color    color    = faded(g_theme.text_faint, t_alpha);

	const auto label = [&](bool t_shown, float t_x, std::string_view t_text) {
		if (t_shown) {
			draw_text(t_draw_list, caption, Vec2{labels.x + t_x, baseline}, t_text, color);
		}
	};

	label(true, columns.avatar, "Account");
	label(columns.show_rank, columns.rank, "Rank");
	label(columns.show_win_rate, columns.win_rate, columns.show_win_rate ? account_badges::win_rate_title(*shown_game()) : std::string_view{});
	label(columns.show_region, columns.region, "Region");
	label(columns.show_played, columns.played, "Last played");

	const Rect top_edge{labels.x, labels.bottom() - 1.0f, labels.w, 1.0f};
	t_draw_list->add_rect(top_edge, faded(g_theme.separator, t_alpha));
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
	const float hover     = t_raised || shows_cards() ? 0.0f : m_list.m_hover[t_index];

	if (m_list.m_selection.contains(t_index)) {
		const Color picked = with_alpha(accent, static_cast<u8>(K_SELECTED_ALPHA * t_alpha / 255.0f));
		t_draw_list->add_rounded_rect(highlight, rounded(t_radius), picked);
	}

	const float lit = shows_login(t_account) ? 1.0f : hover * K_ROW_HOVER_SHARE;
	if (lit > 0.0f) {
		const Color glow = faded(controls::glass_highlight(lit), t_alpha);
		t_draw_list->add_rounded_rect(highlight, rounded(t_radius), glow);
	}

	if (m_flash_account == t_account && m_flash > 0.0f) {
		const Color flash = with_alpha(accent, static_cast<u8>(K_FLASH_ALPHA * m_flash * t_alpha / 255.0f));
		t_draw_list->add_rounded_rect(t_slot, rounded(t_radius), flash);
	}

	if (form_shown() && m_form.m_account == t_account) {
		const u8 shown = scaled_alpha(t_alpha, m_form_amount);

		if (shows_cards()) {
			t_draw_list->add_rounded_outline(t_slot, rounded(t_radius), K_EDITED_OUTLINE, faded(accent, shown));
		} else {
			const Color tint    = with_alpha(accent, to_alpha(K_EDITED_ROW_TINT));
			const Color outline = with_alpha(accent, to_alpha(K_EDITED_ROW_OUTLINE_OPACITY));
			t_draw_list->add_rounded_rect(highlight, rounded(t_radius), faded(tint, shown));
			t_draw_list->add_rounded_outline(highlight, rounded(t_radius), 1.0f, faded(outline, shown));
		}
	}
}

auto LibraryView::draw_star(DrawList* t_draw_list, Rect t_star, const Account& t_account, u32 t_index, bool t_raised, bool t_clear, float t_hover, u8 t_alpha) const -> void
{
	const Rect star_icon    = t_star.inset(K_STAR_ICON_INSET);
	const bool star_hovered = !t_raised && m_hovered == Hit{Target::STAR, t_index};

	if (star_hovered) {
		controls::draw_circular_hover(t_draw_list, t_star, g_theme.shadow, g_theme.control_hover, t_alpha);
	}

	if (t_account.favorite && t_clear) {
		controls::draw_favorite(t_draw_list, m_assets, star_icon, true, faded(m_settings->accent, t_alpha));
	} else if (t_hover > 0.0f) {
		const Color outline = star_hovered ? g_theme.text : g_theme.text_faint;
		controls::draw_favorite(t_draw_list, m_assets, star_icon, false, faded(outline, scaled_alpha(t_alpha, t_hover)));
	}
}

auto LibraryView::draw_login_step(DrawList* t_draw_list, Rect t_line, u8 t_alpha) const -> void
{
	const Font&                  secondary = m_fonts->secondary;
	const Color                  accent    = m_settings->accent;
	const LoginTimeline          timeline  = m_session->timeline();
	const WatchClock::time_point now       = WatchClock::now();
	const bool                   finished  = m_session->is_finished();
	const LoginStep              step      = login_steps::shown_step(timeline, now);
	const TimedStep              timed     = timeline.step(step, now);
	const StepState              state     = finished ? login_steps::outcome_state(m_session->stage(), timeline, now) : timed.state;
	const std::string_view       label     = finished ? std::string_view{m_session->m_status} : step_label(step, timed.state);
	const Rect                   mark{t_line.x, snapped_to_pixel(t_line.center().y - K_LOGIN_MARK_SIZE * 0.5f), K_LOGIN_MARK_SIZE, K_LOGIN_MARK_SIZE};

	char                   time_text[16];
	const std::string_view time        = finished ? std::string_view{} : login_steps::time_label(timed, time_text);
	const float            time_room   = time.empty() ? 0.0f : K_LOGIN_TIME_GAP + text_width(secondary, time);
	const float            label_x     = mark.right() + K_LOGIN_MARK_GAP;
	const float            label_room  = std::max(0.0f, t_line.right() - label_x - time_room);
	const float            label_width = std::min(text_width(secondary, label), label_room);
	const float            baseline    = secondary.centered_baseline(t_line);

	login_steps::draw_mark(t_draw_list, m_assets, mark, state, m_session->m_seconds, accent, g_theme.surface, t_alpha);
	draw_text_truncated(t_draw_list, secondary, Vec2{label_x, baseline}, label, label_room, faded(g_theme.text_dim, t_alpha));
	draw_text(t_draw_list, secondary, Vec2{label_x + label_width + K_LOGIN_TIME_GAP, baseline}, time, faded(accent, t_alpha));
}

auto LibraryView::draw_row(DrawList* t_draw_list, const Layout& t_layout, Rect t_row, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	const Font&    body      = m_fonts->body;
	const Font&    secondary = m_fonts->secondary;
	const Columns& columns   = t_layout.columns;
	const Account& account   = *m_library->account(t_account);
	const Color    accent    = m_settings->accent;
	const bool     logging   = shows_login(t_account);
	const float    hover     = t_raised ? 0.0f : m_list.m_hover[t_index];

	if (t_raised && m_list.m_lift > 0.0f) {
		const u8 lift_alpha = scaled_alpha(t_alpha, m_list.m_lift);
		t_draw_list->add_bordered_rect(t_row, rounded(K_ROW_RADIUS), faded(g_theme.popup, lift_alpha), faded(g_theme.border, lift_alpha), 1.0f);
	}

	draw_slot_highlights(t_draw_list, t_row, K_ROW_RADIUS, t_account, t_index, t_raised, t_alpha);

	if (columns.show_avatar) {
		const float avatar_y = snapped_to_pixel(t_row.center().y - K_AVATAR_SIZE * 0.5f);
		const Rect  avatar{t_row.x + columns.avatar, avatar_y, K_AVATAR_SIZE, K_AVATAR_SIZE};
		const Color behind = t_raised ? g_theme.popup : g_theme.window;

		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, avatar, account, ranked_game(), behind, t_alpha);
	}

	const float x           = t_row.x + columns.account;
	const bool  second_line = logging || columns.show_avatar || account.note[0] != '\0';
	const float block       = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float block_y     = t_row.y + (t_row.h - block) * 0.5f;
	const float username_y  = second_line ? block_y + body.ascent : body.centered_baseline(t_row);
	const Vec2  details_baseline{x, block_y + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	const Vec2 username_baseline{x, username_y};
	if (columns.show_avatar) {
		account_badges::draw_name(t_draw_list, body, username_baseline, columns.account_width, account, g_theme.text, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, body, username_baseline, account.username, columns.account_width, faded(g_theme.text, t_alpha));
	}

	if (logging) {
		draw_login_step(t_draw_list, Rect{x, details_baseline.y - secondary.ascent, columns.account_width, secondary.line_height()}, t_alpha);
	} else if (columns.show_avatar) {
		const Color link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index} ? hovered(accent) : accent;
		account_badges::draw_subline(t_draw_list, secondary, details_baseline, columns.account_width, account, ranked_game(), link, t_alpha);
	} else if (account.note[0] != '\0') {
		draw_text_truncated(t_draw_list, secondary, details_baseline, account.note, columns.account_width, faded(g_theme.text_dim, t_alpha));
	}

	if (columns.show_rank) {
		const Rect cell{t_row.x + columns.rank, t_row.y, columns.rank_width, t_row.h};
		account_badges::draw_rank_cell(t_draw_list, m_assets, m_fonts, cell, account, ranked_game(), t_alpha);
	}

	if (columns.show_win_rate) {
		const Rect cell{t_row.x + columns.win_rate, t_row.y, columns.win_rate_width, t_row.h};
		account_badges::draw_win_rate_cell(t_draw_list, m_fonts, cell, account, ranked_game(), t_alpha);
	}

	if (columns.show_region && account.region[0] != '\0') {
		const float chip_x = t_row.x + columns.region;
		controls::draw_region_chip(t_draw_list, secondary, chip_x, t_row.center().y, account.region, t_alpha);
	}

	const std::string_view button_label = logging ? login_button_label(t_account) : std::string_view{};
	const Rect             button       = button_label.empty() ? Rect{} : login_rect(t_row, button_label);
	const float            played_right = t_row.x + columns.played + columns.played_width;
	const bool             covered      = !button_label.empty() && button.x < played_right;

	if (columns.show_played && !covered) {
		char             relative[32];
		std::string_view played = "Never";
		Color            color  = g_theme.text_faint;

		if (account.last_used != 0) {
			played = relative_time(account.last_used, std::time(nullptr), relative);
			color  = g_theme.text_dim;
		}

		const Vec2 played_baseline{t_row.x + columns.played, secondary.centered_baseline(t_row)};
		draw_text_truncated(t_draw_list, secondary, played_baseline, played, columns.played_width, faded(color, t_alpha));
	}

	const Rect star       = star_rect(t_layout, t_row);
	const bool star_clear = button_label.empty() || button.x > star.right();
	draw_star(t_draw_list, star, account, t_index, t_raised, star_clear, logging ? 0.0f : hover, t_alpha);

	if (logging) {
		draw_login_state(t_draw_list, t_row, t_account, t_index, t_alpha);
		return;
	}

	if (hover <= 0.0f) return;

	const u8   shown = scaled_alpha(t_alpha, hover);
	const Vec2 slide{snapped_to_pixel((1.0f - hover) * K_PILL_SLIDE), 0.0f};
	const Rect login = login_rect(t_row, K_LOGIN_LABEL).moved(slide);
	draw_pill(t_draw_list, secondary, login, K_LOGIN_LABEL, accent, controls::contrasting_theme_text(accent), shown);
}

auto LibraryView::draw_card(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void
{
	const Font&     body      = m_fonts->body;
	const Font&     secondary = m_fonts->secondary;
	const Account&  account   = *m_library->account(t_account);
	const Game&     game      = *shown_game();
	const Color     accent    = m_settings->accent;
	const bool      logging   = shows_login(t_account);
	const float     hover     = t_raised ? 0.0f : m_list.m_hover[t_index];
	const CardParts parts     = card_parts(t_card);
	const Color     fill      = mix(g_theme.surface, g_theme.text, K_CARD_HOVER_TINT * hover);
	const Color     border    = t_raised ? g_theme.border : g_theme.separator;

	t_draw_list->add_bordered_rect(t_card, rounded(K_CARD_RADIUS), faded(fill, t_alpha), faded(border, t_alpha), 1.0f);
	draw_slot_highlights(t_draw_list, t_card, K_CARD_RADIUS, t_account, t_index, t_raised, t_alpha);

	if (shows_profiles()) {
		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, parts.avatar, account, ranked_game(), fill, t_alpha);
	} else if (game.icon != nullptr) {
		t_draw_list->add_image(parts.avatar, game.icon, faded(K_COLOR_IMAGE, t_alpha), rounded(K_CARD_ICON_RADIUS));
	} else {
		t_draw_list->add_rounded_rect(parts.avatar, rounded(K_CARD_ICON_RADIUS), faded(game.accent, t_alpha));
	}

	const Rect  names       = parts.names;
	const bool  riot_line   = shows_profiles() && account_badges::standing(account, ranked_game()) != account_badges::Standing::NO_RIOT_ID;
	const bool  second_line = riot_line || account.note[0] != '\0';
	const float username_y  = second_line ? names.y + body.ascent : body.centered_baseline(names);
	const Vec2  details_baseline{names.x, names.y + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	if (shows_profiles()) {
		account_badges::draw_name(t_draw_list, body, Vec2{names.x, username_y}, names.w, account, g_theme.text, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, body, Vec2{names.x, username_y}, account.username, names.w, faded(g_theme.text, t_alpha));
	}

	if (riot_line) {
		account_badges::draw_subline(t_draw_list, secondary, details_baseline, names.w, account, ranked_game(), accent, t_alpha);
	} else if (account.note[0] != '\0') {
		draw_text_truncated(t_draw_list, secondary, details_baseline, account.note, names.w, faded(g_theme.text_dim, t_alpha));
	}

	if (shows_ranks()) {
		draw_card_standing(t_draw_list, t_layout, t_card, parts.standing, account, t_index, t_alpha);
	}

	draw_card_footer(t_draw_list, t_card, parts.footer, t_account, t_alpha);
	draw_star(t_draw_list, star_rect(t_layout, t_card), account, t_index, t_raised, true, logging ? 0.0f : hover, t_alpha);

	if (logging) {
		draw_login_state(t_draw_list, t_card, t_account, t_index, t_alpha);
		return;
	}

	if (hover <= 0.0f) return;

	const u8   shown = scaled_alpha(t_alpha, hover);
	const Vec2 slide{snapped_to_pixel((1.0f - hover) * K_PILL_SLIDE), 0.0f};
	const Rect login = login_rect(t_card, K_LOGIN_LABEL).moved(slide);
	draw_pill(t_draw_list, secondary, login, K_LOGIN_LABEL, accent, controls::contrasting_theme_text(accent), shown);
}

auto LibraryView::draw_card_standing(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, Rect t_area, const Account& t_account, u32 t_index, u8 t_alpha) const -> void
{
	using account_badges::Standing;

	const Font&     body      = m_fonts->body;
	const Font&     secondary = m_fonts->secondary;
	const Font&     caption   = m_fonts->caption;
	const Standing  state     = account_badges::standing(t_account, ranked_game());
	const QueueRank rank      = t_account.stats.main_rank(ranked_game());
	const auto      tier      = state == Standing::RANKED ? account_badges::tier_color(rank.tier) : std::nullopt;
	const bool      light     = luminance(g_theme.surface) > luminance(g_theme.text);
	const float     wash      = light ? K_STANDING_LIGHT_TIER_TINT : K_STANDING_TIER_TINT;
	const Color     tint      = tier ? with_alpha(*tier, to_alpha(wash)) : with_alpha(g_theme.text, to_alpha(K_STANDING_TINT));

	t_draw_list->add_rounded_rect(t_area, rounded(K_STANDING_RADIUS), faded(tint, t_alpha));

	const float emblem_y = snapped_to_pixel(t_area.center().y - K_EMBLEM_SIZE.y * 0.5f);
	const Rect  emblem_box{t_area.x + K_STANDING_PADDING_X, emblem_y, K_EMBLEM_SIZE.x, K_EMBLEM_SIZE.y};
	const float text_x = emblem_box.right() + K_EMBLEM_GAP;
	const float block  = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float top    = snapped_to_pixel(t_area.center().y - block * 0.5f);
	const Vec2  first_baseline{text_x, top + body.ascent};
	const Vec2  second_baseline{text_x, top + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};
	const float room = std::max(0.0f, t_area.right() - K_STANDING_PADDING_X - text_x);

	const std::optional<Asset> unranked_emblem = account_badges::emblem_image(ranked_game(), QueueRank{});

	const auto draw_emblem = [&](std::optional<Asset> t_emblem, float t_opacity) {
		account_badges::draw_rank_image(t_draw_list, m_assets, emblem_box, t_emblem, scaled_alpha(t_alpha, t_opacity));
	};

	const auto draw_lines = [&](std::string_view t_first, Color t_first_color, std::string_view t_second, Color t_second_color, float t_first_room, float t_second_room) {
		draw_text_truncated(t_draw_list, body, first_baseline, t_first, t_first_room, faded(t_first_color, t_alpha));
		draw_text_truncated(t_draw_list, secondary, second_baseline, t_second, t_second_room, faded(t_second_color, t_alpha));
	};

	switch (state) {
		using enum Standing;

		case NO_RIOT_ID: {
			const bool  on_link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index};
			const Color link    = on_link ? hovered(m_settings->accent) : m_settings->accent;
			const Rect  target  = riot_id_link_rect(t_layout, t_card, t_account);

			draw_emblem(unranked_emblem, K_BLANK_EMBLEM);
			draw_text_truncated(t_draw_list, body, first_baseline, "No Riot ID", room, faded(g_theme.text_dim, t_alpha));
			draw_text(t_draw_list, secondary, Vec2{target.x, second_baseline.y}, account_badges::K_ADD_RIOT_ID_LABEL, faded(link, t_alpha));
			break;
		}

		case NO_REGION: {
			draw_emblem(unranked_emblem, K_BLANK_EMBLEM);
			draw_lines("Rank unknown", g_theme.text_dim, "Pick a region to look it up", g_theme.text_faint, room, room);
			break;
		}

		case NOT_FOUND: {
			const Vec2 notice_at{text_x, snapped_to_pixel(t_area.center().y - secondary.line_height() * 0.5f)};

			draw_emblem(unranked_emblem, K_BLANK_EMBLEM);
			controls::draw_notice(t_draw_list, secondary, notice_at, controls::NoticeKind::ALERT, account_badges::K_NOT_FOUND_LABEL, faded(controls::caution_color(), t_alpha));
			break;
		}

		case LOOKING_UP: {
			const Rect tier{text_x, top + body.line_height() - K_TIER_PLACEHOLDER.y, K_TIER_PLACEHOLDER.x, K_TIER_PLACEHOLDER.y};
			const Rect lp{text_x, top + body.line_height() + K_ROW_LINE_GAP, K_LP_PLACEHOLDER.x, K_LP_PLACEHOLDER.y};

			account_badges::draw_placeholder(t_draw_list, emblem_box, t_alpha);
			account_badges::draw_placeholder(t_draw_list, tier, t_alpha);
			account_badges::draw_placeholder(t_draw_list, lp, t_alpha);
			break;
		}

		case UNRANKED: {
			char                   level_text[32];
			const u32              level_number = t_account.stats.level_in(ranked_game());
			const std::string_view level        = level_number > 0 ? format_into(level_text, "Level {}", level_number) : std::string_view{};

			draw_emblem(unranked_emblem, K_UNRANKED_EMBLEM);
			draw_lines("Unranked", g_theme.text_dim, level, g_theme.text_dim, room, room);
			break;
		}

		case RANKED: {
			char                   tier_text[32];
			char                   lp_text[32];
			char                   rate_text[16];
			char                   record_text[32];
			const std::string_view tier_label = account_badges::tier_label(ranked_game(), rank, tier_text);
			const std::string_view lp         = account_badges::rank_detail(ranked_game(), rank, lp_text);
			const auto             percent    = rank.win_rate_percent();
			const float            right      = t_area.right() - K_STANDING_PADDING_X;
			float                  tier_room  = room;
			float                  lp_room    = room;

			draw_emblem(account_badges::emblem_image(ranked_game(), rank), 1.0f);

			if (percent) {
				const std::string_view rate        = format_into(rate_text, "{}%", *percent);
				const std::string_view record      = account_badges::record_label(ranked_game(), rank, record_text);
				const float            rate_x      = snapped_to_pixel(right - text_width(body, rate));
				const float            record_x    = snapped_to_pixel(right - text_width(caption, record));
				const bool             fits_rate   = text_x + text_width(body, tier_label) + K_EMBLEM_GAP <= rate_x;
				const bool             fits_record = fits_rate && text_x + text_width(secondary, lp) + K_EMBLEM_GAP <= record_x;

				if (fits_rate) {
					draw_text(t_draw_list, body, Vec2{rate_x, first_baseline.y}, rate, faded(g_theme.text, t_alpha));
					tier_room = rate_x - K_EMBLEM_GAP - text_x;
				}

				if (fits_record) {
					const Vec2 record_baseline{record_x, top + body.line_height() + K_ROW_LINE_GAP + caption.ascent};
					draw_text(t_draw_list, caption, record_baseline, record, faded(g_theme.text_faint, t_alpha));
					lp_room = record_x - K_EMBLEM_GAP - text_x;
				}
			}

			draw_lines(tier_label, g_theme.text, lp, g_theme.text_dim, tier_room, lp_room);
			break;
		}
	}
}

auto LibraryView::draw_card_footer(DrawList* t_draw_list, Rect t_card, Rect t_footer, AccountRef t_account, u8 t_alpha) const -> void
{
	const Font&    secondary = m_fonts->secondary;
	const Account& account   = *m_library->account(t_account);
	const float    baseline  = secondary.centered_baseline(t_footer);

	if (shows_login(t_account)) {
		const std::string_view label  = login_button_label(t_account);
		const Rect             button = login_rect(t_card, label.empty() ? K_LOGIN_LABEL : label);
		draw_login_step(t_draw_list, Rect{t_footer.x, t_footer.y, std::max(0.0f, button.x - K_CARD_FOOTER_GAP - t_footer.x), t_footer.h}, t_alpha);
		return;
	}

	float x = t_footer.x;

	if (account.region[0] != '\0') {
		controls::draw_region_chip(t_draw_list, secondary, x, t_footer.center().y, account.region, t_alpha);
		x += controls::region_chip_width(secondary, account.region) + K_CARD_FOOTER_GAP;
	}

	char             relative[32];
	std::string_view played       = "Never";
	Color            played_color = g_theme.text_faint;

	if (account.last_used != 0) {
		played       = relative_time(account.last_used, std::time(nullptr), relative);
		played_color = g_theme.text_dim;
	}

	draw_text_truncated(t_draw_list, secondary, Vec2{x, baseline}, played, std::max(0.0f, t_footer.right() - x), faded(played_color, t_alpha));
}

auto LibraryView::draw_login_state(DrawList* t_draw_list, Rect t_row, AccountRef t_account, u32 t_index, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const Color accent    = m_settings->accent;
	const bool  succeeded = m_session->is_finished() && m_session->stage() == LoginStage::SUCCESS;

	if (shows_cards()) {
		const Color outline = with_alpha(accent, to_alpha(K_LOGIN_OUTLINE_OPACITY));
		t_draw_list->add_rounded_outline(t_row, rounded(K_CARD_RADIUS), 1.0f, faded(outline, t_alpha));
	}

	if (succeeded) {
		const Rect  login   = login_rect(t_row, K_LOGIN_LABEL);
		const float check_x = login.right() - K_CHECK_SIZE;
		const float check_y = snapped_to_pixel(login.center().y - K_CHECK_SIZE * 0.5f);
		const Rect  check{check_x, check_y, K_CHECK_SIZE, K_CHECK_SIZE};

		controls::draw_check(t_draw_list, m_assets, check, faded(g_theme.success, t_alpha));
		return;
	}

	const std::string_view label = login_button_label(t_account);
	if (label.empty()) return;

	const Rect button        = login_rect(t_row, label);
	const bool on_row_button = m_hovered.target == Target::LOGIN || m_hovered.target == Target::CANCEL_LOGIN || m_hovered.target == Target::PERMISSION;
	const bool on_button     = on_row_button && m_hovered.index == t_index;

	if (label == K_CANCEL_LABEL) {
		const Color border = on_button ? g_theme.border : g_theme.separator;
		const Color back   = on_button ? g_theme.row_selected : g_theme.row_hover;
		const Color ink    = on_button ? g_theme.text : g_theme.text_dim;

		t_draw_list->add_bordered_rect(button, rounded(K_PILL_RADIUS), faded(back, t_alpha), faded(border, t_alpha), 1.0f);
		draw_text_centered(t_draw_list, secondary, button, label, faded(ink, t_alpha));
		return;
	}

	const Color pill = on_button ? hovered(accent) : accent;
	draw_pill(t_draw_list, secondary, button, label, pill, controls::contrasting_theme_text(accent), t_alpha);
}

auto LibraryView::draw_sheet(DrawList* t_draw_list, u8 t_alpha) -> void
{
	const Rect       sheet       = sheet_rect();
	const SheetParts parts       = sheet_parts(sheet);
	const u8         shown       = scaled_alpha(t_alpha, m_form_amount);
	const Color      scrim       = with_alpha(g_theme.window, to_alpha(K_SCRIM_OPACITY));
	const bool       region_open = m_region_list.m_open;
	const Vec2       pointer     = region_open ? Vec2{-1.0f, -1.0f} : m_mouse;

	t_draw_list->push_clip(m_bounds);
	t_draw_list->add_rect(m_bounds, faded(scrim, shown));
	t_draw_list->add_shadow(sheet, 0.0f, K_SHEET_SHADOW_BLUR, faded(g_theme.shadow, shown));
	t_draw_list->add_rect(sheet, faded(g_theme.popup, t_alpha));
	t_draw_list->add_rect(Rect{sheet.x - 1.0f, sheet.y, 1.0f, sheet.h}, faded(g_theme.border, t_alpha));
	t_draw_list->add_rect(Rect{sheet.x, parts.footer.y, sheet.w, 1.0f}, faded(g_theme.separator, t_alpha));

	t_draw_list->push_clip(parts.body);
	m_form_view.draw(t_draw_list, &m_form, parts.form, m_library->games[*m_list.m_game], m_mouse, region_open, t_alpha);
	t_draw_list->pop_clip();

	m_form_view.draw_buttons(t_draw_list, m_form, parts.buttons, pointer, t_alpha);
	t_draw_list->pop_clip();
}

auto LibraryView::draw_message(DrawList* t_draw_list, const Layout& t_layout, std::string_view t_title, std::string_view t_hint, u8 t_alpha) const -> void
{
	const float area_height = std::max(0.0f, m_bounds.bottom() - t_layout.labels.y - K_HEADER_GAP * 2.0f);
	const Rect  area{m_bounds.x, t_layout.labels.y, m_bounds.w, area_height};

	controls::draw_empty_message(t_draw_list, m_fonts->body, m_fonts->secondary, area, t_title, t_hint, t_alpha);
}

auto LibraryView::draw(DrawList* t_draw_list, u8 t_alpha) -> void
{
	if (!m_list.has_game() || t_alpha == 0) return;

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	const u8              header   = scaled_alpha(t_alpha, eased_out(m_appear));

	draw_header(t_draw_list, layout, header);

	if (accounts.count == 0) {
		if (m_filter.value().empty()) {
			draw_message(t_draw_list, layout, K_EMPTY_TITLE, "", header);
		} else {
			draw_message(t_draw_list, layout, K_NO_MATCHES_TITLE, K_NO_MATCHES_HINT, header);
		}
	} else {
		draw_accounts(t_draw_list, layout, accounts, header, t_alpha);
	}

	if (form_shown()) {
		draw_sheet(t_draw_list, t_alpha);
	}

	m_region_list.draw(t_draw_list, m_mouse);
}

auto LibraryView::draw_accounts(DrawList* t_draw_list, const Layout& t_layout, const VisibleAccounts& t_accounts, u8 t_header_alpha, u8 t_alpha) const -> void
{
	if (!shows_cards()) {
		draw_labels(t_draw_list, t_layout, t_header_alpha);
	}

	const RowSet& raised = m_list.m_drag.lifted ? m_list.m_drag.rows : m_list.m_raised;

	t_draw_list->push_clip(t_layout.rows_area);

	for (const u32 row : std::views::iota(0u, t_accounts.count)) {
		if (raised[row]) continue;

		const float entrance = row_entrance(row);
		const Vec2  rise{0.0f, snapped_to_pixel((1.0f - entrance) * K_ROW_RISE)};
		const Rect  rect = row_rect(t_layout, t_accounts, row).moved(rise);
		if (entrance <= 0.0f || !rect.overlaps_vertically(t_layout.rows_area)) continue;

		draw_slot(t_draw_list, t_layout, rect, t_accounts.refs[row], row, false, scaled_alpha(t_alpha, entrance));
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
		draw_slot(t_draw_list, t_layout, rect, t_accounts.refs[row], row, true, t_alpha);
		t_draw_list->pop_scale();
	}

	t_draw_list->pop_clip();

	const ScrollGeometry geometry = scroll_geometry(t_layout, t_accounts);
	m_scroll.draw_edge_fade(t_draw_list, t_layout.rows_area, geometry, faded(g_theme.window, t_alpha));
	m_scroll.draw(t_draw_list, geometry, m_mouse, t_alpha);

	if (m_list.m_selection.box_shown()) {
		const Rect box = m_list.m_selection.box_rect(first_row_y(t_layout));

		t_draw_list->push_clip(marquee_area(t_layout));
		controls::draw_marquee(t_draw_list, box, m_settings->accent, t_alpha);
		t_draw_list->pop_clip();
	}
}
