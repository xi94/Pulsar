#pragma once

#include <optional>
#include <string_view>

#include "core/enum_array.h"
#include "core/library.h"
#include "ui/account_list.h"
#include "ui/hover_fades.h"

class Assets;
class DrawList;
struct Fonts;
struct Settings;

enum class FormShape : u8 {
	SHEET,
	PANEL,
};

enum class FormSection : u8 {
	SIGN_IN,
	RIOT_ID,
	NOTE,
	SHOW_IN,
	COUNT,
};

enum class FormPart : u8 {
	NONE,
	CLOSE,
	FIELD,
	REVEAL,
	REGION,
	GAME,
	REMOVE,
	CANCEL,
	SAVE,
};

struct FormHit {
	FormPart  part  = FormPart::NONE;
	EditField field = EditField::USERNAME;
	u32       game  = 0;

	auto operator==(const FormHit&) const -> bool = default;
};

struct FormLayout {
	FormShape                    shape;
	Rect                         avatar;
	Rect                         identity;
	Rect                         close;
	Rect                         head_rule;
	EnumArray<FormSection, Rect> captions;
	EnumArray<FormSection, Rect> rules;
	Rect                         riot_id_box;
	Rect                         hash;
	Rect                         region;
	EnumArray<EditField, Rect>   fields;
	Rect                         reveal;
	Rect                         games[K_MAX_GAMES];
	bool                         has_games;
	float                        bottom;
};

struct FormButtons {
	Rect remove;
	Rect hint;
	Rect cancel;
	Rect save;
};

class AccountFormView {
  public:
	AccountFormView(const Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets);

	[[nodiscard]] auto layout(Rect t_area, FormShape t_shape, bool t_riot_id_shown) const -> FormLayout;
	[[nodiscard]] auto buttons(const AccountForm& t_form, Rect t_footer, float t_inset) const -> FormButtons;
	[[nodiscard]] auto field_text_rect(const FormLayout& t_layout, EditField t_field) const -> Rect;
	[[nodiscard]] auto hit(const FormLayout& t_layout, const FormButtons& t_buttons, Vec2 t_point) const -> FormHit;
	[[nodiscard]] auto can_save(const AccountForm& t_form) const -> bool;
	[[nodiscard]] auto cursor(const AccountForm& t_form, FormHit t_hit) const -> CursorKind;

	auto draw(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, const Game& t_game, bool t_region_open, u8 t_alpha) const -> void;
	auto draw_buttons(DrawList* t_draw_list, const AccountForm& t_form, const FormButtons& t_buttons, u8 t_alpha) const -> void;

	auto update_hover(FormHit t_hovered, float t_delta_seconds) -> void;

  private:
	[[nodiscard]] auto input_height() const -> float;
	[[nodiscard]] auto region_width() const -> float;
	[[nodiscard]] auto prefix_width() const -> float;
	[[nodiscard]] auto tile_min_width() const -> float;
	[[nodiscard]] auto tile_height() const -> float;
	[[nodiscard]] auto save_hint_width() const -> float;
	[[nodiscard]] auto hover_amount(FormHit t_hit) const -> float;

	auto draw_head(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, u8 t_alpha) const -> void;
	auto draw_identity(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, u8 t_alpha) const -> void;
	auto draw_avatar(DrawList* t_draw_list, const Account* t_account, Rect t_avatar, RankedGame t_ranked, u8 t_alpha) const -> void;
	auto draw_standing(DrawList* t_draw_list, const Account& t_account, RankedGame t_game, Rect t_line, u8 t_alpha) const -> void;
	auto draw_caption(DrawList* t_draw_list, Rect t_caption, std::string_view t_title, std::string_view t_aside, std::optional<std::string_view> t_problem, bool t_caps_lock, u8 t_alpha) const -> void;
	auto draw_box(DrawList* t_draw_list, Rect t_box, bool t_problem, float t_focus, float t_hovered, u8 t_alpha) const -> void;
	auto draw_riot_id(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, bool t_region_open, u8 t_alpha) const -> void;
	auto draw_field(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, EditField t_field, bool t_live, u8 t_alpha) const -> void;
	auto draw_games(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, bool t_live, u8 t_alpha) const -> void;
	auto draw_remove(DrawList* t_draw_list, const AccountForm& t_form, Rect t_button, u8 t_alpha) const -> void;
	auto draw_save_hint(DrawList* t_draw_list, Rect t_hint, u8 t_alpha) const -> void;

	const Library*  m_library;
	const Settings* m_settings;
	const Fonts*    m_fonts;
	const Assets*   m_assets;

	HoverFades<FormHit> m_hover_fades;
};
