#pragma once

#include <expected>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <vector>

#include "core/enum_array.h"
#include "core/library.h"
#include "core/settings.h"
#include "ui/commands.h"
#include "ui/glide.h"
#include "ui/row_selection.h"
#include "ui/text_input.h"

class LoginSession;
class Toasts;

struct AccountView {
	AccountSort             sort = AccountSort::YOUR_ORDER;
	std::optional<RankTier> tier;
	char                    region[sizeof(Account::region)]{};
};

class AccountList {
  public:
	AccountList(Library* t_library, LoginSession* t_session, Toasts* t_toasts, CommandType t_undo_command);

	[[nodiscard]] auto has_game() const -> bool;
	[[nodiscard]] auto rows() const -> VisibleAccounts;
	auto set_query(std::string_view t_query) -> bool;
	[[nodiscard]] auto shows_every_account() const -> bool;
	[[nodiscard]] auto can_reorder() const -> bool;
	auto keep_shown_order() -> void;
	[[nodiscard]] auto region_codes() const -> std::vector<std::string_view>;
	[[nodiscard]] auto shown_tiers() const -> std::vector<RankTier>;

	[[nodiscard]] auto lifted_position(Vec2 t_pointer_in_list) const -> Vec2;
	[[nodiscard]] auto block_offset(u32 t_lifted_row, const SlotGrid& t_grid) const -> Vec2;
	[[nodiscard]] auto lifted_scale() const -> float;
	auto lift(const VisibleAccounts& t_rows, u32 t_row, Vec2 t_pointer_in_list, const SlotGrid& t_grid) -> void;
	auto drop(Vec2 t_lifted_position, const SlotGrid& t_grid) -> void;
	auto cancel_drag(Vec2 t_lifted_position, const SlotGrid& t_grid) -> void;
	auto update_motion(u32 t_row_count, Vec2 t_lifted_position, const SlotGrid& t_grid, float t_delta_seconds) -> void;
	auto ease_hover(std::optional<u32> t_hovered_row, u32 t_row_count, float t_delta_seconds) -> void;
	auto slide_from(const VisibleAccounts& t_before, const SlotGrid& t_grid) -> void;
	auto reflow(u32 t_row_count, const SlotGrid& t_from, const SlotGrid& t_to) -> void;
	auto reset_motion() -> void;

	[[nodiscard]] auto select_with_modifiers(u32 t_row) -> bool;
	auto select_accounts(std::span<const AccountRef> t_accounts) -> void;

	// The returned spans point into the list and last until its next call.
	auto delete_accounts(std::span<const AccountRef> t_accounts) -> std::span<const AccountRef>;
	auto take_picked() -> std::span<const AccountRef>;
	auto undo_delete() -> std::span<const AccountRef>;
	auto forget_deleted_without_undo() -> void;
	auto forget_deleted() -> void;
	auto forget_secrets() -> void;

	std::optional<u32> m_game;
	char               m_query[K_TEXT_INPUT_CAPACITY]{};
	AccountView        m_view;
	RowDrag            m_drag;
	RowSelection       m_selection;
	RowSet             m_raised;
	Glide              m_offsets[K_MAX_VISIBLE_ACCOUNTS]{};
	float              m_hover[K_MAX_VISIBLE_ACCOUNTS]{};
	float              m_arriving[K_MAX_VISIBLE_ACCOUNTS]{};
	float              m_lift = 0.0f;

  private:
	struct DeletedAccount {
		Account    account;
		AccountRef position;
	};

	Library*      m_library;
	LoginSession* m_session;
	Toasts*       m_toasts;
	CommandType   m_undo_command;

	std::vector<DeletedAccount> m_deleted;
	AccountRef                  m_changed[K_MAX_VISIBLE_ACCOUNTS]{};
	AccountRef                  m_picked[K_MAX_VISIBLE_ACCOUNTS]{};
};

enum class RemovePress : u8 {
	ARMED,
	CONFIRMED,
};

enum class SaveProblem : u8 {
	MISSING_FIELDS,
	INVALID_RIOT_ID,
	NO_ROOM,
};

class AccountForm {
  public:
	AccountForm();

	auto start(const Library& t_library, std::optional<AccountRef> t_account, u32 t_game, bool t_asks_riot_id) -> void;
	auto clear() -> void;

	[[nodiscard]] auto focused_field() const -> std::optional<EditField>;
	auto focus(std::optional<EditField> t_field) -> void;
	[[nodiscard]] auto next_field(bool t_backwards) const -> EditField;
	[[nodiscard]] auto field_order() const -> std::span<const EditField>;
	[[nodiscard]] auto is_selecting_text() const -> bool;
	auto end_text_selection() -> bool;
	auto update(float t_delta_seconds) -> void;

	[[nodiscard]] auto is_only_game(u32 t_game) const -> bool;
	auto toggle_game(u32 t_game) -> void;
	auto choose_region(u32 t_index) -> void;
	auto toggle_password_shown() -> void;
	[[nodiscard]] auto press_remove() -> RemovePress;
	[[nodiscard]] auto remove_fuse() const -> float;
	auto type(u32 t_character) -> void;

	[[nodiscard]] auto riot_id() const -> std::string;

	[[nodiscard]] auto has_changes(const Library& t_library) const -> bool;
	[[nodiscard]] static auto is_required(EditField t_field) -> bool;
	[[nodiscard]] auto field_problem(EditField t_field) const -> std::optional<std::string_view>;
	[[nodiscard]] auto region_problem() const -> std::optional<std::string_view>;
	[[nodiscard]] auto save(Library* t_library, u32 t_game) -> std::expected<AccountRef, SaveProblem>;

	EnumArray<EditField, TextInput> m_fields{};
	char                            m_region[sizeof(Account::region)]{};
	u16                             m_visible_mask  = 0;
	bool                            m_show_required = false;
	bool                            m_riot_id_shown = true;
	std::optional<AccountRef>       m_account;

  private:
	auto split_riot_id() -> void;

	float m_remove_armed_seconds = 0.0f;
};
