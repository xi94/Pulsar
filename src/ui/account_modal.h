#pragma once

#include <optional>
#include <span>
#include <string_view>

#include "core/enum_array.h"
#include "core/library.h"
#include "login/login_timeline.h"
#include "ui/account_form_view.h"
#include "ui/account_list.h"
#include "ui/commands.h"
#include "ui/controls.h"
#include "ui/hover_fades.h"
#include "ui/list_popup.h"
#include "ui/scrollable.h"
#include "ui/text_input.h"
#include "ui/tooltip.h"
#include "ui/widget.h"

class Assets;
struct Fonts;
class LoginSession;
class Toasts;
namespace os {
class Window;
}
struct Settings;

enum class AfterLogin : u8 {
	SHOW_ACCOUNTS,
	CLOSE,
};

class AccountModal : public Widget {
  public:
	AccountModal(Library* t_library, Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, const os::Window* t_window, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands);

	auto open(u32 t_game) -> void;
	auto close() -> void;
	auto quick_login(u32 t_game, AccountRef t_account, AfterLogin t_after) -> void;
	auto edit_account(AccountRef t_account) -> void;
	auto edit_row(std::optional<u32> t_row) -> void;
	auto delete_row(std::optional<u32> t_row) -> void;
	auto delete_picked() -> void;
	auto undo_delete() -> void;
	auto forget_secrets() -> void;

	auto set_refreshing(bool t_refreshing) -> void
	{
		m_refreshing = t_refreshing;
	}

	[[nodiscard]] auto account_at_row(std::optional<u32> t_row) const -> const Account*;
	[[nodiscard]] auto row_account(std::optional<u32> t_row) const -> std::optional<AccountRef>;

	auto update(float t_delta_seconds) -> void override;
	auto draw(DrawList* t_draw_list) -> void override;

	auto on_pointer_down(Vec2 t_point) -> bool override;
	auto on_pointer_move(Vec2 t_point) -> bool override;
	auto on_pointer_up(Vec2 t_point) -> bool override;
	auto on_right_click(Vec2 t_point) -> bool override;
	auto on_scroll(Vec2 t_point, float t_wheel_delta) -> bool override;
	auto on_key_down(os::Key t_key) -> bool override;
	auto on_char(u32 t_character) -> bool override;

	[[nodiscard]] auto is_blocking() const -> bool override
	{
		return m_open || m_open_amount > 0.01f;
	}

	[[nodiscard]] auto cursor() const -> CursorKind override;

  private:
	enum class Mode : u8 {
		ACCOUNT_LIST,
		LOGIN_PROGRESS,
		EDIT_ACCOUNT,
	};

	enum class HoverTarget : u8 {
		NONE,
		CLOSE,
		BACK,
		ADD,
		SEARCH,
		SYNC,
		PRIMARY,
		CANCEL,
		LOGIN,
		RIOT_ID,
	};

	struct HoverKey {
		HoverTarget target = HoverTarget::NONE;
		u32         row    = 0;

		auto operator==(const HoverKey&) const -> bool = default;
	};

	struct Layout {
		Rect panel;
		Rect inner;
		Rect header;
		Rect main_column;
		Rect footer;
	};

	struct RowText {
		Vec2  name;
		Vec2  details;
		float room;
	};

	struct ListLayout {
		VisibleAccounts accounts;
		float           row_height;
		Rect            area;
		ScrollGeometry  scroll;
	};

	[[nodiscard]] auto floating_panel_size() const -> Vec2;
	[[nodiscard]] auto expanded_form_panel_height(float t_panel_width) const -> float;
	[[nodiscard]] auto is_docked() const -> bool;
	[[nodiscard]] auto panel_rect() const -> Rect;
	[[nodiscard]] auto layout() const -> Layout;
	[[nodiscard]] auto footer_height() const -> float;
	[[nodiscard]] auto shows_profiles() const -> bool;
	[[nodiscard]] auto shows_ranks() const -> bool;
	[[nodiscard]] auto ranked_game() const -> RankedGame;
	[[nodiscard]] auto close_button_rect(Rect t_header) const -> Rect;
	[[nodiscard]] auto back_button_rect(Rect t_header) const -> Rect;

	[[nodiscard]] auto list_layout(const Layout& t_layout) const -> ListLayout;
	[[nodiscard]] auto list_to_screen(const ListLayout& t_list, float t_list_y) const -> float;
	[[nodiscard]] auto pointer_in_list(const ListLayout& t_list, float t_y) const -> float;
	[[nodiscard]] auto row_rect_at(const Layout& t_layout, const ListLayout& t_list, float t_top_in_list) const -> Rect;
	[[nodiscard]] auto row_rect(const Layout& t_layout, const ListLayout& t_list, u32 t_row) const -> Rect;
	[[nodiscard]] auto row_at(const Layout& t_layout, const ListLayout& t_list, Vec2 t_point) const -> std::optional<u32>;
	[[nodiscard]] auto login_button_rect(Rect t_row) const -> Rect;
	[[nodiscard]] auto region_x(Rect t_row) const -> float;
	[[nodiscard]] auto rank_cell_rect(Rect t_row) const -> Rect;
	[[nodiscard]] auto row_text(Rect t_row, const Account& t_account) const -> RowText;
	[[nodiscard]] auto riot_id_link_rect(Rect t_row, const Account& t_account) const -> Rect;
	[[nodiscard]] auto is_row_button_hit(Rect t_row, const Account& t_account, Vec2 t_point) const -> bool;
	[[nodiscard]] auto add_button_rect(Rect t_header) const -> Rect;
	[[nodiscard]] auto sync_label(char (&t_buffer)[48]) const -> std::string_view;
	[[nodiscard]] auto sync_pill_rect(Rect t_footer) const -> Rect;
	[[nodiscard]] auto search_rect(Rect t_header) const -> Rect;
	[[nodiscard]] auto is_search_visible() const -> bool;
	[[nodiscard]] auto lifted_top(const ListLayout& t_list) const -> float;
	[[nodiscard]] auto raised_top(const ListLayout& t_list, u32 t_row) const -> float;
	[[nodiscard]] auto can_select() const -> bool;

	[[nodiscard]] auto primary_button_rect(Rect t_footer) const -> Rect;
	[[nodiscard]] auto cancel_button_rect(Rect t_primary) const -> Rect;
	[[nodiscard]] auto asks_for_permission() const -> bool;
	[[nodiscard]] auto offers_retry() const -> bool;
	[[nodiscard]] auto login_account() const -> const Account*;
	[[nodiscard]] auto shows_login_rank(const Account& t_account) const -> bool;
	[[nodiscard]] auto login_identity_height() const -> float;
	[[nodiscard]] auto login_steps_height(float t_width) const -> float;
	[[nodiscard]] auto login_card_height(float t_width) const -> float;
	[[nodiscard]] auto login_icon_size(const Account& t_account, RankedGame t_ranked) const -> float;
	[[nodiscard]] auto login_message_lines(float t_width, std::span<std::string_view> t_lines) const -> u32;
	[[nodiscard]] auto form_area(Rect t_main) const -> Rect;
	[[nodiscard]] auto form_layout(Rect t_main) const -> FormLayout;
	[[nodiscard]] auto form_height(Rect t_main, const FormLayout& t_form) const -> float;
	[[nodiscard]] auto form_scroll(Rect t_main, const FormLayout& t_form) const -> ScrollGeometry;
	[[nodiscard]] auto form_buttons(Rect t_footer) const -> FormButtons;
	[[nodiscard]] auto form_hit(const Layout& t_layout, Vec2 t_point) const -> FormHit;
	[[nodiscard]] auto field_at(const Layout& t_layout, Vec2 t_point) const -> std::optional<EditField>;

	auto start_form(std::optional<AccountRef> t_account) -> void;
	auto save_form() -> void;
	auto open_region_list() -> void;
	auto reveal_field(EditField t_field) -> void;

	auto request_login(u32 t_game, AccountRef t_account) -> void;
	auto delete_accounts(std::span<const AccountRef> t_accounts) -> void;
	auto refresh_search() -> void;
	auto clear_search() -> void;
	auto reveal_account(AccountRef t_account) -> void;
	auto lift_row(const ListLayout& t_list, u32 t_row, Vec2 t_point) -> void;
	auto drop_row() -> void;
	auto cancel_row_drag() -> void;
	auto scroll_near_edges(const ListLayout& t_list, float t_delta_seconds) -> void;
	auto update_list(float t_delta_seconds) -> void;
	auto update_marquee(const ListLayout& t_list, float t_delta_seconds) -> void;
	auto request_tooltip() -> void;

	auto press_in_list(const Layout& t_layout, Vec2 t_point) -> void;
	auto click_in_list(const Layout& t_layout, Vec2 t_point) -> void;
	auto click_in_form(const Layout& t_layout, Vec2 t_point) -> void;
	auto click_in_login_progress(const Layout& t_layout, Vec2 t_point) -> void;
	auto key_in_list(os::Key t_key) -> void;
	auto key_in_form(os::Key t_key) -> void;
	auto escape() -> void;
	auto leave_login() -> void;

	[[nodiscard]] auto list_cursor(const Layout& t_layout) const -> CursorKind;
	[[nodiscard]] auto hover_key_at(const Layout& t_layout) const -> HoverKey;
	[[nodiscard]] auto list_hover_key(const Layout& t_layout) const -> HoverKey;
	[[nodiscard]] auto hover_amount(HoverTarget t_target, u32 t_row = 0) const -> float;
	[[nodiscard]] auto form_cursor(const Layout& t_layout) const -> CursorKind;

	auto draw_chrome(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_header(DrawList* t_draw_list, Rect t_header, u8 t_alpha) -> void;
	auto draw_header_fade(DrawList* t_draw_list, Rect t_header, u8 t_alpha) const -> void;
	auto draw_header_title(DrawList* t_draw_list, Rect t_header, float t_room, u8 t_alpha) const -> void;
	auto draw_header_tools(DrawList* t_draw_list, Rect t_header, u8 t_alpha) -> void;
	auto draw_account_list(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void;
	auto draw_account_rows(DrawList* t_draw_list, const Layout& t_layout, const ListLayout& t_list, u8 t_alpha) -> void;
	auto draw_account_row(DrawList* t_draw_list, Rect t_row, const Account& t_account, bool t_raised, bool t_selected, float t_hover, u32 t_index, u8 t_alpha) const -> void;
	auto draw_login_progress(DrawList* t_draw_list, Rect t_main, u8 t_alpha) const -> void;
	auto draw_login_identity(DrawList* t_draw_list, float t_center_x, float t_top, float t_room, u8 t_alpha) const -> void;
	auto draw_login_avatar(DrawList* t_draw_list, Rect t_avatar, const Account& t_account, RankedGame t_ranked, u8 t_alpha) const -> void;
	auto draw_login_rank(DrawList* t_draw_list, Rect t_line, RankedGame t_ranked, const QueueRank& t_rank, u8 t_alpha) const -> void;
	auto draw_login_steps(DrawList* t_draw_list, Rect t_area, std::span<const std::string_view> t_lines, u8 t_alpha) const -> void;
	auto draw_form(DrawList* t_draw_list, Rect t_main, u8 t_alpha) -> void;
	auto draw_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void;
	auto draw_list_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void;
	auto draw_login_footer(DrawList* t_draw_list, Rect t_footer, u8 t_alpha) const -> void;

	Library*          m_library;
	Settings*         m_settings;
	const Fonts*      m_fonts;
	const Assets*     m_assets;
	const os::Window* m_window;
	Toasts*           m_toasts;
	LoginSession*     m_session;
	CommandQueue*     m_commands;

	AccountList          m_list;
	HoverFades<HoverKey> m_hover_fades;
	AccountForm          m_form;
	AccountFormView      m_form_view;
	TextInput            m_search;
	Scrollable           m_rows_scroll;
	Scrollable           m_form_scroll;
	Tooltip              m_tooltip;
	ListPopup            m_region_list;

	Mode       m_mode            = Mode::ACCOUNT_LIST;
	AfterLogin m_after_login     = AfterLogin::SHOW_ACCOUNTS;
	bool       m_open            = false;
	float      m_open_amount     = 0.0f;
	bool       m_press_swallowed = false;
	bool       m_refreshing      = false;

	controls::SyncSpin m_sync_spin;
};
