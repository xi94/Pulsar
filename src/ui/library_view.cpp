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
constexpr float K_CONTROL_RADIUS     = 8.0f;
constexpr float K_ADD_PADDING_X      = 12.0f;
constexpr float K_ADD_ICON_SIZE      = 14.0f;
constexpr float K_ADD_ICON_GAP       = 6.0f;
constexpr float K_ROW_PADDING_Y      = 10.0f;
constexpr float K_ROW_LINE_GAP       = 3.0f;
constexpr float K_AVATAR_SIZE        = 36.0f;
constexpr float K_AVATAR_GAP         = 12.0f;
constexpr float K_CARDS_TOP_GAP      = 16.0f;
constexpr float K_CARD_MIN_WIDTH     = 240.0f;
constexpr float K_CARD_MAX_WIDTH     = 320.0f;
constexpr float K_CARD_GAP           = 12.0f;
constexpr float K_CARD_PADDING       = 14.0f;
constexpr float K_CARD_RADIUS        = 12.0f;
constexpr float K_CARD_AVATAR_SIZE   = 40.0f;
constexpr float K_CARD_AVATAR_GAP    = 11.0f;
constexpr float K_CARD_ICON_RADIUS   = 10.0f;
constexpr float K_CARD_SECTION_GAP   = 12.0f;
constexpr float K_CARD_HOVER_TINT    = 0.08f;
constexpr float K_CARD_FOOTER_HEIGHT = 26.0f;
constexpr float K_CARD_FOOTER_GAP    = 8.0f;
constexpr Vec2  K_CARD_STAR_INSET{10.0f, 12.0f};
constexpr float K_STANDING_PADDING_X = 12.0f;
constexpr float K_STANDING_PADDING_Y = 10.0f;
constexpr float K_STANDING_RADIUS    = 10.0f;
constexpr float K_STANDING_TINT      = 0.04f;
constexpr Vec2  K_EMBLEM_SIZE{52.0f, 40.0f};
constexpr float K_EMBLEM_GAP       = 12.0f;
constexpr float K_UNRANKED_EMBLEM  = 0.6f;
constexpr float K_BLANK_EMBLEM     = 0.35f;
constexpr float K_FLEX_CREST_SIZE  = 15.0f;
constexpr float K_FLEX_CREST_GAP   = 5.0f;
constexpr float K_AUTO_SCROLL_ZONE = 34.0f;
constexpr Vec2  K_TIER_PLACEHOLDER{76.0f, 11.0f};
constexpr Vec2  K_LP_PLACEHOLDER{40.0f, 9.0f};
constexpr float K_ROW_RADIUS             = 8.0f;
constexpr float K_ROW_INSET              = 10.0f;
constexpr float K_STAR_SIZE              = 24.0f;
constexpr float K_STAR_ICON_INSET        = 4.0f;
constexpr float K_ROW_HOVER_SHARE        = 0.3f;
constexpr float K_HIGHLIGHT_INSET_Y      = 2.0f;
constexpr float K_SELECTED_ALPHA         = 38.0f;
constexpr float K_COLUMN_GAP             = 16.0f;
constexpr float K_MIN_ACCOUNT_WIDTH      = 140.0f;
constexpr float K_PILL_PADDING_X         = 12.0f;
constexpr float K_PILL_HEIGHT            = 26.0f;
constexpr float K_PILL_RADIUS            = 7.0f;
constexpr float K_PILL_SLIDE             = 6.0f;
constexpr float K_ACTION_GAP             = 6.0f;
constexpr float K_CHECK_SIZE             = 18.0f;
constexpr float K_PROGRESS_HEIGHT        = 2.0f;
constexpr float K_PROGRESS_INSET         = 12.0f;
constexpr float K_PROGRESS_BOTTOM        = 3.0f;
constexpr float K_STATUS_RISE            = 4.0f;
constexpr float K_STATUS_TINT            = 0.55f;
constexpr u8    K_FLASH_ALPHA            = 46;
constexpr float K_SCROLLBAR_MARGIN       = 4.0f;
constexpr float K_HOVER_EASE_RATE        = 20.0f;
constexpr float K_APPEAR_SECONDS         = 0.32f;
constexpr float K_ROW_STAGGER            = 0.06f;
constexpr u32   K_STAGGERED_ROWS         = 6;
constexpr float K_ROW_RISE               = 6.0f;
constexpr float K_DRAG_THRESHOLD         = 4.0f;
constexpr float K_AUTO_SCROLL_SPEED      = 540.0f;
constexpr float K_FORM_EASE_RATE         = 16.0f;
constexpr float K_FORM_PADDING           = 14.0f;
constexpr float K_FORM_RADIUS            = 10.0f;
constexpr float K_FORM_TITLE_GAP         = 12.0f;
constexpr float K_FORM_COLUMN_GAP        = 12.0f;
constexpr float K_FORM_ROW_GAP           = 10.0f;
constexpr float K_FORM_LABEL_GAP         = 4.0f;
constexpr float K_FORM_FOOTER_GAP        = 14.0f;
constexpr float K_FORM_TWO_COLUMNS       = 380.0f;
constexpr float K_FORM_ICON_SIZE         = 14.0f;
constexpr float K_FORM_ICON_GAP          = 8.0f;
constexpr float K_INPUT_MIN_HEIGHT       = 32.0f;
constexpr float K_INPUT_TEXT_ROOM        = 12.0f;
constexpr float K_INPUT_RADIUS           = 7.0f;
constexpr float K_INPUT_PADDING_X        = 10.0f;
constexpr float K_INPUT_FOCUS_BORDER     = 1.5f;
constexpr float K_FOCUS_GLOW_BLUR        = 8.0f;
constexpr u8    K_FOCUS_GLOW_ALPHA       = 60;
constexpr float K_ACTIVE_LABEL_TINT      = 0.6f;
constexpr float K_REVEAL_SIZE            = 22.0f;
constexpr float K_REVEAL_MARGIN          = 6.0f;
constexpr float K_CHIP_SHRINK            = 6.0f;
constexpr float K_CHIP_PADDING_X         = 10.0f;
constexpr float K_CHIP_GAP               = 6.0f;
constexpr float K_CHIP_RADIUS            = 7.0f;
constexpr float K_SHOWN_CHIP_TINT        = 0.18f;
constexpr float K_SHOWN_BORDER_TINT      = 0.6f;
constexpr u8    K_HIDDEN_ICON_ALPHA      = 130;
constexpr float K_GAME_CHIP_ICON         = 16.0f;
constexpr float K_GAME_CHIP_ICON_GAP     = 6.0f;
constexpr float K_GAME_CHIP_ICON_RADIUS  = 4.0f;
constexpr float K_BUTTON_HEIGHT          = 28.0f;
constexpr float K_BUTTON_PADDING_X       = 16.0f;
constexpr float K_BUTTON_MIN_WIDTH       = 72.0f;
constexpr float K_BUTTON_GAP             = 8.0f;
constexpr float K_SUCCESS_LINGER_SECONDS = 2.5f;
constexpr float K_FAILURE_LINGER_SECONDS = 8.0f;
constexpr float K_FLASH_SECONDS          = 1.2f;
constexpr u32   K_FILTER_MAX_LENGTH      = 64;
constexpr Color K_COLOR_IMAGE{255, 255, 255, 255};

constexpr float K_CHEVRON_MARGIN = 12.0f;
constexpr Vec2  K_CHEVRON_SIZE{9.0f, 5.0f};

constexpr std::string_view                       K_LOGIN_LABEL      = "Login";
constexpr std::string_view                       K_CANCEL_LABEL     = "Cancel";
constexpr std::string_view                       K_RETRY_LABEL      = "Try again";
constexpr std::string_view                       K_PERMISSION_LABEL = "Open settings";
constexpr std::string_view                       K_ADD_LABEL        = "Add account";
constexpr std::string_view                       K_OPTIONAL_SUFFIX  = " (optional)";
constexpr std::string_view                       K_EMPTY_TITLE      = "No accounts yet";
constexpr std::string_view                       K_NO_MATCHES_TITLE = "No matches";
constexpr std::string_view                       K_NO_MATCHES_HINT  = "Try a different name, note or region.";
constexpr std::string_view                       K_ESCAPE_HINT      = "Esc to cancel";
constexpr EnumArray<EditField, std::string_view> K_FIELD_LABELS{{"Note", "Username", "Password", "Riot ID"}};

constexpr EditField K_FIELD_ORDER[]{EditField::USERNAME, EditField::PASSWORD, EditField::RIOT_ID, EditField::NOTE};

[[nodiscard]] auto eased_out(float t_amount) -> float
{
	return 1.0f - std::pow(1.0f - t_amount, 3.0f);
}

[[nodiscard]] auto scaled_alpha(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * std::clamp(t_amount, 0.0f, 1.0f));
}

[[nodiscard]] auto hover_target(bool t_lit) -> float
{
	return t_lit ? 1.0f : 0.0f;
}

[[nodiscard]] auto contained(Rect t_box, float t_aspect) -> Rect
{
	const float box_aspect = t_box.w / t_box.h;
	const float width      = t_aspect > box_aspect ? t_box.w : t_box.h * t_aspect;
	const float height     = t_aspect > box_aspect ? t_box.w / t_aspect : t_box.h;

	return t_box.centered(width, height);
}

auto draw_input_box(DrawList* t_draw_list, Rect t_rect, Color t_border, bool t_focused, Color t_accent, u8 t_alpha) -> void
{
	if (t_focused) {
		const Color glow = with_alpha(t_accent, static_cast<u8>(K_FOCUS_GLOW_ALPHA * t_alpha / 255));
		t_draw_list->add_shadow(t_rect, K_INPUT_RADIUS, K_FOCUS_GLOW_BLUR, glow);
	}

	const float border_width = t_focused ? K_INPUT_FOCUS_BORDER : 1.0f;
	t_draw_list->add_bordered_rect(t_rect, rounded(K_INPUT_RADIUS), faded(g_theme.field, t_alpha), faded(t_border, t_alpha), border_width);
}

auto draw_pill(DrawList* t_draw_list, const Font& t_font, Rect t_rect, std::string_view t_label, Color t_fill, Color t_ink, u8 t_alpha) -> void
{
	t_draw_list->add_rounded_rect(t_rect, rounded(K_PILL_RADIUS), faded(t_fill, t_alpha));
	draw_text_centered(t_draw_list, t_font, t_rect, t_label, faded(t_ink, t_alpha));
}

auto draw_optional_label(DrawList* t_draw_list, const Font& t_font, Rect t_label, std::string_view t_text, Color t_color, u8 t_alpha) -> void
{
	const Vec2 text_at{t_label.x, t_label.y + t_font.ascent};
	const Vec2 suffix_at{text_at.x + text_width(t_font, t_text), text_at.y};

	draw_text(t_draw_list, t_font, text_at, t_text, faded(t_color, t_alpha));
	draw_text(t_draw_list, t_font, suffix_at, K_OPTIONAL_SUFFIX, faded(g_theme.text_faint, t_alpha));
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
	, m_region_list(t_fonts, t_assets, t_settings, ListPopupOptions{.empty_message = "No regions"})
{
	m_filter.set_max_length(K_FILTER_MAX_LENGTH);
	m_filter.m_placeholder = "Filter accounts";
}

auto LibraryView::show_game(std::optional<u32> t_game) -> void
{
	if (t_game == m_list.m_game) return;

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

	const float header_height = std::max(title.line_height(), K_CONTROL_HEIGHT);
	layout.header             = Rect{left, m_bounds.y + K_PADDING_TOP, width, header_height};
	layout.title_baseline     = title.centered_baseline(layout.header);

	const float add_width    = K_ADD_PADDING_X * 2.0f + K_ADD_ICON_SIZE + K_ADD_ICON_GAP + text_width(secondary, K_ADD_LABEL);
	const float filter_width = std::clamp(width * K_FILTER_SHARE, K_FILTER_MIN_WIDTH, K_FILTER_MAX_WIDTH);
	const float control_y    = snapped_to_pixel(layout.header.center().y - K_CONTROL_HEIGHT * 0.5f);

	layout.add    = Rect{layout.header.right() - add_width, control_y, add_width, K_CONTROL_HEIGHT};
	layout.filter = Rect{layout.add.x - K_CONTROL_GAP - filter_width, control_y, filter_width, K_CONTROL_HEIGHT};

	const float labels_top    = layout.header.bottom() + (shows_cards() ? K_CARDS_TOP_GAP : K_HEADER_GAP);
	const float labels_height = shows_cards() ? 0.0f : caption.line_height() + K_LABELS_PADDING_Y * 2.0f;
	layout.labels             = Rect{left - K_ROWS_BLEED, labels_top, width + K_ROWS_BLEED * 2.0f, labels_height};

	const float rows_top    = layout.labels.bottom();
	const float rows_height = std::max(0.0f, m_bounds.bottom() - rows_top);
	layout.rows_area        = Rect{layout.labels.x, rows_top, layout.labels.w, rows_height};

	if (shows_cards()) {
		const u32   fitting    = static_cast<u32>((width + K_CARD_GAP) / (K_CARD_MIN_WIDTH + K_CARD_GAP));
		const u32   columns    = std::max(fitting, 1u);
		const float gaps       = K_CARD_GAP * static_cast<float>(columns - 1);
		const float card_width = std::min(K_CARD_MAX_WIDTH, std::floor((width - gaps) / static_cast<float>(columns)));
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
	columns.show_win_rate  = ranked;
	columns.show_region    = true;
	columns.show_played    = true;

	const auto place = [&columns] {
		float right = columns.actions;

		const auto take = [&right](bool t_shown, float t_width, float* t_x) {
			if (!t_shown) return;

			*t_x  = right - K_COLUMN_GAP - t_width;
			right = *t_x;
		};

		take(columns.show_played, columns.played_width, &columns.played);
		take(columns.show_region, columns.region_width, &columns.region);
		take(columns.show_win_rate, columns.win_rate_width, &columns.win_rate);
		take(columns.show_rank, columns.rank_width, &columns.rank);

		columns.account_width = right - K_COLUMN_GAP - columns.account;
	};

	place();

	for (bool* shown : {&columns.show_played, &columns.show_win_rate, &columns.show_region, &columns.show_rank}) {
		if (columns.account_width >= K_MIN_ACCOUNT_WIDTH) break;

		*shown = false;
		place();
	}

	columns.account_width = std::max(0.0f, columns.account_width);

	return columns;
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
	if (!shows_profiles() || account_badges::standing(t_account, ranked_game()) != account_badges::Standing::NO_RIOT_ID) return Rect{};

	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;

	if (shows_cards()) {
		if (!shows_ranks()) return Rect{};

		const Rect  standing = card_parts(t_slot).standing;
		const float text_x   = standing.x + K_STANDING_PADDING_X + K_EMBLEM_SIZE.x + K_EMBLEM_GAP;
		const float top      = standing.center().y - (body.line_height() + K_ROW_LINE_GAP + secondary.line_height()) * 0.5f;
		const Vec2  baseline{text_x, top + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

		return account_badges::add_riot_id_rect(secondary, baseline);
	}

	const float block   = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float block_y = t_slot.y + (t_slot.h - block) * 0.5f;
	const Vec2  baseline{t_slot.x + t_layout.columns.account, block_y + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	return account_badges::add_riot_id_rect(secondary, baseline);
}

auto LibraryView::form_at_top() const -> bool
{
	return !m_form.m_account || shows_cards();
}

auto LibraryView::form_width(const Layout& t_layout) const -> float
{
	return shows_cards() ? t_layout.slots_width : t_layout.rows_area.w;
}

auto LibraryView::form_shown() const -> bool
{
	return m_form_open || m_form_amount > 0.0f;
}

auto LibraryView::form_row(const VisibleAccounts& t_accounts) const -> std::optional<u32>
{
	if (!form_shown() || form_at_top()) return std::nullopt;

	return t_accounts.row_of(*m_form.m_account);
}

auto LibraryView::form_growth(const Layout& t_layout) const -> float
{
	if (!form_shown()) return 0.0f;

	const float opened = form_at_top() ? m_form_height + K_CARD_GAP : m_form_height - t_layout.slot_size.y;

	return std::max(0.0f, opened) * m_form_amount;
}

auto LibraryView::form_card(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> Rect
{
	const float top   = first_row_y(t_layout);
	const float width = form_width(t_layout);

	if (form_at_top()) {
		const float opened_height = m_form_height * m_form_amount;
		return Rect{t_layout.slots_x, top, width, opened_height};
	}

	const std::optional<u32> row = form_row(t_accounts);
	if (!row) return Rect{};

	const float row_y         = top + t_layout.grid.position(*row).y + m_list.m_offsets[*row].value.y;
	const float growth        = std::max(0.0f, m_form_height - t_layout.slot_size.y) * m_form_amount;
	const float opened_height = t_layout.slot_size.y + growth;

	return Rect{t_layout.slots_x, row_y, width, opened_height};
}

auto LibraryView::reveal_form(const Layout& t_layout, const VisibleAccounts& t_accounts) -> void
{
	const Rect  card        = form_card(t_layout, t_accounts);
	const float open_growth = form_at_top() ? m_form_height + K_CARD_GAP : std::max(0.0f, m_form_height - t_layout.slot_size.y);
	const float card_bottom = card.y + std::min(m_form_height, t_layout.rows_area.h);

	ScrollGeometry geometry = scroll_geometry(t_layout, t_accounts);
	geometry.content_height += open_growth * (1.0f - m_form_amount);

	m_scroll.reveal(card.y, card_bottom, t_layout.rows_area.y, t_layout.rows_area.bottom(), geometry);
}

auto LibraryView::form_layout(Rect t_card) const -> LibraryView::FormLayout
{
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const float width     = std::max(0.0f, t_card.w - K_FORM_PADDING * 2.0f);
	const Rect  inner{t_card.x + K_FORM_PADDING, t_card.y + K_FORM_PADDING, width, 0.0f};

	FormLayout form{};
	form.title = Rect{inner.x, inner.y, inner.w, body.line_height()};

	const bool  two_columns  = inner.w >= K_FORM_TWO_COLUMNS;
	const float column       = two_columns ? (inner.w - K_FORM_COLUMN_GAP) * 0.5f : inner.w;
	const float second_x     = two_columns ? inner.x + column + K_FORM_COLUMN_GAP : inner.x;
	const float label_height = secondary.line_height();
	const float input_height = std::max(K_INPUT_MIN_HEIGHT, body.line_height() + K_INPUT_TEXT_ROOM);
	const float block        = label_height + K_FORM_LABEL_GAP + input_height;

	const auto place = [&](EditField t_field, float t_x, float t_y) {
		form.labels[t_field] = Rect{t_x, t_y, column, label_height};
		form.fields[t_field] = Rect{t_x, t_y + label_height + K_FORM_LABEL_GAP, column, input_height};
	};

	float y = form.title.bottom() + K_FORM_TITLE_GAP;

	place(EditField::USERNAME, inner.x, y);
	if (!two_columns) {
		y += block + K_FORM_ROW_GAP;
	}

	place(EditField::PASSWORD, second_x, y);
	y += block + K_FORM_ROW_GAP;

	place(EditField::RIOT_ID, inner.x, y);
	if (!two_columns) {
		y += block + K_FORM_ROW_GAP;
	}

	form.region_label = Rect{second_x, y, column, label_height};
	form.region       = Rect{second_x, y + label_height + K_FORM_LABEL_GAP, column, input_height};
	y                 = std::max(form.fields[EditField::RIOT_ID].bottom(), form.region.bottom()) + K_FORM_ROW_GAP;

	place(EditField::NOTE, inner.x, y);

	const float chip_height = input_height - K_CHIP_SHRINK;
	y                       = form.fields[EditField::NOTE].bottom() + K_FORM_ROW_GAP;

	form.has_games = m_library->game_count > 1;
	if (form.has_games) {
		form.show_in_label = Rect{inner.x, y, inner.w, label_height};

		float chip_x = inner.x;
		float chip_y = y + label_height + K_FORM_LABEL_GAP;

		for (const u32 game : std::views::iota(0u, m_library->game_count)) {
			const float title_width = text_width(secondary, m_library->games[game].short_title);
			const float chip_width  = K_CHIP_PADDING_X * 2.0f + K_GAME_CHIP_ICON + K_GAME_CHIP_ICON_GAP + title_width;

			if (chip_x > inner.x && chip_x + chip_width > inner.right()) {
				chip_x = inner.x;
				chip_y += chip_height + K_CHIP_GAP;
			}

			form.games[game] = Rect{chip_x, chip_y, chip_width, chip_height};
			chip_x += chip_width + K_CHIP_GAP;
		}

		y = chip_y + chip_height + K_FORM_ROW_GAP;
	}

	y += K_FORM_FOOTER_GAP - K_FORM_ROW_GAP;

	const float save_width   = std::max(K_BUTTON_MIN_WIDTH, text_width(body, "Save") + K_BUTTON_PADDING_X * 2.0f);
	const float cancel_width = std::max(K_BUTTON_MIN_WIDTH, text_width(body, "Cancel") + K_BUTTON_PADDING_X * 2.0f);
	form.save                = Rect{inner.right() - save_width, y, save_width, K_BUTTON_HEIGHT};
	form.cancel              = Rect{form.save.x - K_BUTTON_GAP - cancel_width, y, cancel_width, K_BUTTON_HEIGHT};

	const Rect  password = form.fields[EditField::PASSWORD];
	const float reveal_y = snapped_to_pixel(password.center().y - K_REVEAL_SIZE * 0.5f);
	form.reveal          = Rect{password.right() - K_REVEAL_SIZE - K_REVEAL_MARGIN, reveal_y, K_REVEAL_SIZE, K_REVEAL_SIZE};
	form.height          = form.save.bottom() + K_FORM_PADDING - t_card.y;

	return form;
}

auto LibraryView::field_text_rect(const FormLayout& t_form, EditField t_field) const -> Rect
{
	Rect text = t_form.fields[t_field].inset(K_INPUT_PADDING_X, 0.0f);

	if (t_field == EditField::PASSWORD) {
		text.w = std::max(0.0f, text.w - K_REVEAL_SIZE);
	}

	return text;
}

auto LibraryView::row_rect(const Layout& t_layout, const VisibleAccounts& t_accounts, u32 t_row) const -> Rect
{
	const Vec2 slot = t_layout.grid.position(t_row) + m_list.m_offsets[t_row].value;

	const std::optional<u32> edited = form_row(t_accounts);
	const bool               pushed = form_shown() && (form_at_top() || (edited && t_row > *edited));
	const float              growth = pushed ? form_growth(t_layout) : 0.0f;

	return Rect{t_layout.slots_x + slot.x, first_row_y(t_layout) + slot.y + growth, t_layout.slot_size.x, t_layout.slot_size.y};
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

	return slots + form_growth(t_layout) + K_PADDING_BOTTOM;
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

	const Layout layout    = this->layout();
	const bool   filtering = !m_filter.value().empty();

	if (filtering && controls::search_clear_rect(layout.filter).contains(t_point)) return Hit{Target::FILTER_CLEAR};
	if (layout.filter.contains(t_point)) return Hit{Target::FILTER};
	if (layout.add.contains(t_point)) return Hit{Target::ADD};

	const VisibleAccounts accounts = m_list.rows();

	if (accounts.count == 0 && !form_shown()) {
		return Hit{};
	}

	const ScrollGeometry geometry = scroll_geometry(layout, accounts);
	if (!layout.rows_area.contains(t_point) || m_scroll.is_over_track(t_point, geometry)) return Hit{};

	if (form_shown()) {
		const Rect card       = form_card(layout, accounts);
		const bool form_ready = m_form_open && m_form_amount > 0.5f;
		if (card.contains(t_point)) return form_ready ? form_hit(card, t_point) : Hit{Target::FORM};
	}

	const std::optional<u32> edited = form_row(accounts);

	for (const u32 row : std::views::iota(0u, accounts.count)) {
		if (row == edited) continue;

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

auto LibraryView::form_hit(Rect t_card, Vec2 t_point) const -> LibraryView::Hit
{
	const FormLayout form = form_layout(t_card);

	if (form.reveal.contains(t_point)) return Hit{Target::REVEAL};

	for (const EditField field : each<EditField>()) {
		if (form.fields[field].contains(t_point)) return Hit{.target = Target::FIELD, .field = field};
	}

	if (form.region.contains(t_point)) return Hit{Target::REGION};

	if (form.has_games) {
		for (const u32 game : std::views::iota(0u, m_library->game_count)) {
			if (form.games[game].contains(t_point)) return Hit{Target::SHOW_IN, game};
		}
	}

	if (form.cancel.contains(t_point)) return Hit{Target::CANCEL_FORM};
	if (form.save.contains(t_point)) return Hit{Target::SAVE};

	return Hit{Target::FORM};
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

		case REVEAL: {
			m_form.toggle_password_shown();
			break;
		}

		case REGION: {
			open_region_list();
			break;
		}

		case SHOW_IN: {
			if (t_hit.index < m_library->game_count) {
				m_form.toggle_game(t_hit.index);
			}

			break;
		}

		case CANCEL_FORM: {
			close_form(true);
			break;
		}

		case SAVE: {
			save_form();
			break;
		}

		case ROW: {
			m_list.m_selection.clear();
			break;
		}

		case NONE:
		case FILTER:
		case FIELD:
		case FORM: {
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
		m_form.focus(EditField::USERNAME);
		return;
	}

	cancel_drag();
	m_list.m_selection.clear();

	if (form_shown()) {
		close_form(false);
	}

	m_form_open         = true;
	m_form_amount       = 0.0f;
	m_keep_form_in_view = true;
	m_region_list.close();
	m_form.start(*m_library, t_account, *m_list.m_game);
	focus_filter(false);

	const Rect measured{0.0f, 0.0f, form_width(layout()), 0.0f};
	m_form_height = form_layout(measured).height;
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

	const Layout             layout     = this->layout();
	const VisibleAccounts    before     = m_list.rows();
	const std::optional<u32> edited     = form_row(before);
	const float              growth     = form_growth(layout);
	const std::optional<u32> first_gone = before.row_of(t_accounts.front());

	for (const AccountRef removed : m_list.delete_accounts(t_accounts)) {
		shift_after_removal(&m_flash_account, removed);
	}

	close_form(false);
	m_list.slide_from(before, layout.grid);

	if (edited && first_gone) {
		const u32 shown = m_list.rows().count;

		for (const u32 row : std::views::iota(std::min(*first_gone, shown), shown)) {
			m_list.m_offsets[row].jump_to(m_list.m_offsets[row].value + Vec2{0.0f, growth});
		}
	}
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
		const Rect  measured      = Rect{layout.slots_x, 0.0f, form_width(layout), 0.0f};
		const float target_height = form_layout(measured).height;
		const float target_amount = m_form_open ? 1.0f : 0.0f;

		m_form_height = animation::ease_toward(m_form_height, target_height, K_FORM_EASE_RATE, t_delta_seconds, animation::K_SETTLED_PIXELS);

		const float settled_amount = animation::K_SETTLED_PIXELS / std::max(m_form_height, 1.0f);
		m_form_amount              = animation::ease_toward(m_form_amount, target_amount, K_FORM_EASE_RATE, t_delta_seconds, settled_amount);

		const bool settling = m_form_amount < 1.0f || m_form_height != target_height;
		if (m_form_open && (settling || m_keep_form_in_view)) {
			reveal_form(layout, accounts);
			m_keep_form_in_view = settling;
		}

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

	const bool add_lit = m_hovered.target == Target::ADD && layout.add.contains(m_mouse);
	m_add_hover        = animation::ease_toward(m_add_hover, hover_target(add_lit), K_HOVER_EASE_RATE, t_delta_seconds);

	const std::optional<u32> hovered_row = is_row_target(m_hovered.target) ? std::optional{m_hovered.index} : std::nullopt;
	m_list.ease_hover(hovered_row, accounts.count, t_delta_seconds);

	update_drag(t_delta_seconds);

	const Rect region_box = form_shown() ? form_layout(form_card(layout, accounts)).region : Rect{};
	m_region_list.update(t_delta_seconds, region_box, m_bounds);
}

auto LibraryView::on_pointer_down(Vec2 t_point) -> void
{
	if (m_region_list.m_open) {
		m_region_list.on_pointer_down(t_point);
		return;
	}

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	if (m_scroll.on_pointer_down(t_point, scroll_geometry(layout, accounts))) return;

	const Hit hit = hit_at(t_point);
	m_pressed     = hit;

	const bool on_filter = hit.target == Target::FILTER || hit.target == Target::FILTER_CLEAR;
	const bool on_form   = hit.target == Target::FIELD || hit.target == Target::REVEAL || hit.target == Target::FORM;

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

		case FIELD: {
			const FormLayout form      = form_layout(form_card(layout, accounts));
			const Rect       text_area = field_text_rect(form, hit.field);

			m_form.focus(hit.field);
			m_form.m_fields[hit.field].on_pointer_down(m_fonts->body, text_area, t_point.x);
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

	const Layout          layout   = this->layout();
	const VisibleAccounts accounts = m_list.rows();
	bool                  handled  = false;

	if (m_filter.m_selecting) {
		const Rect text_area = controls::search_text_rect(layout.filter, K_FILTER_INSET);
		m_filter.on_pointer_move(m_fonts->secondary, text_area, t_point.x);
		handled = true;
	}

	if (form_shown() && m_form.is_selecting_text()) {
		const FormLayout form = form_layout(form_card(layout, accounts));

		for (const EditField field : each<EditField>()) {
			TextInput* input = &m_form.m_fields[field];
			if (!input->m_selecting) continue;

			input->on_pointer_move(m_fonts->body, field_text_rect(form, field), t_point.x);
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

	if (hit.target == Target::FILTER) {
		const Rect text_area = controls::search_text_rect(layout.filter, K_FILTER_INSET);

		focus_filter(true);
		m_filter.on_right_click(m_fonts->secondary, text_area, t_point.x);
		m_commands->push(Command{.type = CommandType::SHOW_TEXT_MENU, .position = t_point, .text_input = &m_filter});
		return;
	}

	if (hit.target == Target::FIELD) {
		const FormLayout form      = form_layout(form_card(layout, accounts));
		const Rect       text_area = field_text_rect(form, hit.field);
		TextInput*       input     = &m_form.m_fields[hit.field];

		m_form.focus(hit.field);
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
				m_form.focus(EditField::USERNAME);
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
		m_form.m_fields[*field].on_char(t_character);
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
	if (m_list.m_drag.lifted) return CursorKind::MOVE;
	if (m_list.m_selection.m_box) return CursorKind::ARROW;
	if (m_scroll.m_dragging) return CursorKind::DRAG;
	if (m_filter.m_selecting || m_form.is_selecting_text()) return CursorKind::I_BEAM;

	switch (hit_at(m_mouse).target) {
		using enum Target;

		case FILTER:
		case FIELD: {
			return CursorKind::I_BEAM;
		}

		case NONE:
		case ROW:
		case FORM: {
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
	const Font& title     = m_fonts->title;
	const Font& secondary = m_fonts->secondary;
	const Game& game      = m_library->games[*m_list.m_game];
	const Color accent    = m_settings->accent;

	const Vec2  title_baseline{t_layout.header.x, t_layout.title_baseline};
	const float title_room = std::max(0.0f, t_layout.filter.x - K_TITLE_GAP - t_layout.header.x);

	draw_text_truncated(t_draw_list, title, title_baseline, game.title, title_room, faded(g_theme.text, t_alpha));
	controls::draw_search_field(t_draw_list, secondary, t_layout.filter, K_FILTER_INSET, &m_filter, m_mouse, accent, t_alpha);

	const Rect  add    = t_layout.add;
	const Color border = mix(g_theme.separator, g_theme.border, m_add_hover);
	const Color ink    = mix(g_theme.text_dim, g_theme.text, m_add_hover);
	const Color fill   = faded(g_theme.row_hover, scaled_alpha(t_alpha, m_add_hover));
	const float plus_y = snapped_to_pixel(add.center().y - K_ADD_ICON_SIZE * 0.5f);
	const Rect  plus{add.x + K_ADD_PADDING_X, plus_y, K_ADD_ICON_SIZE, K_ADD_ICON_SIZE};
	const Vec2  label_baseline{plus.right() + K_ADD_ICON_GAP, secondary.centered_baseline(add)};

	t_draw_list->add_bordered_rect(add, rounded(K_CONTROL_RADIUS), fill, faded(border, t_alpha), 1.0f);
	t_draw_list->add_image(plus, m_assets->texture(Asset::ICON_ADD), faded(ink, t_alpha));
	draw_text(t_draw_list, secondary, label_baseline, K_ADD_LABEL, faded(ink, t_alpha));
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

auto LibraryView::draw_login_status(DrawList* t_draw_list, Vec2 t_baseline, float t_room, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;

	Color status = mix(g_theme.text_dim, m_settings->accent, K_STATUS_TINT);
	if (m_session->is_finished()) {
		status = m_session->stage() == LoginStage::SUCCESS ? g_theme.success : g_theme.error;
	}

	const float change = m_session->m_status_change;
	const Vec2  leaving_baseline{t_baseline.x, t_baseline.y - K_STATUS_RISE * change};
	const Vec2  arriving_baseline{t_baseline.x, t_baseline.y + K_STATUS_RISE * (1.0f - change)};
	const Color leaving_color  = faded(status, scaled_alpha(t_alpha, 1.0f - change));
	const Color arriving_color = faded(status, scaled_alpha(t_alpha, change));

	draw_text_truncated(t_draw_list, secondary, leaving_baseline, m_session->m_previous_status, t_room, leaving_color);
	draw_text_truncated(t_draw_list, secondary, arriving_baseline, m_session->m_status, t_room, arriving_color);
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

		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, avatar, account, behind, t_alpha);
	}

	const float x           = t_row.x + columns.account;
	const bool  second_line = logging || columns.show_avatar || account.note[0] != '\0';
	const float block       = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float block_y     = t_row.y + (t_row.h - block) * 0.5f;
	const float username_y  = second_line ? block_y + body.ascent : body.centered_baseline(t_row);
	const Vec2  details_baseline{x, block_y + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};

	const Vec2 username_baseline{x, username_y};
	draw_text_truncated(t_draw_list, body, username_baseline, account.username, columns.account_width, faded(g_theme.text, t_alpha));

	if (logging) {
		draw_login_status(t_draw_list, details_baseline, columns.account_width, t_alpha);
	} else if (columns.show_avatar) {
		const Color link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index} ? hovered(accent) : accent;
		account_badges::draw_subline(t_draw_list, secondary, details_baseline, columns.account_width, account, link, t_alpha);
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
		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, parts.avatar, account, fill, t_alpha);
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

	draw_text_truncated(t_draw_list, body, Vec2{names.x, username_y}, account.username, names.w, faded(g_theme.text, t_alpha));

	if (riot_line) {
		account_badges::draw_subline(t_draw_list, secondary, details_baseline, names.w, account, accent, t_alpha);
	} else if (account.note[0] != '\0') {
		draw_text_truncated(t_draw_list, secondary, details_baseline, account.note, names.w, faded(g_theme.text_dim, t_alpha));
	}

	if (shows_ranks()) {
		draw_card_standing(t_draw_list, t_layout, t_card, parts.standing, account, t_index, t_alpha);
	}

	draw_card_footer(t_draw_list, t_card, parts.footer, t_account, logging ? 1.0f : hover, t_alpha);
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
	const Color     tint      = with_alpha(g_theme.text, to_alpha(K_STANDING_TINT));

	t_draw_list->add_rounded_rect(t_area, rounded(K_STANDING_RADIUS), faded(tint, t_alpha));

	const float emblem_y = snapped_to_pixel(t_area.center().y - K_EMBLEM_SIZE.y * 0.5f);
	const Rect  emblem_box{t_area.x + K_STANDING_PADDING_X, emblem_y, K_EMBLEM_SIZE.x, K_EMBLEM_SIZE.y};
	const float text_x = emblem_box.right() + K_EMBLEM_GAP;
	const float block  = body.line_height() + K_ROW_LINE_GAP + secondary.line_height();
	const float top    = snapped_to_pixel(t_area.center().y - block * 0.5f);
	const Vec2  first_baseline{text_x, top + body.ascent};
	const Vec2  second_baseline{text_x, top + body.line_height() + K_ROW_LINE_GAP + secondary.ascent};
	const float room = std::max(0.0f, t_area.right() - K_STANDING_PADDING_X - text_x);

	const auto draw_emblem = [&](RankTier t_tier, float t_opacity) {
		const Texture* emblem = m_assets->texture(rank_emblem(t_tier));
		const Rect     fitted = contained(emblem_box, emblem->aspect());
		t_draw_list->add_image(fitted, emblem, faded(K_COLOR_IMAGE, scaled_alpha(t_alpha, t_opacity)));
	};

	const auto draw_lines = [&](std::string_view t_first, Color t_first_color, std::string_view t_second, Color t_second_color, float t_room) {
		draw_text_truncated(t_draw_list, body, first_baseline, t_first, t_room, faded(t_first_color, t_alpha));
		draw_text_truncated(t_draw_list, secondary, second_baseline, t_second, t_room, faded(t_second_color, t_alpha));
	};

	switch (state) {
		using enum Standing;

		case NO_RIOT_ID: {
			const bool  on_link = m_hovered == Hit{Target::ADD_RIOT_ID, t_index};
			const Color link    = on_link ? hovered(m_settings->accent) : m_settings->accent;
			const Rect  target  = riot_id_link_rect(t_layout, t_card, t_account);

			draw_emblem(RankTier::UNRANKED, K_BLANK_EMBLEM);
			draw_text_truncated(t_draw_list, body, first_baseline, "No Riot ID", room, faded(g_theme.text_dim, t_alpha));
			draw_text(t_draw_list, secondary, Vec2{target.x, second_baseline.y}, account_badges::K_ADD_RIOT_ID_LABEL, faded(link, t_alpha));
			break;
		}

		case NO_REGION: {
			draw_emblem(RankTier::UNRANKED, K_BLANK_EMBLEM);
			draw_lines("Rank unknown", g_theme.text_dim, "Pick a region to look it up", g_theme.text_faint, room);
			break;
		}

		case NOT_FOUND: {
			const Vec2 notice_at{text_x, snapped_to_pixel(t_area.center().y - secondary.line_height() * 0.5f)};

			draw_emblem(RankTier::UNRANKED, K_BLANK_EMBLEM);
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
			const std::string_view level = t_account.stats.level > 0 ? format_into(level_text, "Level {}", t_account.stats.level) : std::string_view{};

			draw_emblem(RankTier::UNRANKED, K_UNRANKED_EMBLEM);
			draw_lines("Unranked", g_theme.text_dim, level, g_theme.text_dim, room);
			break;
		}

		case RANKED: {
			char                   tier_text[32];
			char                   lp_text[32];
			char                   rate_text[16];
			char                   record_text[32];
			const std::string_view lp        = format_into(lp_text, "{} LP", rank.lp);
			const auto             percent   = rank.win_rate_percent();
			float                  text_room = room;

			draw_emblem(rank.tier, 1.0f);

			if (percent) {
				const std::string_view rate         = format_into(rate_text, "{}%", *percent);
				const std::string_view record       = account_badges::record_label(ranked_game(), rank, record_text);
				const float            right        = t_area.right() - K_STANDING_PADDING_X;
				const float            rate_width   = text_width(body, rate);
				const float            record_width = text_width(caption, record);
				const Vec2             rate_baseline{snapped_to_pixel(right - rate_width), first_baseline.y};
				const Vec2             record_baseline{snapped_to_pixel(right - record_width), top + body.line_height() + K_ROW_LINE_GAP + caption.ascent};

				draw_text(t_draw_list, body, rate_baseline, rate, faded(g_theme.text, t_alpha));
				draw_text(t_draw_list, caption, record_baseline, record, faded(g_theme.text_faint, t_alpha));
				text_room = std::max(0.0f, right - std::max(rate_width, record_width) - K_EMBLEM_GAP - text_x);
			}

			draw_lines(account_badges::tier_label(rank, tier_text), g_theme.text, lp, g_theme.text_dim, text_room);
			break;
		}
	}
}

auto LibraryView::draw_card_footer(DrawList* t_draw_list, Rect t_card, Rect t_footer, AccountRef t_account, float t_hover, u8 t_alpha) const -> void
{
	const Font&    secondary = m_fonts->secondary;
	const Account& account   = *m_library->account(t_account);
	const float    baseline  = secondary.centered_baseline(t_footer);

	if (shows_login(t_account)) {
		const std::string_view label  = login_button_label(t_account);
		const Rect             button = login_rect(t_card, label.empty() ? K_LOGIN_LABEL : label);
		draw_login_status(t_draw_list, Vec2{t_footer.x, baseline}, std::max(0.0f, button.x - K_CARD_FOOTER_GAP - t_footer.x), t_alpha);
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

	const float played_width = text_width(secondary, played);
	float       played_room  = t_footer.right() - x;

	const QueueRank flex      = account.stats.second_rank(ranked_game());
	const bool      has_flex  = shows_ranks() && account.stats.covers(ranked_game()) && !account.stats.unknown_riot_id && flex.tier != RankTier::UNRANKED;
	const u8        flex_fade = scaled_alpha(t_alpha, 1.0f - t_hover);

	if (has_flex && flex_fade > 0) {
		char                   tier_text[32];
		char                   flex_text[48];
		const std::string_view label      = format_into(flex_text, "{} {}", account_badges::tier_label(flex, tier_text), account_badges::second_queue_name(ranked_game()));
		const float            label_w    = text_width(secondary, label);
		const float            flex_width = K_FLEX_CREST_SIZE + K_FLEX_CREST_GAP + label_w;
		const float            flex_x     = snapped_to_pixel(t_footer.right() - flex_width);

		if (flex_x - K_CARD_FOOTER_GAP >= x + played_width) {
			const float crest_y = snapped_to_pixel(t_footer.center().y - K_FLEX_CREST_SIZE * 0.5f);
			const Rect  crest{flex_x, crest_y, K_FLEX_CREST_SIZE, K_FLEX_CREST_SIZE};
			const Vec2  label_baseline{crest.right() + K_FLEX_CREST_GAP, baseline};

			t_draw_list->add_image(crest, m_assets->texture(rank_crest(flex.tier)), faded(K_COLOR_IMAGE, flex_fade));
			draw_text(t_draw_list, secondary, label_baseline, label, faded(g_theme.text_faint, flex_fade));
			played_room = flex_x - K_CARD_FOOTER_GAP - x;
		}
	}

	draw_text_truncated(t_draw_list, secondary, Vec2{x, baseline}, played, std::max(0.0f, played_room), faded(played_color, t_alpha));
}

auto LibraryView::draw_login_state(DrawList* t_draw_list, Rect t_row, AccountRef t_account, u32 t_index, u8 t_alpha) const -> void
{
	const Font&      secondary = m_fonts->secondary;
	const Color      accent    = m_settings->accent;
	const bool       finished  = m_session->is_finished();
	const LoginStage stage     = m_session->stage();
	const bool       succeeded = finished && stage == LoginStage::SUCCESS;
	const Color      outcome   = succeeded ? g_theme.success : g_theme.error;
	const Color      fill      = finished ? mix(accent, outcome, m_session->m_outcome) : accent;

	const float progress    = std::clamp(m_session->m_progress, 0.0f, 1.0f);
	const float track_y     = t_row.bottom() - K_PROGRESS_BOTTOM - K_PROGRESS_HEIGHT;
	const float track_width = t_row.w - K_PROGRESS_INSET * 2.0f;
	const Rect  track{t_row.x + K_PROGRESS_INSET, track_y, track_width, K_PROGRESS_HEIGHT};
	const Rect  bar{track.x, track.y, track.w * progress, track.h};

	t_draw_list->add_rounded_rect(track, rounded(track.h * 0.5f), faded(g_theme.control, t_alpha));
	if (bar.w > 0.5f) {
		t_draw_list->add_rounded_rect(bar, rounded(bar.h * 0.5f), faded(fill, t_alpha));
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

auto LibraryView::draw_form(DrawList* t_draw_list, const Layout& t_layout, const VisibleAccounts& t_accounts, Rect t_card, u8 t_alpha) -> void
{
	if (t_card.h <= 0.5f) return;

	const Font&      body    = m_fonts->body;
	const Font&      caption = m_fonts->caption;
	const FormLayout form    = form_layout(t_card);
	const u8         content = scaled_alpha(t_alpha, m_form_amount);
	const bool       live    = m_form_open && m_form_amount > 0.5f;

	t_draw_list->add_bordered_rect(t_card, rounded(K_FORM_RADIUS), faded(g_theme.popup, t_alpha), faded(g_theme.control_hover, t_alpha), 1.0f);

	if (m_form.m_account && m_form_amount < 1.0f) {
		if (const std::optional<u32> row = form_row(t_accounts)) {
			const Rect top{t_card.x, t_card.y, t_card.w, t_layout.slot_size.y};
			const u8   fading = scaled_alpha(t_alpha, 1.0f - m_form_amount);
			draw_row(t_draw_list, t_layout, top, *m_form.m_account, *row, true, fading);
		}
	}

	t_draw_list->push_clip(t_card);

	const float            icon_y = snapped_to_pixel(form.title.center().y - K_FORM_ICON_SIZE * 0.5f);
	const Rect             icon{form.title.x, icon_y, K_FORM_ICON_SIZE, K_FORM_ICON_SIZE};
	const Asset            icon_image = m_form.m_account ? Asset::ICON_EDIT : Asset::ICON_ADD;
	const std::string_view heading    = m_form.m_account ? std::string_view{m_library->account(*m_form.m_account)->username} : std::string_view{"New account"};
	const float            hint_width = text_width(caption, K_ESCAPE_HINT);
	const float            heading_x  = icon.right() + K_FORM_ICON_GAP;
	const float            room       = std::max(0.0f, form.title.right() - hint_width - K_TITLE_GAP - heading_x);
	const Vec2             heading_baseline{heading_x, body.centered_baseline(form.title)};
	const Vec2             hint_baseline{form.title.right() - hint_width, caption.centered_baseline(form.title)};

	t_draw_list->add_image(icon, m_assets->texture(icon_image), faded(g_theme.text_dim, content));
	draw_text_truncated(t_draw_list, body, heading_baseline, heading, room, faded(g_theme.text, content));
	draw_text(t_draw_list, caption, hint_baseline, K_ESCAPE_HINT, faded(g_theme.text_faint, content));

	draw_form_fields(t_draw_list, form, live, content);
	draw_form_region(t_draw_list, form, live, content);

	if (form.has_games) {
		draw_form_games(t_draw_list, form, live, content);
	}

	const Color accent         = m_settings->accent;
	const bool  cancel_hovered = live && form.cancel.contains(m_mouse);
	const bool  save_hovered   = live && form.save.contains(m_mouse);

	controls::draw_button(t_draw_list, body, form.cancel, "Cancel", controls::ButtonStyle::GHOST, accent, true, cancel_hovered, content);
	controls::draw_button(t_draw_list, body, form.save, "Save", controls::ButtonStyle::ACCENT, accent, true, save_hovered, content);

	t_draw_list->pop_clip();
}

auto LibraryView::draw_form_fields(DrawList* t_draw_list, const FormLayout& t_form, bool t_live, u8 t_alpha) -> void
{
	const Font& body         = m_fonts->body;
	const Font& secondary    = m_fonts->secondary;
	const Color accent       = m_settings->accent;
	const Color active_label = mix(g_theme.text_dim, accent, K_ACTIVE_LABEL_TINT);

	for (const EditField field : K_FIELD_ORDER) {
		TextInput* input    = &m_form.m_fields[field];
		const Rect box      = t_form.fields[field];
		const Rect label    = t_form.labels[field];
		const bool focused  = input->m_focused;
		const bool required = AccountForm::is_required(field);
		const auto problem  = m_form.field_problem(field);
		const bool missing  = problem.has_value();
		const bool hovered  = t_live && !focused && box.contains(m_mouse);

		Color label_color = g_theme.text_dim;
		Color border      = g_theme.separator;
		if (missing) {
			label_color = g_theme.error;
			border      = g_theme.error;
		} else if (focused) {
			label_color = active_label;
			border      = accent;
		} else if (hovered) {
			border = g_theme.border;
		}

		if (required) {
			const Vec2 label_baseline{label.x, label.y + secondary.ascent};
			draw_text(t_draw_list, secondary, label_baseline, K_FIELD_LABELS[field], faded(label_color, t_alpha));
		} else {
			draw_optional_label(t_draw_list, secondary, label, K_FIELD_LABELS[field], label_color, t_alpha);
		}

		const auto notice = [&](controls::NoticeKind t_kind, std::string_view t_text, Color t_color) {
			const float width = controls::notice_width(secondary, t_text);
			const Vec2  notice_at{label.right() - width, label.y};
			controls::draw_notice(t_draw_list, secondary, notice_at, t_kind, t_text, faded(t_color, t_alpha));
		};

		if (missing) {
			notice(controls::NoticeKind::ALERT, *problem, g_theme.error);
		} else if (field == EditField::PASSWORD && focused && os::is_caps_lock_on()) {
			notice(controls::NoticeKind::CAPS_LOCK, "Caps Lock is on", controls::caution_color());
		}

		draw_input_box(t_draw_list, box, border, focused && !missing, accent, t_alpha);
		input->draw(t_draw_list, body, field_text_rect(t_form, field), faded(g_theme.text, t_alpha), faded(accent, t_alpha));
	}

	const bool  shown_password = !m_form.m_fields[EditField::PASSWORD].m_masked;
	const bool  reveal_hovered = t_live && t_form.reveal.contains(m_mouse);
	const Color eye            = reveal_hovered ? g_theme.text : g_theme.text_dim;
	controls::draw_eye(t_draw_list, m_assets, t_form.reveal, shown_password, faded(eye, t_alpha));
}

auto LibraryView::draw_form_region(DrawList* t_draw_list, const FormLayout& t_form, bool t_live, u8 t_alpha) const -> void
{
	const Font& body      = m_fonts->body;
	const Font& secondary = m_fonts->secondary;
	const Color accent    = m_settings->accent;
	const Rect  region    = t_form.region;
	const bool  open      = m_region_list.m_open;
	const bool  hovered   = t_live && region.contains(m_mouse);
	const u32   choice    = region_index(m_form.m_region);

	draw_optional_label(t_draw_list, secondary, t_form.region_label, "Region", g_theme.text_dim, t_alpha);

	Color border = g_theme.separator;
	if (open) {
		border = accent;
	} else if (hovered) {
		border = g_theme.border;
	}

	const float chevron_x = region.right() - K_CHEVRON_MARGIN - K_CHEVRON_SIZE.x;
	const float chevron_y = region.center().y - K_CHEVRON_SIZE.y * 0.5f;
	const Rect  chevron{chevron_x, chevron_y, K_CHEVRON_SIZE.x, K_CHEVRON_SIZE.y};
	const float value_x    = region.x + K_INPUT_PADDING_X;
	const float value_room = chevron.x - K_INPUT_PADDING_X - value_x;
	const Vec2  value_baseline{value_x, body.centered_baseline(region)};
	const Color value_color   = choice == 0 ? g_theme.text_faint : g_theme.text;
	const Color chevron_color = open || hovered ? g_theme.text : g_theme.text_dim;

	draw_input_box(t_draw_list, region, border, open, accent, t_alpha);
	draw_text_truncated(t_draw_list, body, value_baseline, K_REGION_OPTIONS[choice].label, value_room, faded(value_color, t_alpha));
	controls::draw_chevron(t_draw_list, chevron, open, faded(chevron_color, t_alpha));
}

auto LibraryView::draw_form_games(DrawList* t_draw_list, const FormLayout& t_form, bool t_live, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const Color accent    = m_settings->accent;
	const Rect  label     = t_form.show_in_label;
	const Vec2  label_baseline{label.x, label.y + secondary.ascent};

	draw_text(t_draw_list, secondary, label_baseline, "Show in", faded(g_theme.text_dim, t_alpha));

	for (const u32 game_index : std::views::iota(0u, m_library->game_count)) {
		const Game& game     = m_library->games[game_index];
		const Rect  chip     = t_form.games[game_index];
		const bool  selected = (m_form.m_visible_mask & (1u << game_index)) != 0;
		const bool  hovered  = t_live && chip.contains(m_mouse);

		Color border = selected ? mix(g_theme.border, accent, K_SHOWN_BORDER_TINT) : g_theme.separator;
		if (!selected && hovered) {
			border = g_theme.border;
		}

		const Color fill       = selected ? mix(g_theme.field, accent, K_SHOWN_CHIP_TINT) : g_theme.field;
		const Color title      = selected || hovered ? g_theme.text : g_theme.text_dim;
		const u8    icon_alpha = selected ? t_alpha : static_cast<u8>(t_alpha * K_HIDDEN_ICON_ALPHA / 255);
		const float icon_y     = snapped_to_pixel(chip.center().y - K_GAME_CHIP_ICON * 0.5f);
		const Rect  icon{chip.x + K_CHIP_PADDING_X, icon_y, K_GAME_CHIP_ICON, K_GAME_CHIP_ICON};
		const Vec2  title_baseline{icon.right() + K_GAME_CHIP_ICON_GAP, secondary.centered_baseline(chip)};

		t_draw_list->add_bordered_rect(chip, rounded(K_CHIP_RADIUS), faded(fill, t_alpha), faded(border, t_alpha), 1.0f);

		if (game.icon != nullptr) {
			t_draw_list->add_image(icon, game.icon, faded(K_COLOR_IMAGE, icon_alpha), rounded(K_GAME_CHIP_ICON_RADIUS));
		} else {
			t_draw_list->add_rounded_rect(icon, rounded(K_GAME_CHIP_ICON_RADIUS), faded(game.accent, icon_alpha));
		}

		draw_text(t_draw_list, secondary, title_baseline, game.short_title, faded(title, t_alpha));
	}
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

	if (accounts.count == 0 && !form_shown()) {
		if (m_filter.value().empty()) {
			draw_message(t_draw_list, layout, K_EMPTY_TITLE, "", header);
		} else {
			draw_message(t_draw_list, layout, K_NO_MATCHES_TITLE, K_NO_MATCHES_HINT, header);
		}

		return;
	}

	if (!shows_cards()) {
		draw_labels(t_draw_list, layout, header);
	}

	const std::optional<u32> edited = form_row(accounts);
	const RowSet&            raised = m_list.m_drag.lifted ? m_list.m_drag.rows : m_list.m_raised;

	t_draw_list->push_clip(layout.rows_area);

	for (const u32 row : std::views::iota(0u, accounts.count)) {
		if (row == edited || raised[row]) continue;

		const float entrance = row_entrance(row);
		const Vec2  rise{0.0f, snapped_to_pixel((1.0f - entrance) * K_ROW_RISE)};
		const Rect  rect = row_rect(layout, accounts, row).moved(rise);
		if (entrance <= 0.0f || !rect.overlaps_vertically(layout.rows_area)) continue;

		draw_slot(t_draw_list, layout, rect, accounts.refs[row], row, false, scaled_alpha(t_alpha, entrance));
	}

	if (form_shown()) {
		draw_form(t_draw_list, layout, accounts, form_card(layout, accounts), t_alpha);
	}

	// Lifted rows go on top, with all their shadows first so none falls across another lifted row.
	const auto  raised_rect = [&](u32 t_row) { return m_list.m_drag.lifted ? dragged_rect(layout, t_row) : row_rect(layout, accounts, t_row); };
	const float shadow      = m_list.m_lift * t_alpha / 255.0f;
	const float growth      = m_list.lifted_scale();
	const float radius      = shows_cards() ? K_CARD_RADIUS : K_ROW_RADIUS;

	if (m_list.m_lift > 0.0f) {
		for (const u32 row : std::views::iota(0u, accounts.count)) {
			if (!raised[row] || row == edited) continue;

			const Rect rect = raised_rect(row);
			controls::draw_popup_shadow(t_draw_list, rect.centered(rect.w * growth, rect.h * growth), radius, shadow);
		}
	}

	for (const u32 row : std::views::iota(0u, accounts.count)) {
		if (!raised[row] || row == edited) continue;

		const Rect rect = raised_rect(row);

		t_draw_list->push_scale(rect.center(), growth);
		draw_slot(t_draw_list, layout, rect, accounts.refs[row], row, true, t_alpha);
		t_draw_list->pop_scale();
	}

	t_draw_list->pop_clip();

	const ScrollGeometry geometry = scroll_geometry(layout, accounts);
	m_scroll.draw_edge_fade(t_draw_list, layout.rows_area, geometry, faded(g_theme.window, t_alpha));
	m_scroll.draw(t_draw_list, geometry, m_mouse, t_alpha);

	if (m_list.m_selection.box_shown()) {
		const Rect box = m_list.m_selection.box_rect(first_row_y(layout));

		t_draw_list->push_clip(marquee_area(layout));
		controls::draw_marquee(t_draw_list, box, m_settings->accent, t_alpha);
		t_draw_list->pop_clip();
	}

	m_region_list.draw(t_draw_list, m_mouse);
}
