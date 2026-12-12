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
constexpr float K_SHEET_PADDING_X     = 20.0f;
constexpr float K_SHEET_BODY_TOP      = 4.0f;
constexpr float K_SHEET_BODY_BOTTOM   = 6.0f;
constexpr float K_HEAD_PADDING_TOP    = 18.0f;
constexpr float K_HEAD_PADDING_BOTTOM = 16.0f;
constexpr float K_HEAD_AVATAR_SIZE    = 40.0f;
constexpr float K_HEAD_GAP            = 16.0f;
constexpr float K_HEAD_LINE_GAP       = 2.0f;
constexpr float K_CLOSE_SIZE          = 28.0f;
constexpr float K_CLOSE_ICON_SIZE     = 11.0f;

constexpr float K_IDENTITY_AVATAR_SIZE   = 48.0f;
constexpr float K_IDENTITY_GAP           = 14.0f;
constexpr float K_IDENTITY_LINE_GAP      = 3.0f;
constexpr float K_IDENTITY_BOTTOM_GAP    = 20.0f;
constexpr float K_IDENTITY_CREST_SIZE    = 18.0f;
constexpr float K_IDENTITY_CREST_GAP     = 6.0f;
constexpr float K_UNRANKED_CREST_OPACITY = 0.55f;

constexpr float K_SECTION_PADDING  = 14.0f;
constexpr float K_CAPTION_GAP      = 9.0f;
constexpr float K_CAPTION_TRACKING = 0.9f;

constexpr float K_FIELD_GAP        = 8.0f;
constexpr float K_FIELD_RADIUS     = 3.0f;
constexpr float K_FIELD_PADDING_X  = 10.0f;
constexpr float K_INPUT_MIN_HEIGHT = 36.0f;
constexpr float K_INPUT_TEXT_ROOM  = 16.0f;
constexpr float K_PREFIX_MIN_WIDTH = 62.0f;
constexpr float K_PREFIX_GAP       = 6.0f;
constexpr float K_HASH_GAP         = 4.0f;
constexpr float K_TAG_WIDTH        = 96.0f;
constexpr float K_REGION_MIN_WIDTH = 108.0f;
constexpr float K_HAIR             = 0.07f;
constexpr float K_HAIR_STRONG      = 0.12f;
constexpr float K_HAIR_HOVER       = 0.2f;
constexpr float K_FOCUS_BORDER     = 1.5f;
constexpr float K_FOCUS_GLOW_BLUR  = 8.0f;
constexpr float K_FOCUS_GLOW_SHARE = 0.24f;
constexpr float K_HASH_FOCUS_TINT  = 0.6f;
constexpr Vec2  K_CHEVRON_SIZE{9.0f, 5.0f};
constexpr float K_CHEVRON_GAP   = 8.0f;
constexpr float K_REVEAL_SIZE   = 24.0f;
constexpr float K_REVEAL_MARGIN = 7.0f;

constexpr float K_TILE_GAP           = 6.0f;
constexpr float K_TILE_MIN_HEIGHT    = 64.0f;
constexpr float K_TILE_PADDING_X     = 6.0f;
constexpr float K_TILE_PADDING_Y     = 10.0f;
constexpr float K_TILE_ICON_SIZE     = 24.0f;
constexpr float K_TILE_ICON_RADIUS   = 3.0f;
constexpr float K_TILE_LABEL_GAP     = 6.0f;
constexpr float K_TILE_ON_FILL       = 0.1f;
constexpr float K_TILE_ON_BORDER     = 0.5f;
constexpr float K_MUTED_ICON_OPACITY = 0.45f;
constexpr float K_MUTED_ICON_HOVER   = 0.7f;

constexpr float K_BUTTON_MIN_HEIGHT  = 32.0f;
constexpr float K_BUTTON_TEXT_ROOM   = 10.0f;
constexpr float K_BUTTON_MIN_WIDTH   = 84.0f;
constexpr float K_BUTTON_PADDING_X   = 16.0f;
constexpr float K_BUTTON_GAP         = 8.0f;
constexpr float K_REMOVE_PADDING_X   = 8.0f;
constexpr float K_REMOVE_HOVER_TINT  = 0.1f;
constexpr float K_REMOVE_FUSE_GAP    = 3.0f;
constexpr float K_REMOVE_FUSE_HEIGHT = 1.5f;
constexpr float K_TRASH_SIZE         = 14.0f;
constexpr float K_TRASH_GAP          = 6.0f;
constexpr float K_SAVE_HINT_GAP      = 14.0f;
constexpr float K_KEYCAP_TEXT_GAP    = 5.0f;

constexpr std::string_view K_NEW_ACCOUNT_TITLE    = "New account";
constexpr std::string_view K_EDIT_ACCOUNT_TITLE   = "Edit account";
constexpr std::string_view K_ADD_RIOT_ID_HINT     = "Add a Riot ID to see the icon and rank";
constexpr std::string_view K_NO_REGION_HINT       = "Pick a region to look up the rank";
constexpr std::string_view K_LOOKING_UP_HINT      = "Looking up the rank\u2026";
constexpr std::string_view K_RIOT_ID_HINT         = "Looks up the rank and profile icon";
constexpr std::string_view K_HASH                 = "#";
constexpr std::string_view K_REGION_PLACEHOLDER   = "Region";
constexpr std::string_view K_SIGN_IN_CAPTION      = "Sign in";
constexpr std::string_view K_RIOT_ID_CAPTION      = "Riot ID";
constexpr std::string_view K_NOTE_CAPTION         = "Note";
constexpr std::string_view K_SHOW_IN_CAPTION      = "Show in";
constexpr std::string_view K_CAPS_LOCK_NOTICE     = "Caps Lock is on";
constexpr std::string_view K_REMOVE_LABEL         = "Delete";
constexpr std::string_view K_CONFIRM_REMOVE_LABEL = "Confirm";
constexpr std::string_view K_CANCEL_LABEL         = "Cancel";
constexpr std::string_view K_SAVE_LABEL           = "Save";
constexpr std::string_view K_ADD_LABEL            = "Add";
constexpr std::string_view K_SAVE_KEY             = "Enter";
constexpr std::string_view K_SAVE_HINT            = "saves";

constexpr EnumArray<EditField, std::string_view> K_FIELD_LABELS{{"Note", "Username", "Password", "Riot ID", "Tag"}};
constexpr EditField                              K_PREFIXED_FIELDS[]{EditField::USERNAME, EditField::PASSWORD};
constexpr Color                                  K_COLOR_IMAGE{255, 255, 255, 255};

[[nodiscard]] auto hair(float t_share) -> Color
{
	return with_alpha(g_theme.text, to_alpha(t_share));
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
	const float x = t_box.right() - K_FIELD_PADDING_X - K_CHEVRON_SIZE.x;
	const float y = t_box.center().y - K_CHEVRON_SIZE.y * 0.5f;

	return Rect{x, y, K_CHEVRON_SIZE.x, K_CHEVRON_SIZE.y};
}

[[nodiscard]] auto has_prefix(EditField t_field) -> bool
{
	return std::ranges::contains(K_PREFIXED_FIELDS, t_field);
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

	return std::max(K_REGION_MIN_WIDTH, std::ceil(K_FIELD_PADDING_X * 2.0f + widest + K_CHEVRON_GAP + K_CHEVRON_SIZE.x));
}

auto AccountFormView::prefix_width() const -> float
{
	float widest = K_PREFIX_MIN_WIDTH;

	for (const EditField field : K_PREFIXED_FIELDS) {
		widest = std::max(widest, std::ceil(text_width(m_fonts->secondary, K_FIELD_LABELS[field])));
	}

	return widest;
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
	return std::max(K_TILE_MIN_HEIGHT, std::ceil(K_TILE_PADDING_Y * 2.0f + K_TILE_ICON_SIZE + K_TILE_LABEL_GAP + m_fonts->caption.line_height()));
}

auto AccountFormView::save_hint_width() const -> float
{
	const Font& secondary = m_fonts->secondary;

	return std::ceil(controls::keycap_width(secondary, K_SAVE_KEY) + K_KEYCAP_TEXT_GAP + text_width(secondary, K_SAVE_HINT));
}

auto AccountFormView::layout(Rect t_area, FormShape t_shape, bool t_riot_id_shown) const -> FormLayout
{
	const bool  sheet      = t_shape == FormShape::SHEET;
	const float box_height = input_height();
	const float x          = sheet ? t_area.x + K_SHEET_PADDING_X : t_area.x;
	const float width      = sheet ? std::max(0.0f, t_area.w - K_SHEET_PADDING_X * 2.0f) : t_area.w;

	FormLayout form{};
	form.shape = t_shape;
	float y    = 0.0f;

	if (sheet) {
		form.avatar    = Rect{x, t_area.y + K_HEAD_PADDING_TOP, K_HEAD_AVATAR_SIZE, K_HEAD_AVATAR_SIZE};
		form.close     = Rect{x + width - K_CLOSE_SIZE, form.avatar.y, K_CLOSE_SIZE, K_CLOSE_SIZE};
		form.identity  = Rect{form.avatar.right() + K_HEAD_GAP, form.avatar.y, std::max(0.0f, form.close.x - K_HEAD_GAP - form.avatar.right() - K_HEAD_GAP), K_HEAD_AVATAR_SIZE};
		form.head_rule = Rect{t_area.x, form.avatar.bottom() + K_HEAD_PADDING_BOTTOM, t_area.w, 1.0f};
		y              = form.head_rule.bottom() + K_SHEET_BODY_TOP + K_SECTION_PADDING;
	} else {
		form.avatar   = Rect{x, t_area.y, K_IDENTITY_AVATAR_SIZE, K_IDENTITY_AVATAR_SIZE};
		form.identity = Rect{form.avatar.right() + K_IDENTITY_GAP, t_area.y, std::max(0.0f, t_area.right() - form.avatar.right() - K_IDENTITY_GAP), K_IDENTITY_AVATAR_SIZE};
		y             = form.avatar.bottom() + K_IDENTITY_BOTTOM_GAP;
	}

	const auto open_section = [&](FormSection t_section) {
		if (t_section != FormSection::SIGN_IN) {
			form.rules[t_section] = Rect{x, y + K_SECTION_PADDING, width, 1.0f};
			y                     = form.rules[t_section].bottom() + K_SECTION_PADDING;
		}

		form.captions[t_section] = Rect{x, y, width, m_fonts->caption_strong.line_height()};
		y                        = form.captions[t_section].bottom() + K_CAPTION_GAP;
	};

	open_section(FormSection::SIGN_IN);

	const float column               = std::floor((width - K_FIELD_GAP) * 0.5f);
	form.fields[EditField::USERNAME] = Rect{x, y, column, box_height};
	form.fields[EditField::PASSWORD] = Rect{x + width - column, y, column, box_height};
	y                                = form.fields[EditField::PASSWORD].bottom();

	const Rect password = form.fields[EditField::PASSWORD];
	form.reveal         = Rect{password.right() - K_REVEAL_MARGIN - K_REVEAL_SIZE, snapped_to_pixel(password.center().y - K_REVEAL_SIZE * 0.5f), K_REVEAL_SIZE, K_REVEAL_SIZE};

	if (t_riot_id_shown) {
		open_section(FormSection::RIOT_ID);

		const float region_w = region_width();
		const float hash_w   = std::ceil(text_width(m_fonts->body, K_HASH));

		form.riot_id_box                 = Rect{x, y, width, box_height};
		form.region                      = Rect{x + width - region_w, y, region_w, box_height};
		form.fields[EditField::RIOT_TAG] = Rect{form.region.x - K_FIELD_GAP - K_TAG_WIDTH, y, K_TAG_WIDTH, box_height};
		form.fields[EditField::RIOT_ID]  = Rect{x, y, std::max(0.0f, form.fields[EditField::RIOT_TAG].x - K_FIELD_GAP - x), box_height};
		form.hash                        = Rect{form.fields[EditField::RIOT_TAG].x + K_FIELD_PADDING_X, y, hash_w, box_height};
		y                                = form.riot_id_box.bottom();
	}

	open_section(FormSection::NOTE);
	form.fields[EditField::NOTE] = Rect{x, y, width, box_height};
	y                            = form.fields[EditField::NOTE].bottom();

	form.has_games = m_library->game_count > 1;

	if (form.has_games) {
		open_section(FormSection::SHOW_IN);

		const u32   count       = m_library->game_count;
		const u32   fitting     = std::max(1u, static_cast<u32>((width + K_TILE_GAP) / (tile_min_width() + K_TILE_GAP)));
		const u32   columns     = std::min(count, fitting);
		const float tile_width  = std::floor((width - K_TILE_GAP * static_cast<float>(columns - 1)) / static_cast<float>(columns));
		const float tile_height = this->tile_height();

		for (const u32 game : std::views::iota(0u, count)) {
			const auto column_index = static_cast<float>(game % columns);
			const auto line         = static_cast<float>(game / columns);
			form.games[game]        = Rect{x + column_index * (tile_width + K_TILE_GAP), y + line * (tile_height + K_TILE_GAP), tile_width, tile_height};
		}

		y = form.games[count - 1].bottom();
	}

	form.bottom = sheet ? y + K_SECTION_PADDING + K_SHEET_BODY_BOTTOM : y;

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

	float leading = t_footer.x + t_inset;

	if (t_form.m_account) {
		const float label_width  = std::max(text_width(body, K_REMOVE_LABEL), text_width(body, K_CONFIRM_REMOVE_LABEL));
		const float remove_width = std::ceil(K_TRASH_SIZE + K_TRASH_GAP + label_width) + K_REMOVE_PADDING_X * 2.0f;
		buttons.remove           = Rect{t_footer.x + t_inset - K_REMOVE_PADDING_X, y, remove_width, height};
		leading                  = buttons.remove.right();
	}

	const float hint_width = save_hint_width();
	const float hint_x     = buttons.cancel.x - K_SAVE_HINT_GAP - hint_width;

	if (hint_x >= leading + K_SAVE_HINT_GAP) {
		buttons.hint = Rect{hint_x, y, hint_width, height};
	}

	return buttons;
}

auto AccountFormView::field_text_rect(const FormLayout& t_layout, EditField t_field) const -> Rect
{
	const Rect  field = t_layout.fields[t_field];
	const float right = t_field == EditField::PASSWORD ? t_layout.reveal.x : field.right() - K_FIELD_PADDING_X;
	float       left  = field.x + K_FIELD_PADDING_X;

	if (has_prefix(t_field)) {
		left += prefix_width() + K_PREFIX_GAP;
	} else if (t_field == EditField::RIOT_TAG) {
		left = t_layout.hash.right() + K_HASH_GAP;
	}

	return Rect{left, field.y, std::max(0.0f, right - left), field.h};
}

auto AccountFormView::hit(const FormLayout& t_layout, const FormButtons& t_buttons, Vec2 t_point) const -> FormHit
{
	if (t_layout.close.contains(t_point)) return FormHit{FormPart::CLOSE};
	if (t_layout.reveal.contains(t_point)) return FormHit{FormPart::REVEAL};
	if (t_layout.region.contains(t_point)) return FormHit{FormPart::REGION};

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

auto AccountFormView::update_hover(FormHit t_hovered, float t_delta_seconds) -> void
{
	m_hover_fades.update(t_hovered, t_delta_seconds);
}

auto AccountFormView::hover_amount(FormHit t_hit) const -> float
{
	return m_hover_fades.amount(t_hit);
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

auto AccountFormView::draw(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, const Game& t_game, bool t_region_open, u8 t_alpha) const -> void
{
	const bool live = !t_region_open;

	if (t_layout.shape == FormShape::SHEET) {
		draw_head(t_draw_list, *t_form, t_layout, t_game, t_alpha);
		t_draw_list->add_rect(t_layout.head_rule, faded(hair(K_HAIR), t_alpha));
	} else {
		draw_identity(t_draw_list, *t_form, t_layout, t_game, t_alpha);
	}

	for (const Rect rule : t_layout.rules) {
		if (rule.w > 0.0f) {
			t_draw_list->add_rect(rule, faded(hair(K_HAIR), t_alpha));
		}
	}

	const auto sign_in_problem = t_form->field_problem(EditField::USERNAME).or_else([&] { return t_form->field_problem(EditField::PASSWORD); });
	const bool caps_lock       = t_form->m_fields[EditField::PASSWORD].m_focused && os::is_caps_lock_on();

	draw_caption(t_draw_list, t_layout.captions[FormSection::SIGN_IN], K_SIGN_IN_CAPTION, {}, sign_in_problem, caps_lock, t_alpha);
	draw_field(t_draw_list, t_form, t_layout, EditField::USERNAME, live, t_alpha);
	draw_field(t_draw_list, t_form, t_layout, EditField::PASSWORD, live, t_alpha);

	const bool  shown_password = !t_form->m_fields[EditField::PASSWORD].m_masked;
	const Color eye            = mix(g_theme.text_faint, g_theme.text, live ? hover_amount(FormHit{FormPart::REVEAL}) : 0.0f);
	controls::draw_eye(t_draw_list, m_assets, t_layout.reveal, shown_password, faded(eye, t_alpha));

	if (t_layout.riot_id_box.w > 0.0f) {
		draw_riot_id(t_draw_list, t_form, t_layout, t_region_open, t_alpha);
	}

	draw_caption(t_draw_list, t_layout.captions[FormSection::NOTE], K_NOTE_CAPTION, {}, t_form->field_problem(EditField::NOTE), false, t_alpha);
	draw_field(t_draw_list, t_form, t_layout, EditField::NOTE, live, t_alpha);

	if (t_layout.has_games) {
		draw_games(t_draw_list, *t_form, t_layout, live, t_alpha);
	}
}

auto AccountFormView::draw_avatar(DrawList* t_draw_list, const Account* t_account, Rect t_avatar, RankedGame t_ranked, u8 t_alpha) const -> void
{
	if (t_account != nullptr) {
		account_badges::draw_avatar(t_draw_list, m_assets, m_fonts->caption, t_avatar, *t_account, t_ranked, g_theme.popup, t_alpha);
		return;
	}

	const Account blank{};
	account_badges::draw_face(t_draw_list, m_assets, t_avatar, blank, t_ranked, t_alpha);
}

auto AccountFormView::draw_head(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, u8 t_alpha) const -> void
{
	const Font&    title     = m_fonts->title_strong;
	const Font&    secondary = m_fonts->secondary;
	const Account* account   = t_form.m_account ? m_library->find_account(*t_form.m_account) : nullptr;

	draw_avatar(t_draw_list, account, t_layout.avatar, account_badges::ranked_game(t_game), t_alpha);

	const float on_close = hover_amount(FormHit{FormPart::CLOSE});

	t_draw_list->add_rounded_rect(t_layout.close, rounded(K_FIELD_RADIUS), faded(g_theme.control_hover, scaled_alpha(t_alpha, on_close)));
	controls::draw_x(t_draw_list, t_layout.close.centered(K_CLOSE_ICON_SIZE, K_CLOSE_ICON_SIZE), faded(mix(g_theme.text_faint, g_theme.text, on_close), t_alpha));

	const Rect  text  = t_layout.identity;
	const float block = title.line_height() + K_HEAD_LINE_GAP + secondary.line_height();
	const float top   = snapped_to_pixel(text.center().y - block * 0.5f);

	draw_text_truncated(t_draw_list, title, Vec2{text.x, top + title.ascent}, account != nullptr ? K_EDIT_ACCOUNT_TITLE : K_NEW_ACCOUNT_TITLE, text.w, faded(g_theme.text, t_alpha));

	const Vec2 subline_at{text.x, top + title.line_height() + K_HEAD_LINE_GAP + secondary.ascent};
	const bool named = account != nullptr && account->riot_id[0] != '\0';

	if (!named) {
		draw_text_truncated(t_draw_list, secondary, subline_at, K_ADD_RIOT_ID_HINT, text.w, faded(g_theme.text_faint, t_alpha));
		return;
	}

	char                   subline_text[K_RIOT_ID_CAPACITY + sizeof(Account::region) + 8];
	const std::string_view riot_id = account->riot_id;
	const std::string_view region  = account->region;
	const std::string_view subline = region.empty() ? riot_id : format_into(subline_text, "{} \xC2\xB7 {}", riot_id, region);

	draw_text_truncated(t_draw_list, secondary, subline_at, subline, text.w, faded(g_theme.text_dim, t_alpha));
}

auto AccountFormView::draw_identity(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, u8 t_alpha) const -> void
{
	const Font&      body      = m_fonts->body;
	const Font&      secondary = m_fonts->secondary;
	const RankedGame ranked    = account_badges::ranked_game(t_game);
	const bool       profiles  = account_badges::has_profile(t_game);
	const Account*   account   = t_form.m_account ? m_library->find_account(*t_form.m_account) : nullptr;

	draw_avatar(t_draw_list, account, t_layout.avatar, ranked, t_alpha);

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

auto AccountFormView::draw_caption(DrawList* t_draw_list, Rect t_caption, std::string_view t_title, std::string_view t_aside, std::optional<std::string_view> t_problem, bool t_caps_lock, u8 t_alpha) const -> void
{
	const Font& strong   = m_fonts->caption_strong;
	const Font& caption  = m_fonts->caption;
	const float baseline = t_caption.y + strong.ascent;
	char        title_text[32];

	draw_tracked_text(t_draw_list, strong, Vec2{t_caption.x, baseline}, uppercased(t_title, title_text), K_CAPTION_TRACKING, faded(g_theme.text_faint, t_alpha));

	if (t_problem || t_caps_lock) {
		const controls::NoticeKind kind   = t_problem ? controls::NoticeKind::ALERT : controls::NoticeKind::CAPS_LOCK;
		const std::string_view     notice = t_problem ? *t_problem : K_CAPS_LOCK_NOTICE;
		const Color                color  = t_problem ? g_theme.error : controls::caution_color();
		const Vec2                 notice_at{t_caption.right() - controls::notice_width(caption, notice), snapped_to_pixel(t_caption.center().y - caption.line_height() * 0.5f)};

		controls::draw_notice(t_draw_list, caption, notice_at, kind, notice, faded(color, t_alpha));
		return;
	}

	if (!t_aside.empty()) {
		draw_text(t_draw_list, caption, Vec2{t_caption.right() - text_width(caption, t_aside), baseline}, t_aside, faded(g_theme.text_faint, t_alpha));
	}
}

auto AccountFormView::draw_box(DrawList* t_draw_list, Rect t_box, bool t_problem, float t_focus, float t_hovered, u8 t_alpha) const -> void
{
	const CornerRadii radii   = rounded(K_FIELD_RADIUS);
	const float       width   = lerp(1.0f, K_FOCUS_BORDER, t_focus);
	const Color       resting = hair(lerp(K_HAIR_STRONG, K_HAIR_HOVER, t_hovered));
	const Color       lit     = t_problem ? g_theme.error : m_settings->accent;
	const Color       border  = t_problem ? g_theme.error : mix_with_alpha(resting, lit, t_focus);
	const Color       glow    = with_alpha(lit, to_alpha(K_FOCUS_GLOW_SHARE));

	controls::draw_focus_glow(t_draw_list, t_box, K_FIELD_RADIUS, K_FOCUS_GLOW_BLUR, faded(glow, t_alpha), t_focus);

	t_draw_list->add_rounded_rect(t_box, radii, faded(g_theme.field, t_alpha));
	t_draw_list->add_rounded_outline(t_box, radii, width, faded(border, t_alpha));
}

auto AccountFormView::draw_riot_id(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, bool t_region_open, u8 t_alpha) const -> void
{
	const Font& body           = m_fonts->body;
	const Color accent         = m_settings->accent;
	TextInput*  name           = &t_form->m_fields[EditField::RIOT_ID];
	TextInput*  tag            = &t_form->m_fields[EditField::RIOT_TAG];
	const Rect  name_box       = t_layout.fields[EditField::RIOT_ID];
	const Rect  tag_box        = t_layout.fields[EditField::RIOT_TAG];
	const Rect  region         = t_layout.region;
	const auto  riot_problem   = t_form->field_problem(EditField::RIOT_ID);
	const auto  region_problem = t_form->region_problem();
	const bool  live           = !t_region_open;
	const auto  hovered        = [&](FormHit t_hit) { return live ? hover_amount(t_hit) : 0.0f; };
	const Color hash_color     = mix(g_theme.text_faint, accent, K_HASH_FOCUS_TINT * tag->focus_amount());

	draw_caption(t_draw_list, t_layout.captions[FormSection::RIOT_ID], K_RIOT_ID_CAPTION, K_RIOT_ID_HINT, riot_problem.or_else([&] { return region_problem; }), false, t_alpha);

	draw_box(t_draw_list, name_box, riot_problem.has_value(), name->focus_amount(), hovered(FormHit{.part = FormPart::FIELD, .field = EditField::RIOT_ID}), t_alpha);
	draw_box(t_draw_list, tag_box, riot_problem.has_value(), tag->focus_amount(), hovered(FormHit{.part = FormPart::FIELD, .field = EditField::RIOT_TAG}), t_alpha);
	draw_box(t_draw_list, region, region_problem.has_value(), t_region_open ? 1.0f : 0.0f, hovered(FormHit{FormPart::REGION}), t_alpha);

	draw_text(t_draw_list, body, Vec2{t_layout.hash.x, body.centered_baseline(t_layout.hash)}, K_HASH, faded(hash_color, t_alpha));
	name->draw(t_draw_list, body, field_text_rect(t_layout, EditField::RIOT_ID), faded(g_theme.text, t_alpha), faded(accent, t_alpha));
	tag->draw(t_draw_list, body, field_text_rect(t_layout, EditField::RIOT_TAG), faded(g_theme.text, t_alpha), faded(accent, t_alpha));

	const u32              choice  = region_index(t_form->m_region);
	const bool             chosen  = choice != 0;
	const std::string_view value   = chosen ? K_REGION_OPTIONS[choice].code : K_REGION_PLACEHOLDER;
	const Color            chevron = t_region_open ? g_theme.text : mix(g_theme.text_faint, g_theme.text, hovered(FormHit{FormPart::REGION}));
	const Vec2             region_baseline{region.x + K_FIELD_PADDING_X, body.centered_baseline(region)};

	draw_text(t_draw_list, body, region_baseline, value, faded(chosen ? g_theme.text : g_theme.text_faint, t_alpha));
	controls::draw_chevron(t_draw_list, chevron_in(region), t_region_open, faded(chevron, t_alpha));
}

auto AccountFormView::draw_field(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, EditField t_field, bool t_live, u8 t_alpha) const -> void
{
	const Font& body  = m_fonts->body;
	TextInput*  input = &t_form->m_fields[t_field];
	const Rect  box   = t_layout.fields[t_field];

	draw_box(t_draw_list, box, t_form->field_problem(t_field).has_value(), input->focus_amount(), t_live ? hover_amount(FormHit{.part = FormPart::FIELD, .field = t_field}) : 0.0f, t_alpha);

	if (has_prefix(t_field)) {
		const Font& secondary = m_fonts->secondary;
		draw_text(t_draw_list, secondary, Vec2{box.x + K_FIELD_PADDING_X, secondary.centered_baseline(box)}, K_FIELD_LABELS[t_field], faded(g_theme.text_faint, t_alpha));
	}

	input->draw(t_draw_list, body, field_text_rect(t_layout, t_field), faded(g_theme.text, t_alpha), faded(m_settings->accent, t_alpha));
}

auto AccountFormView::draw_games(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, bool t_live, u8 t_alpha) const -> void
{
	const Font&       caption = m_fonts->caption;
	const Color       accent  = m_settings->accent;
	const CornerRadii radii   = rounded(K_FIELD_RADIUS);

	char                   count_buffer[32]{};
	const int              shown = std::popcount(static_cast<u32>(t_form.m_visible_mask));
	const std::string_view count = format_into(count_buffer, "{} of {}", shown, m_library->game_count);
	draw_caption(t_draw_list, t_layout.captions[FormSection::SHOW_IN], K_SHOW_IN_CAPTION, count, std::nullopt, false, t_alpha);

	for (const u32 index : std::views::iota(0u, m_library->game_count)) {
		const Game& game     = m_library->games[index];
		const Rect  tile     = t_layout.games[index];
		const bool  selected = (t_form.m_visible_mask & (1u << index)) != 0;
		const float hovered  = t_live && !t_form.is_only_game(index) ? hover_amount(FormHit{.part = FormPart::GAME, .game = index}) : 0.0f;
		const float block    = K_TILE_ICON_SIZE + K_TILE_LABEL_GAP + caption.line_height();
		const float top      = snapped_to_pixel(tile.center().y - block * 0.5f);
		const Rect  icon{snapped_to_pixel(tile.center().x - K_TILE_ICON_SIZE * 0.5f), top, K_TILE_ICON_SIZE, K_TILE_ICON_SIZE};
		const Rect  name_line{tile.x + K_TILE_PADDING_X, icon.bottom() + K_TILE_LABEL_GAP, tile.w - K_TILE_PADDING_X * 2.0f, caption.line_height()};

		if (selected) {
			t_draw_list->add_rounded_rect(tile, radii, faded(with_alpha(accent, to_alpha(K_TILE_ON_FILL)), t_alpha));
			t_draw_list->add_rounded_outline(tile, radii, 1.0f, faded(with_alpha(accent, to_alpha(K_TILE_ON_BORDER)), t_alpha));
		} else {
			t_draw_list->add_rounded_outline(tile, radii, 1.0f, faded(hair(lerp(K_HAIR, K_HAIR_HOVER, hovered)), t_alpha));
		}

		const Texture* image      = selected || game.muted_icon == nullptr ? game.icon : game.muted_icon;
		const u8       icon_alpha = selected ? t_alpha : scaled_alpha(t_alpha, lerp(K_MUTED_ICON_OPACITY, K_MUTED_ICON_HOVER, hovered));
		const Color    icon_tint  = selected ? K_COLOR_IMAGE : g_theme.text;

		if (image != nullptr) {
			t_draw_list->add_image(icon, image, faded(icon_tint, icon_alpha), rounded(K_TILE_ICON_RADIUS));
		} else {
			t_draw_list->add_rounded_rect(icon, rounded(K_TILE_ICON_RADIUS), faded(game.accent, icon_alpha));
		}

		const Color ink = selected ? g_theme.text : mix(g_theme.text_faint, g_theme.text_dim, hovered);

		const std::string_view name       = tile_title(game);
		const float            name_width = std::min(text_width(caption, name), name_line.w);
		const Vec2             name_at{snapped_to_pixel(name_line.center().x - name_width * 0.5f), name_line.y + caption.ascent};

		draw_text_truncated(t_draw_list, caption, name_at, name, name_line.w, faded(ink, t_alpha));
	}
}

auto AccountFormView::draw_remove(DrawList* t_draw_list, const AccountForm& t_form, Rect t_button, u8 t_alpha) const -> void
{
	const Font&            body    = m_fonts->body;
	const float            fuse    = t_form.remove_fuse();
	const bool             armed   = fuse > 0.0f;
	const float            hovered = armed ? 1.0f : hover_amount(FormHit{FormPart::REMOVE});
	const Color            danger  = armed ? controls::confirm_red() : g_theme.error;
	const std::string_view label   = armed ? K_CONFIRM_REMOVE_LABEL : K_REMOVE_LABEL;
	const Color            ink     = mix(g_theme.text_faint, danger, hovered);

	t_draw_list->add_rounded_rect(t_button, rounded(K_FIELD_RADIUS), faded(with_alpha(danger, to_alpha(K_REMOVE_HOVER_TINT)), scaled_alpha(t_alpha, hovered)));

	const Rect  trash{t_button.x + K_REMOVE_PADDING_X, snapped_to_pixel(t_button.center().y - K_TRASH_SIZE * 0.5f), K_TRASH_SIZE, K_TRASH_SIZE};
	const float label_x  = trash.right() + K_TRASH_GAP;
	const float baseline = body.centered_baseline(t_button);

	t_draw_list->add_image(trash, m_assets->texture(Asset::ICON_TRASH), faded(ink, t_alpha));
	draw_text(t_draw_list, body, Vec2{label_x, baseline}, label, faded(ink, t_alpha));

	if (armed) {
		const Rect bar{label_x, baseline + K_REMOVE_FUSE_GAP, text_width(body, label) * fuse, K_REMOVE_FUSE_HEIGHT};
		t_draw_list->add_rounded_rect(bar, rounded(K_REMOVE_FUSE_HEIGHT * 0.5f), faded(danger, t_alpha));
	}
}

auto AccountFormView::draw_save_hint(DrawList* t_draw_list, Rect t_hint, u8 t_alpha) const -> void
{
	const Font& secondary = m_fonts->secondary;
	const float cap       = controls::keycap_height(secondary);
	const Rect  keycap{t_hint.x, snapped_to_pixel(t_hint.center().y - cap * 0.5f), controls::keycap_width(secondary, K_SAVE_KEY), cap};

	controls::draw_keycap(t_draw_list, secondary, keycap, K_SAVE_KEY, g_theme.surface, t_alpha);
	draw_text(t_draw_list, secondary, Vec2{keycap.right() + K_KEYCAP_TEXT_GAP, secondary.centered_baseline(keycap)}, K_SAVE_HINT, faded(g_theme.text_faint, t_alpha));
}

auto AccountFormView::draw_buttons(DrawList* t_draw_list, const AccountForm& t_form, const FormButtons& t_buttons, u8 t_alpha) const -> void
{
	const Font& body   = m_fonts->body;
	const Color accent = m_settings->accent;

	if (t_buttons.remove.w > 0.0f) {
		draw_remove(t_draw_list, t_form, t_buttons.remove, t_alpha);
	}

	if (t_buttons.hint.w > 0.0f) {
		draw_save_hint(t_draw_list, t_buttons.hint, t_alpha);
	}

	controls::draw_button(t_draw_list, body, t_buttons.cancel, K_CANCEL_LABEL, controls::ButtonStyle::GHOST, accent, true, hover_amount(FormHit{FormPart::CANCEL}), t_alpha);
	controls::draw_button(t_draw_list, body, t_buttons.save, save_label(t_form), controls::ButtonStyle::ACCENT, accent, can_save(t_form), hover_amount(FormHit{FormPart::SAVE}), t_alpha);
}
