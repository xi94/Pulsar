#pragma once

#include <optional>
#include <string_view>

#include "core/enum_array.h"
#include "core/library.h"
#include "ui/account_list.h"

class Assets;
class DrawList;
struct Fonts;
struct Settings;

enum class FormShape : u8 {
	SHEET,
	PANEL,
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
	Rect                       avatar;
	Rect                       identity;
	Rect                       close;
	Rect                       riot_id_box;
	Rect                       hash;
	Rect                       region;
	Rect                       hint;
	Rect                       sign_in_title;
	EnumArray<EditField, Rect> labels;
	EnumArray<EditField, Rect> fields;
	Rect                       reveal;
	Rect                       show_in_label;
	Rect                       games[K_MAX_GAMES];
	bool                       has_games;
	float                      bottom;
};

struct FormButtons {
	Rect remove;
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

	auto draw(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, const Game& t_game, Vec2 t_mouse, bool t_region_open, u8 t_alpha) const -> void;
	auto draw_buttons(DrawList* t_draw_list, const AccountForm& t_form, const FormButtons& t_buttons, Vec2 t_mouse, u8 t_alpha) const -> void;

  private:
	struct BoxLook {
		Color label;
		Color border;
		bool  glows;
	};

	[[nodiscard]] auto input_height() const -> float;
	[[nodiscard]] auto region_width() const -> float;
	[[nodiscard]] auto tile_min_width() const -> float;
	[[nodiscard]] auto tile_height() const -> float;
	[[nodiscard]] auto box_look(bool t_problem, bool t_active, bool t_hovered) const -> BoxLook;

	auto draw_identity(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, const Game& t_game, Vec2 t_mouse, u8 t_alpha) const -> void;
	auto draw_standing(DrawList* t_draw_list, const Account& t_account, RankedGame t_game, Rect t_line, u8 t_alpha) const -> void;
	auto draw_label(DrawList* t_draw_list, Rect t_label, std::string_view t_text, Color t_color, std::optional<std::string_view> t_problem, bool t_caps_lock, u8 t_alpha) const -> void;
	auto draw_riot_id(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, Vec2 t_mouse, bool t_region_open, u8 t_alpha) const -> void;
	auto draw_segment_wash(DrawList* t_draw_list, Rect t_segment, CornerRadii t_corners, Color t_color, u8 t_alpha) const -> void;
	auto draw_field(DrawList* t_draw_list, AccountForm* t_form, const FormLayout& t_layout, EditField t_field, Vec2 t_mouse, bool t_live, u8 t_alpha) const -> void;
	auto draw_games(DrawList* t_draw_list, const AccountForm& t_form, const FormLayout& t_layout, Vec2 t_mouse, bool t_live, u8 t_alpha) const -> void;

	const Library*  m_library;
	const Settings* m_settings;
	const Fonts*    m_fonts;
	const Assets*   m_assets;
};
