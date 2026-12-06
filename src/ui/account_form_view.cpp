#include "ui/account_form_view.h"

#include <algorithm>
#include <bit>
#include <cmath>
#include <ranges>
#include <span>

#include "core/regions.h"
#include "core/settings.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "os/input.h"
#include "ui/account_badges.h"
#include "ui/controls.h"
#include "ui/text.h"
#include "ui/theme.h"

namespace {
constexpr float K_IDENTITY_AVATAR_SIZE   = 48.0f;
constexpr float K_IDENTITY_GAP           = 14.0f;
constexpr float K_IDENTITY_LINE_GAP      = 3.0f;
constexpr float K_IDENTITY_BOTTOM_GAP    = 20.0f;
constexpr float K_IDENTITY_CREST_SIZE    = 18.0f;
constexpr float K_IDENTITY_CREST_GAP     = 6.0f;
constexpr float K_UNRANKED_CREST_OPACITY = 0.55f;
constexpr float K_CLOSE_SIZE             = 28.0f;
constexpr float K_CLOSE_OUTSET           = 6.0f;
constexpr float K_CLOSE_ICON_SIZE        = 11.0f;
constexpr float K_CLOSE_RADIUS           = 8.0f;

constexpr float K_SECTION_GAP     = 16.0f;
constexpr float K_LABEL_GAP       = 6.0f;
constexpr float K_HINT_GAP        = 6.0f;
constexpr u32   K_HINT_MAX_LINES  = 2;
constexpr float K_GROUP_TITLE_GAP = 8.0f;
constexpr float K_STACK_GAP       = 10.0f;
constexpr float K_COLUMN_GAP      = 12.0f;

constexpr float K_INPUT_MIN_HEIGHT   = 36.0f;
constexpr float K_INPUT_TEXT_ROOM    = 16.0f;
constexpr float K_INPUT_RADIUS       = 9.0f;
constexpr float K_INPUT_PADDING_X    = 12.0f;
constexpr float K_INPUT_FOCUS_BORDER = 1.5f;
constexpr float K_FOCUS_GLOW_BLUR    = 8.0f;
constexpr u8    K_FOCUS_GLOW_ALPHA   = 60;
constexpr float K_HOVER_BORDER_TINT  = 0.35f;
constexpr float K_ACTIVE_LABEL_TINT  = 0.6f;
constexpr float K_SEGMENT_FOCUS_WASH = 0.07f;
constexpr float K_SEGMENT_ERROR_WASH = 0.08f;
constexpr float K_REGION_RAISE       = 0.45f;
constexpr float K_SHARP_CORNER       = 0.0f;
constexpr float K_HASH_WIDTH         = 20.0f;
constexpr float K_TAG_WIDTH          = 78.0f;
constexpr float K_NAME_MAX_WIDTH     = 220.0f;
constexpr float K_REGION_MIN_WIDTH   = 86.0f;
constexpr Vec2  K_CHEVRON_SIZE{9.0f, 5.0f};
constexpr float K_CHEVRON_MARGIN = 12.0f;
constexpr float K_CHEVRON_GAP    = 8.0f;
constexpr float K_REVEAL_SIZE    = 24.0f;
constexpr float K_REVEAL_MARGIN  = 7.0f;

constexpr float K_TILE_GAP                = 8.0f;
constexpr float K_TILE_RADIUS             = 12.0f;
constexpr float K_TILE_PADDING_TOP        = 12.0f;
constexpr float K_TILE_PADDING_BOTTOM     = 10.0f;
constexpr float K_TILE_PADDING_X          = 6.0f;
constexpr float K_TILE_ICON_SIZE          = 36.0f;
constexpr float K_TILE_ICON_RADIUS        = 9.0f;
constexpr float K_TILE_LABEL_GAP          = 8.0f;
constexpr float K_TILE_SHADOW_BLUR        = 2.0f;
constexpr float K_TILE_SHADOW_DROP        = 1.0f;
constexpr float K_TILE_SHADOW_OPACITY     = 0.25f;
constexpr u8    K_TILE_HIGHLIGHT_ALPHA    = 13;
constexpr float K_TILE_HOVER_FILL_OPACITY = 0.04f;
constexpr float K_MUTED_ICON_OPACITY      = 0.4f;
constexpr float K_MUTED_ICON_HOVER        = 0.7f;

constexpr float K_BUTTON_MIN_HEIGHT = 32.0f;
constexpr float K_BUTTON_TEXT_ROOM  = 10.0f;
constexpr float K_BUTTON_MIN_WIDTH  = 84.0f;
constexpr float K_BUTTON_PADDING_X  = 16.0f;
constexpr float K_BUTTON_GAP        = 8.0f;
constexpr float K_REMOVE_PADDING_X  = 8.0f;
constexpr float K_REMOVE_RADIUS     = 8.0f;
constexpr float K_REMOVE_HOVER_TINT = 0.12f;

constexpr std::string_view K_NEW_ACCOUNT_TITLE  = "New account";
constexpr std::string_view K_ADD_RIOT_ID_HINT   = "Add a Riot ID to see the icon and rank";
constexpr std::string_view K_NO_REGION_HINT     = "Pick a region to look up the rank";
constexpr std::string_view K_LOOKING_UP_HINT    = "Looking up the rank…";
constexpr std::string_view K_RIOT_ID_HINT       = "Shown everywhere as the account's name.";
constexpr std::string_view K_HASH               = "#";
constexpr std::string_view K_REGION_PLACEHOLDER = "Region";
constexpr std::string_view K_SIGN_IN_TITLE      = "SIGN IN";
constexpr std::string_view K_SHOW_IN_LABEL      = "Show in";
constexpr std::string_view K_CAPS_LOCK_NOTICE   = "Caps Lock is on";
constexpr std::string_view K_REMOVE_LABEL       = "Delete";
constexpr std::string_view K_CANCEL_LABEL       = "Cancel";
constexpr std::string_view K_SAVE_LABEL         = "Save";
constexpr std::string_view K_ADD_LABEL          = "Add";

constexpr EnumArray<EditField, std::string_view> K_FIELD_LABELS{{"Note", "Username", "Password", "Riot ID", "Tag"}};
constexpr EditField                              K_PLAIN_FIELDS[]{EditField::USERNAME, EditField::PASSWORD, EditField::NOTE};
constexpr Color                                  K_COLOR_IMAGE{255, 255, 255, 255};

[[nodiscard]] auto scaled_alpha(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * t_amount);
}

[[nodiscard]] auto save_label(const AccountForm& t_form) -> std::string_view
{
	return t_form.m_account ? K_SAVE_LABEL : K_ADD_LABEL;
}

[[nodiscard]] auto tile_title(const Game& t_game) -> std::string_view
{
	return t_game.short_title.empty() ? std::string_view{t_game.title} : std::string_view{t_game.short_title};
}

[[nodiscard]] auto chevron_in(Rect t_box) -> Rect
{
	const float x = t_box.right() - K_CHEVRON_MARGIN - K_CHEVRON_SIZE.x;
	const float y = t_box.center().y - K_CHEVRON_SIZE.y * 0.5f;

	return Rect{x, y, K_CHEVRON_SIZE.x, K_CHEVRON_SIZE.y};
}

auto draw_input_box(DrawList* t_draw_list, Rect t_rect, Color t_border, bool t_glows, Color t_accent, u8 t_alpha) -> void
{
	if (t_glows) {
		const Color glow = with_alpha(t_accent, static_cast<u8>(K_FOCUS_GLOW_ALPHA * t_alpha / 255));
		t_draw_list->add_shadow(t_rect, K_INPUT_RADIUS, K_FOCUS_GLOW_BLUR, glow);
	}

	const float border_width = t_glows ? K_INPUT_FOCUS_BORDER : 1.0f;
	t_draw_list->add_bordered_rect(t_rect, rounded(K_INPUT_RADIUS), faded(g_theme.field, t_alpha), faded(t_border, t_alpha), border_width);
}

auto draw_raised_tile(DrawList* t_draw_list, Rect t_tile, Color t_fill, u8 t_alpha) -> void
{
	const CornerRadii radii = rounded(K_TILE_RADIUS);
	const Rect        shadow{t_tile.x, t_tile.y + K_TILE_SHADOW_DROP, t_tile.w, t_tile.h};
	const Rect        highlight{t_tile.x + K_TILE_RADIUS, t_tile.y + 1.0f, std::max(0.0f, t_tile.w - K_TILE_RADIUS * 2.0f), 1.0f};

	t_draw_list->add_shadow(shadow, K_TILE_RADIUS, K_TILE_SHADOW_BLUR, faded(with_alpha(g_theme.shadow, to_alpha(K_TILE_SHADOW_OPACITY)), t_alpha));
	t_draw_list->add_rounded_rect(t_tile, radii, faded(t_fill, t_alpha));
	t_draw_list->add_rect(highlight, faded(Color{255, 255, 255, K_TILE_HIGHLIGHT_ALPHA}, t_alpha));
	t_draw_list->add_rounded_outline(t_tile, radii, 1.0f, faded(g_theme.separator, t_alpha));
}
}

AccountFormView::AccountFormView(const Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets)
	: m_library(t_library)
	, m_settings(t_settings)
	, m_fonts(t_fonts)
	, m_assets(t_assets)
{
}

auto AccountFormView::input_height() const -> float
{
	return std::max(K_INPUT_MIN_HEIGHT, m_fonts->body.line_height() + K_INPUT_TEXT_ROOM);
}

auto AccountFormView::region_width() const -> float
{
	float widest = text_width(m_fonts->body, K_REGION_PLACEHOLDER);

	for (const RegionOption& option : K_REGION_OPTIONS) {
		widest = std::max(widest, text_width(m_fonts->body, option.code));
	}

	return std::max(K_REGION_MIN_WIDTH, std::ceil(K_INPUT_PADDING_X + widest + K_CHEVRON_GAP + K_CHEVRON_SIZE.x + K_CHEVRON_MARGIN));
}

auto AccountFormView::tile_min_width() const -> float
{
	float widest = 0.0f;

	for (const Game& game : std::span{m_library->games, m_library->game_count}) {
		widest = std::max(widest, text_width(m_fonts->caption, tile_title(game)));
	}

	return std::ceil(K_TILE_PADDING_X * 2.0f + std::max(K_TILE_ICON_SIZE, widest));
}

auto AccountFormView::tile_height() const -> float
{
	return std::ceil(K_TILE_PADDING_TOP + K_TILE_ICON_SIZE + K_TILE_LABEL_GAP + m_fonts->caption.line_height() + K_TILE_PADDING_BOTTOM);
}

auto AccountFormView::layout(Rect t_area, FormShape t_shape, bool t_riot_id_shown) const -> FormLayout
{
	const Font& secondary    = m_fonts->secondary;
	const Font& caption      = m_fonts->caption;
	const bool  sheet        = t_shape == FormShape::SHEET;
	const float label_height = secondary.line_height();
	const float box_height   = input_height();

	FormLayout form{};
	form.avatar = Rect{t_area.x, t_area.y, K_IDENTITY_AVATAR_SIZE, K_IDENTITY_AVATAR_SIZE};

	if (sheet) {
		form.close = Rect{t_area.right() + K_CLOSE_OUTSET - K_CLOSE_SIZE, t_area.y - K_CLOSE_OUTSET, K_CLOSE_SIZE, K_CLOSE_SIZE};
	}

	const float identity_x     = form.avatar.right() + K_IDENTITY_GAP;
	const float identity_right = sheet ? form.close.x - K_IDENTITY_GAP : t_area.right();
	form.identity              = Rect{identity_x, t_area.y, std::max(0.0f, identity_right - identity_x), K_IDENTITY_AVATAR_SIZE};

	float y = form.avatar.bottom() + K_IDENTITY_BOTTOM_GAP;

	const auto place = [&](EditField t_field, float t_x, float t_width) {
		form.labels[t_field] = Rect{t_x, y, t_width, label_height};
		form.fields[t_field] = Rect{t_x, y + label_height + K_LABEL_GAP, t_width, box_height};
	};

	if (t_riot_id_shown) {
		place(EditField::RIOT_ID, t_area.x, t_area.w);

		const float region_w   = region_width();
		const float name_width = std::min(K_NAME_MAX_WIDTH, form.fields[EditField::RIOT_ID].w - region_w - K_HASH_WIDTH - K_TAG_WIDTH);
		const Rect  box{t_area.x, form.fields[EditField::RIOT_ID].y, name_width + K_HASH_WIDTH + K_TAG_WIDTH + region_w, box_height};

		form.riot_id_box                  = box;
		form.region                       = Rect{box.right() - region_w, box.y, region_w, box_height};
		form.fields[EditField::RIOT_TAG]  = Rect{form.region.x - K_TAG_WIDTH, box.y, K_TAG_WIDTH, box_height};
		form.hash                         = Rect{form.fields[EditField::RIOT_TAG].x - K_HASH_WIDTH, box.y, K_HASH_WIDTH, box_height};
		form.fields[EditField::RIOT_ID]   = Rect{box.x, box.y, form.hash.x - box.x, box_height};
		form.labels[EditField::RIOT_ID].w = box.w;
		form.labels[EditField::RIOT_TAG]  = form.labels[EditField::RIOT_ID];
		y                                 = box.bottom();

		if (sheet) {
			std::string_view hint_lines[K_HINT_MAX_LINES];
			const u32        line_count = wrap_text(caption, K_RIOT_ID_HINT, t_area.w, hint_lines);

			form.hint = Rect{t_area.x, y + K_HINT_GAP, t_area.w, caption.line_height() * static_cast<float>(line_count)};
			y         = form.hint.bottom();
		}

		y += K_SECTION_GAP;
	}

	if (sheet) {
		form.sign_in_title = Rect{t_area.x, y, t_area.w, caption.line_height()};
		y                  = form.sign_in_title.bottom() + K_GROUP_TITLE_GAP;

		place(EditField::USERNAME, t_area.x, t_area.w);
		y = form.fields[EditField::USERNAME].bottom() + K_STACK_GAP;
		place(EditField::PASSWORD, t_area.x, t_area.w);
	} else {
		const float column = std::floor((t_area.w - K_COLUMN_GAP) * 0.5f);

		place(EditField::USERNAME, t_area.x, column);
		place(EditField::PASSWORD, t_area.right() - column, column);
	}

	y = form.fields[EditField::PASSWORD].bottom() + K_SECTION_GAP;
	place(EditField::NOTE, t_area.x, t_area.w);
	y = form.fields[EditField::NOTE].bottom();

	const Rect password = form.fields[EditField::PASSWORD];
	form.reveal         = Rect{password.right() - K_REVEAL_MARGIN - K_REVEAL_SIZE, snapped_to_pixel(password.center().y - K_REVEAL_SIZE * 0.5f), K_REVEAL_SIZE, K_REVEAL_SIZE};

	form.has_games = m_library->game_count > 1;

	if (form.has_games) {
		y += K_SECTION_GAP;
		form.show_in_label = Rect{t_area.x, y, t_area.w, label_height};

		const u32   count   = m_library->game_count;
		const u32   fitting = std::max(1u, static_cast<u32>((t_area.w + K_TILE_GAP) / (tile_min_width() + K_TILE_GAP)));
		const u32   columns = std::min(count, fitting);
		const float width   = std::floor((t_area.w - K_TILE_GAP * static_cast<float>(columns - 1)) / static_cast<float>(columns));
		const float height  = tile_height();
		const float top     = form.show_in_label.bottom() + K_LABEL_GAP;

		for (const u32 game : std::views::iota(0u, count)) {
			const auto column = static_cast<float>(game % columns);
			const auto line   = static_cast<float>(game / columns);
			form.games[game]  = Rect{t_area.x + column * (width + K_TILE_GAP), top + line * (height + K_TILE_GAP), width, height};
		}

		y = form.games[count - 1].bottom();
	}

	form.bottom = y;

	return form;
}

auto AccountFormView::buttons(const AccountForm& t_form, Rect t_footer, float t_inset) const -> FormButtons
{
	const Font& body   = m_fonts->body;
	const float height = std::max(K_BUTTON_MIN_HEIGHT, body.line_height() + K_BUTTON_TEXT_ROOM);
	const float y      = snapped_to_pixel(t_footer.center().y - height * 0.5f);
	const auto  width  = [&](std::string_view t_label) { return std::max(K_BUTTON_MIN_WIDTH, std::ceil(text_width(body, t_label)) + K_BUTTON_PADDING_X * 2.0f); };

	const float save_width   = width(save_label(t_form));
	const float cancel_width = width(K_CANCEL_LABEL);

	FormButtons buttons{};
	buttons.save   = Rect{t_footer.right() - t_inset - save_width, y, save_width, height};
	buttons.cancel = Rect{buttons.save.x - K_BUTTON_GAP - cancel_width, y, cancel_width, height};

	if (t_form.m_account) {
		const float remove_width = std::ceil(text_width(body, K_REMOVE_LABEL)) + K_REMOVE_PADDING_X * 2.0f;
		buttons.remove           = Rect{t_footer.x + t_inset - K_REMOVE_PADDING_X, y, remove_width, height};
	}

	return buttons;
}

auto AccountFormView::field_text_rect(const FormLayout& t_layout, EditField t_field) const -> Rect
{
	const Rect field = t_layout.fields[t_field];

	switch (t_field) {
		using enum EditField;

		case PASSWORD: {
			const float x = field.x + K_INPUT_PADDING_X;
			return Rect{x, field.y, std::max(0.0f, t_layout.reveal.x - x), field.h};
		}

		case RIOT_ID: {
			return Rect{field.x + K_INPUT_PADDING_X, field.y, std::max(0.0f, field.w - K_INPUT_PADDING_X), field.h};
		}

		case RIOT_TAG: {
			return Rect{field.x, field.y, std::max(0.0f, field.w - K_INPUT_PADDING_X), field.h};
		}

		case NOTE:
		case USERNAME:
		case COUNT: {
			break;
		}
	}

	return field.inset(K_INPUT_PADDING_X, 0.0f);
}

auto AccountFormView::hit(const FormLayout& t_layout, const FormButtons& t_buttons, Vec2 t_point) const -> FormHit
{
	if (t_layout.close.contains(t_point)) return FormHit{FormPart::CLOSE};
	if (t_layout.reveal.contains(t_point)) return FormHit{FormPart::REVEAL};
	if (t_layout.region.contains(t_point)) return FormHit{FormPart::REGION};
	if (t_layout.hash.contains(t_point)) return FormHit{.part = FormPart::FIELD, .field = EditField::RIOT_TAG};

	for (const EditField field : each<EditField>()) {
		if (t_layout.fields[field].contains(t_point)) return FormHit{.part = FormPart::FIELD, .field = field};
	}

	if (t_layout.has_games) {
		for (const u32 game : std::views::iota(0u, m_library->game_count)) {
			if (t_layout.games[game].contains(t_point)) return FormHit{.part = FormPart::GAME, .game = game};
		}
	}

	if (t_buttons.remove.contains(t_point)) return FormHit{FormPart::REMOVE};
	if (t_buttons.cancel.contains(t_point)) return FormHit{FormPart::CANCEL};
	if (t_buttons.save.contains(t_point)) return FormHit{FormPart::SAVE};

	return FormHit{};
}

auto AccountFormView::can_save(const AccountForm& t_form) const -> bool
{
	return t_form.has_changes(*m_library) && !t_form.region_problem();
}

auto AccountFormView::cursor(const AccountForm& t_form, FormHit t_hit) const -> CursorKind
{
	switch (t_hit.part) {
		using enum FormPart;

		case FIELD: {
			return CursorKind::I_BEAM;
		}

		case GAME: {
			return t_form.is_only_game(t_hit.game) ? CursorKind::ARROW : CursorKind::HAND;
		}

		case SAVE: {
			return can_save(t_form) ? CursorKind::HAND : CursorKind::ARROW;
		}

		case CLOSE:
		case REVEAL:
		case REGION:
		case REMOVE:
		case CANCEL: {
			return CursorKind::HAND;
		}

		case NONE: {
			break;
		}
	}

	return CursorKind::ARROW;
}

auto AccountFormView::box_look(bool t_problem, bool t_active, bool t_hovered) const -> AccountFormView::BoxLook
{
	if (t_problem) return BoxLook{g_theme.error, g_theme.error, false};
	if (t_active) return BoxLook{mix(g_theme.text_dim, m_settings->accent, K_ACTIVE_LABEL_TINT), m_settings->accent, true};

	return BoxLook{g_theme.text_dim, t_hovered ? mix(g_theme.border, g_theme.text_dim, K_HOVER_BORDER_TINT) : g_theme.border, false};
}

auto AccountFormView::draw(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, const Game& t_game, Vec2 t_mouse, bool t_region_open, u8 t_alpha) const -> void
{
	const Font& caption = m_fonts->caption;
	const bool  live    = !t_region_open;

	draw_identity(t_draw_list, *t_form, t_layout, t_game, t_mouse, t_alpha);
	if (t_layout.riot_id_box.w > 0.0f) {
		draw_riot_id(t_draw_list, t_form, t_layout, t_mouse, t_region_open, t_alpha);
	}

	if (t_layout.hint.h > 0.0f) {
		const Vec2 hint_baseline{t_layout.hint.x, t_layout.hint.y + caption.ascent};
		draw_wrapped_text(t_draw_list, caption, hint_baseline, t_layout.hint.w, K_RIOT_ID_HINT, faded(g_theme.text_faint, t_alpha), K_HINT_MAX_LINES);
	}

	if (t_layout.sign_in_title.h > 0.0f) {
		const Vec2 title_baseline{t_layout.sign_in_title.x, t_layout.sign_in_title.y + caption.ascent};
		draw_text(t_draw_list, caption, title_baseline, K_SIGN_IN_TITLE, faded(g_theme.text_faint, t_alpha));
	}

	for (const EditField field : K_PLAIN_FIELDS) {
		draw_field(t_draw_list, t_form, t_layout, field, t_mouse, live, t_alpha);
	}

	const bool  shown_password = !t_form->m_fields[EditField::PASSWORD].m_masked;
	const Color eye            = live && t_layout.reveal.contains(t_mouse) ? g_theme.text : g_theme.text_dim;
	controls::draw_eye(t_draw_list, m_assets, t_layout.reveal, shown_password, faded(eye, t_alpha));

	if (t_layout.has_games) {
		draw_games(t_draw_list, *t_form, t_layout, t_mouse, live, t_alpha);
	}
}

auto AccountFormView::draw_identity(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, Vec2 t_mouse, u8 t_alpha) const -> void
{
	const Font&      body      = m_fonts->body;
	const Font&      secondary = m_fonts->secondary;
	const RankedGame ranked    = account_badges::ranked_game(t_game);
	const bool       profiles  = account_badges::has_profile(t_game);
	const Account*   account   = t_form.m_account ? m_library->find_account(*t_form.m_account) : nullptr;

	if (account != nullptr) {
		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, t_layout.avatar, *account, ranked, g_theme.popup, t_alpha);
	} else {
		const Account blank{};
		account_badges::draw_face(t_draw_list, m_assets, t_layout.avatar, blank, ranked, t_alpha);
	}

	if (t_layout.close.w > 0.0f) {
		const bool on_close = t_layout.close.contains(t_mouse);
		const Rect cross    = t_layout.close.centered(K_CLOSE_ICON_SIZE, K_CLOSE_ICON_SIZE);

		if (on_close) {
			t_draw_list->add_rounded_rect(t_layout.close, rounded(K_CLOSE_RADIUS), faded(g_theme.control_hover, t_alpha));
		}

		controls::draw_x(t_draw_list, cross, faded(on_close ? g_theme.text : g_theme.text_dim, t_alpha));
	}

	const Rect  text           = t_layout.identity;
	const bool  has_note       = account != nullptr && account->note[0] != '\0';
	const bool  has_subline    = profiles || has_note;
	const float subline_height = std::max(secondary.line_height(), K_IDENTITY_CREST_SIZE);
	const float block          = body.line_height() + (has_subline ? K_IDENTITY_LINE_GAP + subline_height : 0.0f);
	const float top            = snapped_to_pixel(text.center().y - block * 0.5f);
	const Vec2  name_baseline{text.x, top + body.ascent};

	if (account != nullptr) {
		account_badges::draw_name(t_draw_list, body, name_baseline, text.w, *account, g_theme.text, t_alpha);
	} else {
		draw_text_truncated(t_draw_list, body, name_baseline, K_NEW_ACCOUNT_TITLE, text.w, faded(g_theme.text, t_alpha));
	}

	if (!has_subline) return;

	const Rect subline{text.x, top + body.line_height() + K_IDENTITY_LINE_GAP, text.w, subline_height};
	const Vec2 subline_baseline{subline.x, secondary.centered_baseline(subline)};

	if (account == nullptr) {
		draw_text_truncated(t_draw_list, secondary, subline_baseline, K_ADD_RIOT_ID_HINT, subline.w, faded(g_theme.text_faint, t_alpha));
	} else if (!profiles) {
		draw_text_truncated(t_draw_list, secondary, subline_baseline, account->note, subline.w, faded(g_theme.text_faint, t_alpha));
	} else {
		draw_standing(t_draw_list, *account, ranked, subline, t_alpha);
	}
}

auto AccountFormView::draw_standing(DrawList* t_draw_list, const Account& t_account, RankedGame t_game, Rect t_line, u8 t_alpha) const -> void
{
	using account_badges::Standing;

	const Font&    secondary = m_fonts->secondary;
	const Standing state     = account_badges::standing(t_account, t_game);
	const Vec2     baseline{t_line.x, secondary.centered_baseline(t_line)};
	const Color    faint = faded(g_theme.text_faint, t_alpha);

	switch (state) {
		using enum Standing;

		case NO_RIOT_ID: {
			draw_text_truncated(t_draw_list, secondary, baseline, K_ADD_RIOT_ID_HINT, t_line.w, faint);
			return;
		}

		case NO_REGION: {
			draw_text_truncated(t_draw_list, secondary, baseline, K_NO_REGION_HINT, t_line.w, faint);
			return;
		}

		case NOT_FOUND: {
			const Vec2 notice_at{t_line.x, snapped_to_pixel(t_line.center().y - secondary.line_height() * 0.5f)};
			controls::draw_notice(t_draw_list, secondary, notice_at, controls::NoticeKind::ALERT, account_badges::K_NOT_FOUND_LABEL, faded(controls::caution_color(), t_alpha));
			return;
		}

		case LOOKING_UP: {
			draw_text_truncated(t_draw_list, secondary, baseline, K_LOOKING_UP_HINT, t_line.w, faint);
			return;
		}

		case UNRANKED:
		case RANKED: {
			break;
		}
	}

	const QueueRank&       rank       = t_account.stats.main_rank(t_game);
	const bool             unranked   = state == Standing::UNRANKED;
	const bool             shows_lp   = !unranked && t_game != RankedGame::VALORANT;
	const u8               crest_fade = unranked ? scaled_alpha(t_alpha, K_UNRANKED_CREST_OPACITY) : t_alpha;
	const Rect             crest{t_line.x, snapped_to_pixel(t_line.center().y - K_IDENTITY_CREST_SIZE * 0.5f), K_IDENTITY_CREST_SIZE, K_IDENTITY_CREST_SIZE};
	const float            text_x = crest.right() + K_IDENTITY_CREST_GAP;
	char                   tier_text[32];
	char                   line_text[64];
	const std::string_view tier = account_badges::tier_label(t_game, rank, tier_text);
	const std::string_view line = shows_lp ? format_into(line_text, "{} \xC2\xB7 {} LP", tier, rank.lp) : tier;

	account_badges::draw_rank_image(t_draw_list, m_assets, crest, account_badges::crest_image(t_game, rank), crest_fade);
	draw_text_truncated(t_draw_list, secondary, Vec2{text_x, baseline.y}, line, std::max(0.0f, t_line.right() - text_x), unranked ? faint : faded(g_theme.text_dim, t_alpha));
}

auto AccountFormView::draw_label(DrawList* t_draw_list, Rect t_label, std::string_view t_text, Color t_color, std::optional<std::string_view> t_problem, bool t_caps_lock, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;

	draw_text(t_draw_list, secondary, Vec2{t_label.x, t_label.y + secondary.ascent}, t_text, faded(t_color, t_alpha));

	if (!t_problem && !t_caps_lock) return;

	const controls::NoticeKind kind   = t_problem ? controls::NoticeKind::ALERT : controls::NoticeKind::CAPS_LOCK;
	const std::string_view     notice = t_problem ? *t_problem : K_CAPS_LOCK_NOTICE;
	const Color                color  = t_problem ? g_theme.error : controls::caution_color();
	const Vec2                 notice_at{t_label.right() - controls::notice_width(secondary, notice), t_label.y};

	controls::draw_notice(t_draw_list, secondary, notice_at, kind, notice, faded(color, t_alpha));
}

auto AccountFormView::draw_segment_wash(DrawList* t_draw_list, Rect t_segment, CornerRadii t_corners, Color t_color, u8 t_alpha) const -> void
{
	t_draw_list->add_rounded_rect(t_segment.inset(0.0f, 1.0f), t_corners, faded(t_color, t_alpha));
}

auto AccountFormView::draw_riot_id(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, Vec2 t_mouse, bool t_region_open, u8 t_alpha) const -> void
{
	const Font&       body           = m_fonts->body;
	const Color       accent         = m_settings->accent;
	TextInput*        name           = &t_form->m_fields[EditField::RIOT_ID];
	TextInput*        tag            = &t_form->m_fields[EditField::RIOT_TAG];
	const Rect        box            = t_layout.riot_id_box;
	const Rect        region         = t_layout.region;
	const Rect        tag_field      = t_layout.fields[EditField::RIOT_TAG];
	const auto        region_problem = t_form->region_problem();
	const auto        problem        = t_form->field_problem(EditField::RIOT_ID).or_else([&] { return region_problem; });
	const bool        live           = !t_region_open;
	const bool        typing         = name->m_focused || tag->m_focused;
	const BoxLook     look           = box_look(problem.has_value(), typing || t_region_open, live && box.contains(t_mouse));
	const float       inner_radius   = K_INPUT_RADIUS - 1.0f;
	const CornerRadii left_corners   = rounded(inner_radius, K_SHARP_CORNER, K_SHARP_CORNER, inner_radius);
	const CornerRadii right_corners  = rounded(K_SHARP_CORNER, inner_radius, inner_radius, K_SHARP_CORNER);
	const Color       focus_wash     = with_alpha(accent, to_alpha(K_SEGMENT_FOCUS_WASH));
	const Color       region_fill    = region_problem ? with_alpha(g_theme.error, to_alpha(K_SEGMENT_ERROR_WASH)) : with_alpha(g_theme.popup, to_alpha(K_REGION_RAISE));
	const Color       divider        = region_problem ? g_theme.error : look.border;
	const Color       hash_color     = typing ? mix(g_theme.text_faint, accent, K_ACTIVE_LABEL_TINT) : g_theme.text_faint;

	draw_label(t_draw_list, t_layout.labels[EditField::RIOT_ID], K_FIELD_LABELS[EditField::RIOT_ID], look.label, problem, false, t_alpha);
	draw_input_box(t_draw_list, box, look.border, look.glows, accent, t_alpha);

	if (name->m_focused) {
		draw_segment_wash(t_draw_list, t_layout.fields[EditField::RIOT_ID].inset(1.0f, 0.0f), left_corners, focus_wash, t_alpha);
	}

	if (tag->m_focused) {
		const Rect tag_segment{t_layout.hash.x, box.y, tag_field.right() - t_layout.hash.x, box.h};
		draw_segment_wash(t_draw_list, tag_segment, rounded(K_SHARP_CORNER), focus_wash, t_alpha);
	}

	draw_segment_wash(t_draw_list, Rect{region.x, region.y, region.w - 1.0f, region.h}, right_corners, region_fill, t_alpha);
	t_draw_list->add_rect(Rect{region.x, box.y + 1.0f, 1.0f, box.h - 2.0f}, faded(divider, t_alpha));
	draw_text_centered(t_draw_list, body, t_layout.hash, K_HASH, faded(hash_color, t_alpha));

	name->draw(t_draw_list, body, field_text_rect(t_layout, EditField::RIOT_ID), faded(g_theme.text, t_alpha), faded(accent, t_alpha));
	tag->draw(t_draw_list, body, field_text_rect(t_layout, EditField::RIOT_TAG), faded(g_theme.text, t_alpha), faded(accent, t_alpha));

	const u32              choice  = region_index(t_form->m_region);
	const bool             chosen  = choice != 0;
	const std::string_view value   = chosen ? K_REGION_OPTIONS[choice].code : K_REGION_PLACEHOLDER;
	const Color            chevron = t_region_open || (live && region.contains(t_mouse)) ? g_theme.text : g_theme.text_dim;
	const Vec2             region_baseline{region.x + K_INPUT_PADDING_X, body.centered_baseline(region)};

	draw_text(t_draw_list, body, region_baseline, value, faded(chosen ? g_theme.text : g_theme.text_faint, t_alpha));
	controls::draw_chevron(t_draw_list, chevron_in(region), t_region_open, faded(chevron, t_alpha));
}

auto AccountFormView::draw_field(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, EditField t_field, Vec2 t_mouse, bool t_live, u8 t_alpha) const -> void
{
	const Color   accent    = m_settings->accent;
	TextInput*    input     = &t_form->m_fields[t_field];
	const Rect    box       = t_layout.fields[t_field];
	const bool    focused   = input->m_focused;
	const auto    problem   = t_form->field_problem(t_field);
	const bool    caps_lock = t_field == EditField::PASSWORD && focused && os::is_caps_lock_on();
	const BoxLook look      = box_look(problem.has_value(), focused, t_live && box.contains(t_mouse));

	draw_label(t_draw_list, t_layout.labels[t_field], K_FIELD_LABELS[t_field], look.label, problem, caps_lock, t_alpha);
	draw_input_box(t_draw_list, box, look.border, look.glows, accent, t_alpha);
	input->draw(t_draw_list, m_fonts->body, field_text_rect(t_layout, t_field), faded(g_theme.text, t_alpha), faded(accent, t_alpha));
}

auto AccountFormView::draw_games(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, Vec2 t_mouse, bool t_live, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const Font& caption   = m_fonts->caption;
	const Rect  label     = t_layout.show_in_label;
	const float baseline  = label.y + secondary.ascent;

	draw_text(t_draw_list, secondary, Vec2{label.x, baseline}, K_SHOW_IN_LABEL, faded(g_theme.text_dim, t_alpha));

	char                   count_buffer[32]{};
	const int              shown = std::popcount(static_cast<u32>(t_form.m_visible_mask));
	const std::string_view count = format_into(count_buffer, "{} of {}", shown, m_library->game_count);
	draw_text(t_draw_list, secondary, Vec2{label.right() - text_width(secondary, count), baseline}, count, faded(g_theme.text_faint, t_alpha));

	for (const u32 index : std::views::iota(0u, m_library->game_count)) {
		const Game& game     = m_library->games[index];
		const Rect  tile     = t_layout.games[index];
		const bool  selected = (t_form.m_visible_mask & (1u << index)) != 0;
		const bool  hovered  = t_live && !t_form.is_only_game(index) && tile.contains(t_mouse);
		const Rect  icon{snapped_to_pixel(tile.center().x - K_TILE_ICON_SIZE * 0.5f), tile.y + K_TILE_PADDING_TOP, K_TILE_ICON_SIZE, K_TILE_ICON_SIZE};
		const Rect  name_line{tile.x + K_TILE_PADDING_X, icon.bottom() + K_TILE_LABEL_GAP, tile.w - K_TILE_PADDING_X * 2.0f, caption.line_height()};

		const std::string_view name       = tile_title(game);
		const float            name_width = std::min(text_width(caption, name), name_line.w);
		const Vec2             name_at{snapped_to_pixel(name_line.center().x - name_width * 0.5f), name_line.y + caption.ascent};

		if (selected) {
			draw_raised_tile(t_draw_list, tile, hovered ? g_theme.control_hover : g_theme.control, t_alpha);
		} else if (hovered) {
			t_draw_list->add_rounded_rect(tile, rounded(K_TILE_RADIUS), faded(with_alpha(g_theme.text, to_alpha(K_TILE_HOVER_FILL_OPACITY)), t_alpha));
		}

		const Texture* image      = selected || game.muted_icon == nullptr ? game.icon : game.muted_icon;
		const u8       icon_alpha = selected ? t_alpha : scaled_alpha(t_alpha, hovered ? K_MUTED_ICON_HOVER : K_MUTED_ICON_OPACITY);

		if (image != nullptr) {
			t_draw_list->add_image(icon, image, faded(K_COLOR_IMAGE, icon_alpha), rounded(K_TILE_ICON_RADIUS));
		} else {
			t_draw_list->add_rounded_rect(icon, rounded(K_TILE_ICON_RADIUS), faded(game.accent, icon_alpha));
		}

		Color ink = g_theme.text_faint;

		if (selected) {
			ink = g_theme.text;
		} else if (hovered) {
			ink = g_theme.text_dim;
		}

		draw_text_truncated(t_draw_list, caption, name_at, name, name_line.w, faded(ink, t_alpha));
	}
}
auto AccountFormView::draw_buttons(DrawList* t_draw_list, const AccountForm& t_form, const FormButtons& t_buttons, Vec2 t_mouse, u8 t_alpha) const -> void
{
	const Font& body   = m_fonts->body;
	const Color accent = m_settings->accent;

	if (t_buttons.remove.w > 0.0f) {
		if (t_buttons.remove.contains(t_mouse)) {
			const Color wash = with_alpha(g_theme.error, to_alpha(K_REMOVE_HOVER_TINT));
			t_draw_list->add_rounded_rect(t_buttons.remove, rounded(K_REMOVE_RADIUS), faded(wash, t_alpha));
		}

		draw_text_centered(t_draw_list, body, t_buttons.remove, K_REMOVE_LABEL, faded(g_theme.error, t_alpha));
	}

	controls::draw_button(t_draw_list, body, t_buttons.cancel, K_CANCEL_LABEL, controls::ButtonStyle::GHOST, accent, true, t_buttons.cancel.contains(t_mouse), t_alpha);
	controls::draw_button(t_draw_list, body, t_buttons.save, save_label(t_form), controls::ButtonStyle::ACCENT, accent, can_save(t_form), t_buttons.save.contains(t_mouse), t_alpha);
}
