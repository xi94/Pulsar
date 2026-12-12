#pragma once

#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <vector>

#include "core/enum_array.h"
#include "core/library.h"
#include "ui/account_form_view.h"
#include "ui/hover_fades.h"
#include "ui/account_list.h"
#include "ui/commands.h"
#include "ui/controls.h"
#include "ui/list_popup.h"
#include "ui/scrollable.h"
#include "ui/text_input.h"
#include "ui/tooltip.h"

class Assets;
class DrawList;
struct Fonts;
class LoginSession;
struct Settings;
class Toasts;
enum class Asset : u8;

class LibraryView {
  public:
	LibraryView(Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands);

	auto show_game(std::optional<u32> t_game) -> void;
	auto set_arrangement(AccountArrangement t_arrangement) -> void;
	auto update(float t_delta_seconds) -> void;
	auto draw_backdrop(DrawList* t_draw_list, u8 t_alpha) const -> void;
	auto draw(DrawList* t_draw_list, u8 t_alpha) -> void;

	auto on_pointer_down(Vec2 t_point) -> void;
	auto on_pointer_move(Vec2 t_point) -> bool;
	auto on_pointer_up(Vec2 t_point) -> bool;
	auto on_right_click(Vec2 t_point) -> void;
	auto on_scroll(float t_wheel_delta) -> void;
	auto on_key_down(os::Key t_key) -> bool;
	auto on_char(u32 t_character) -> bool;
	auto cancel_press() -> void;
	auto unfocus() -> void;

	auto edit(AccountRef t_account) -> void;
	auto delete_account(AccountRef t_account) -> void;
	auto delete_picked() -> void;
	auto undo_delete() -> void;
	auto forget_secrets() -> void;
	auto reposition_banner() -> void;

	auto set_refreshing(bool t_refreshing) -> void
	{
		m_refreshing = t_refreshing;
	}

	[[nodiscard]] auto toolbar_top(float t_pane_top) const -> float;
	[[nodiscard]] auto sample_height() const -> float;
	auto draw_sample(DrawList* t_draw_list, Rect t_area, u8 t_alpha) const -> void;
	auto draw_art(DrawList* t_draw_list, const Game& t_game, Rect t_art, float t_amount) const -> void;
	[[nodiscard]] auto shown_game() const -> const Game*;
	[[nodiscard]] auto cursor() const -> CursorKind;

	Rect m_bounds{};
	Rect m_art_bounds{};
	Vec2 m_mouse{-1.0f, -1.0f};

  private:
	enum class Target : u8 {
		NONE,
		ROW,
		EDIT,
		LOGIN,
		ADD_RIOT_ID,
		ADD,
		SYNC,
		SEARCH,
		SEARCH_CLEAR,
		RANK_FILTER,
		REGION_FILTER,
		SORT_FILTER,
		CARDS_VIEW,
		LIST_VIEW,
		COLUMN,
		CLEAR_FILTERS,
		SCRIM,
		DIALOG,
		BANNER,
		BANNER_DONE,
		BANNER_CANCEL,
		COUNT,
	};

	enum class FilterMenu : u8 {
		NONE,
		RANK,
		REGION,
		SORT,
	};

	struct Hit {
		Target  target = Target::NONE;
		u32     index  = 0;
		FormHit form{};

		auto operator==(const Hit&) const -> bool = default;
	};

	struct TargetKey {
		Target target = Target::NONE;
		u32    index  = 0;

		auto operator==(const TargetKey&) const -> bool = default;
	};

	struct Columns {
		float avatar;
		float account;
		float account_width;
		float rank;
		float rank_width;
		float win_rate;
		float win_rate_width;
		float region;
		float region_width;
		float played;
		float played_width;
		float actions;
		bool  show_avatar;
		bool  show_rank;
		bool  show_win_rate;
		bool  show_region;
		bool  show_played;
	};

	struct MeasuredWidths {
		std::optional<u32> fonts_generation;
		float              rank_lines = 0.0f;
		float              win_rate   = 0.0f;
		float              region     = 0.0f;
		float              played     = 0.0f;
	};

	struct Layout {
		Rect     header;
		Vec2     title_baseline;
		Rect     add;
		Rect     sync;
		Rect     banner_done;
		Rect     banner_cancel;
		float    banner_hint_x;
		Rect     search;
		Rect     rank_filter;
		Rect     region_filter;
		Rect     sort_filter;
		Rect     cards_view;
		Rect     list_view;
		Rect     table;
		Rect     labels;
		Rect     rows_area;
		float    slots_x;
		SlotGrid grid;
		Vec2     slot_size;
		Columns  columns;
	};

	struct CardParts {
		Rect avatar;
		Rect name;
		Rect sub;
		Rect standing;
		Rect login;
		Rect region;
		Rect edit;
	};

	struct CardStage {
		float icon;
		float height;
		float center;
	};

	struct RowActions {
		Rect edit;
		Rect login;
	};

	struct BannerEdit {
		u32                  game;
		float                original;
		std::optional<float> grab_y;
		float                grab_focus = 0.0f;
	};

	struct DialogParts {
		Rect        dialog;
		Rect        body;
		Rect        footer;
		FormLayout  form;
		FormButtons buttons;
	};

	[[nodiscard]] static auto is_row_target(Target t_target) -> bool;
	[[nodiscard]] static auto filter_target(FilterMenu t_menu) -> Target;
	[[nodiscard]] auto hover_amount(Target t_target, u32 t_index = 0) const -> float;
	[[nodiscard]] auto content_top(float t_pane_top) const -> float;
	[[nodiscard]] auto layout() const -> Layout;
	[[nodiscard]] auto ranked_game() const -> RankedGame;
	[[nodiscard]] auto shows_profiles() const -> bool;
	[[nodiscard]] auto shows_ranks() const -> bool;
	[[nodiscard]] auto sync_label(char (&t_buffer)[48]) const -> std::string_view;
	[[nodiscard]] auto shows_cards() const -> bool;
	[[nodiscard]] auto is_filtered() const -> bool;
	[[nodiscard]] auto art_rect() const -> Rect;
	[[nodiscard]] auto sample_head_height() const -> float;
	[[nodiscard]] auto filter_label(FilterMenu t_menu, char (&t_buffer)[48]) const -> std::string_view;
	[[nodiscard]] auto filter_width(FilterMenu t_menu) const -> float;
	[[nodiscard]] auto measured_widths() const -> const MeasuredWidths&;
	[[nodiscard]] auto columns(float t_row_width) const -> Columns;
	[[nodiscard]] auto card_stage() const -> CardStage;
	[[nodiscard]] auto card_min_width() const -> float;
	[[nodiscard]] auto card_height() const -> float;
	[[nodiscard]] auto card_parts(Rect t_card) const -> CardParts;
	[[nodiscard]] auto row_actions(const Layout& t_layout, Rect t_row) const -> RowActions;
	[[nodiscard]] auto first_row_y(const Layout& t_layout) const -> float;
	[[nodiscard]] auto pointer_in_list(const Layout& t_layout, Vec2 t_point) const -> Vec2;
	[[nodiscard]] auto lifted_position(const Layout& t_layout) const -> Vec2;
	[[nodiscard]] auto riot_id_link_rect(const Layout& t_layout, Rect t_slot, const Account& t_account) const -> Rect;
	[[nodiscard]] auto form_shown() const -> bool;
	[[nodiscard]] auto dialog_parts() const -> DialogParts;
	[[nodiscard]] auto dialog_scroll(const DialogParts& t_parts) const -> ScrollGeometry;
	[[nodiscard]] auto row_rect(const Layout& t_layout, const VisibleAccounts& t_accounts, u32 t_row) const -> Rect;
	[[nodiscard]] auto dragged_rect(const Layout& t_layout, u32 t_row) const -> Rect;
	[[nodiscard]] auto slot_at(const Layout& t_layout, Vec2 t_slot) const -> Rect;
	[[nodiscard]] auto content_height(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> float;
	[[nodiscard]] auto scroll_geometry(const Layout& t_layout, const VisibleAccounts& t_accounts) const -> ScrollGeometry;
	[[nodiscard]] auto marquee_area(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto clear_filters_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto hit_at(Vec2 t_point) const -> Hit;
	[[nodiscard]] auto toolbar_hit(const Layout& t_layout, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto column_hit(const Layout& t_layout, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto row_hit(const Layout& t_layout, Rect t_row, AccountRef t_account, u32 t_index, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto row_entrance(u32 t_row) const -> float;
	[[nodiscard]] auto can_select() const -> bool;

	auto click_target(Hit t_hit) -> void;
	[[nodiscard]] auto banner_focus_per_pixel() const -> float;
	auto set_banner_focus(float t_focus_y) -> void;
	auto finish_banner_edit(bool t_keep) -> void;
	auto press_in_banner_edit(Vec2 t_point) -> void;
	auto release_in_banner_edit(Vec2 t_point) -> void;
	[[nodiscard]] auto banner_edit_cursor() const -> CursorKind;
	auto click_form(FormHit t_hit) -> void;
	auto request_login(AccountRef t_account) -> void;
	auto open_form(std::optional<AccountRef> t_account) -> void;
	auto close_form(bool t_animated) -> void;
	auto save_form() -> void;
	auto delete_accounts(std::span<const AccountRef> t_accounts) -> void;
	auto focus_search(bool t_focused) -> void;
	auto open_region_list() -> void;
	auto open_filter_menu(FilterMenu t_menu) -> void;
	auto choose_from_menu(u32 t_item) -> void;
	auto choose_sort(AccountSort t_sort) -> void;
	auto clear_filters() -> void;
	auto refresh_view(const VisibleAccounts& t_before) -> void;
	auto refresh_search() -> void;
	auto reveal_row(AccountRef t_account) -> void;
	auto reveal_field(EditField t_field) -> void;
	auto lift_row(u32 t_row, Vec2 t_point) -> void;
	auto drop_row() -> void;
	auto cancel_drag() -> void;
	auto update_drag(float t_delta_seconds) -> void;
	auto update_marquee(float t_delta_seconds) -> void;
	auto update_tooltip(const Layout& t_layout) -> void;
	auto scroll_near_edges(const Layout& t_layout, const VisibleAccounts& t_accounts, float t_delta_seconds) -> void;

	[[nodiscard]] auto open_menu() -> ListPopup*;
	[[nodiscard]] auto menu_anchor(const Layout& t_layout) const -> Rect;

	auto draw_header(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void;
	auto draw_search(DrawList* t_draw_list, Rect t_search, u8 t_alpha) -> void;
	auto draw_toolbar(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void;
	auto draw_filter(DrawList* t_draw_list, Rect t_rect, FilterMenu t_menu, u8 t_alpha) const -> void;
	auto draw_view_button(DrawList* t_draw_list, Rect t_rect, Asset t_icon, bool t_on, u8 t_alpha) const -> void;
	auto draw_banner_edit(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_labels(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_slot(DrawList* t_draw_list, const Layout& t_layout, Rect t_slot, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void;
	auto draw_row(DrawList* t_draw_list, const Layout& t_layout, Rect t_row, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void;
	auto draw_card(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void;
	auto draw_card_standing(DrawList* t_draw_list, const Layout& t_layout, Rect t_card, Rect t_area, const Account& t_account, u32 t_index, u8 t_alpha) const -> void;
	auto draw_rank_block(DrawList* t_draw_list, Rect t_area, float t_emblem_size, const Account& t_account, u8 t_alpha) const -> void;
	auto draw_win_rate_block(DrawList* t_draw_list, Rect t_area, const Account& t_account, bool t_right_aligned, u8 t_alpha) const -> void;
	auto draw_login_button(DrawList* t_draw_list, Rect t_button, float t_hover, u8 t_alpha) const -> void;
	auto draw_tool(DrawList* t_draw_list, Rect t_tool, Asset t_icon, Color t_ink, float t_hover, u8 t_alpha) const -> void;
	auto draw_slot_highlights(DrawList* t_draw_list, Rect t_slot, float t_radius, AccountRef t_account, u32 t_index, bool t_raised, u8 t_alpha) const -> void;
	auto draw_accounts(DrawList* t_draw_list, const Layout& t_layout, const VisibleAccounts& t_accounts, u8 t_game_alpha, u8 t_alpha) const -> void;
	auto draw_dialog(DrawList* t_draw_list, u8 t_alpha) -> void;
	auto draw_message(DrawList* t_draw_list, const Layout& t_layout, std::string_view t_title, std::string_view t_hint, bool t_clear_button, u8 t_alpha) const -> void;

	Library*        m_library;
	const Settings* m_settings;
	const Fonts*    m_fonts;
	const Assets*   m_assets;
	Toasts*         m_toasts;
	LoginSession*   m_session;
	CommandQueue*   m_commands;

	AccountList     m_list;
	AccountForm     m_form;
	AccountFormView m_form_view;
	TextInput       m_search;
	Scrollable      m_scroll;
	Scrollable      m_dialog_scroll;
	ListPopup       m_region_list;
	ListPopup       m_rank_menu;
	ListPopup       m_choice_menu;
	Tooltip         m_tooltip;

	FilterMenu                    m_menu = FilterMenu::NONE;
	std::vector<std::string_view> m_menu_items;
	std::vector<RankTier>         m_menu_tiers;
	std::vector<std::string>      m_menu_regions;

	AccountArrangement m_arrangement = AccountArrangement::CARDS;

	float                   m_appear          = 0.0f;
	float                   m_game_appear     = 0.0f;
	float                   m_art_appear      = 0.0f;
	float                   m_ranked_controls = 0.0f;
	std::optional<float>    m_table_extent;
	std::optional<u32>      m_leaving_game;
	float                   m_leaving_art = 0.0f;
	std::optional<SlotGrid> m_shown_grid;
	mutable MeasuredWidths  m_widths;
	Hit                     m_pressed;
	Hit                     m_hovered;

	HoverFades<TargetKey> m_target_fades;

	std::optional<AccountRef> m_flash_account;
	float                     m_flash = 0.0f;

	bool               m_refreshing = false;
	controls::SyncSpin m_sync_spin;

	bool  m_form_open   = false;
	float m_form_amount = 0.0f;

	std::optional<BannerEdit> m_banner_edit;
};
