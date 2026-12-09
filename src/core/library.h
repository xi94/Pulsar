#pragma once

#include <optional>
#include <span>
#include <string>
#include <string_view>

#include "core/account_stats.h"
#include "core/secret.h"
#include "core/types.h"

class Texture;

constexpr u32 K_MAX_GAMES             = 16;
constexpr u32 K_MAX_ACCOUNTS_PER_GAME = 32;
constexpr u32 K_MAX_VISIBLE_ACCOUNTS  = K_MAX_GAMES * K_MAX_ACCOUNTS_PER_GAME;

enum class EditField : u8 {
	NOTE,
	USERNAME,
	PASSWORD,
	RIOT_ID,
	RIOT_TAG,
	COUNT,
};

struct Account {
	char         username[64]{};
	char         note[32]{};
	char         password[128]{};
	char         region[8]{};
	char         riot_id[K_RIOT_ID_CAPACITY]{};
	u16          visible_game_mask = 0;
	i64          last_played[K_MAX_GAMES]{};
	u32          order = 0;
	AccountStats stats;

	auto assign(std::string_view t_username, std::string_view t_note, std::string_view t_password) -> void;
	[[nodiscard]] auto visible_games(u32 t_owning_game) const -> u16;
	[[nodiscard]] auto matches(std::string_view t_query) const -> bool;
	[[nodiscard]] auto display_name() const -> std::string_view;
	[[nodiscard]] auto last_played_anywhere() const -> i64;
};

struct Game {
	std::string_view title;
	std::string_view short_title;
	std::string_view launch_product;
	Color            accent{};
	float            banner_focus_y         = 0.0f;
	float            default_banner_focus_y = 0.0f;
	const Texture*   banner                 = nullptr;
	bool             custom_banner          = false;
	const Texture*   icon                   = nullptr;
	const Texture*   muted_icon             = nullptr;
	Account          accounts[K_MAX_ACCOUNTS_PER_GAME]{};
	u32              account_count = 0;
};

struct AccountRef {
	u32 game;
	u32 index;

	auto operator==(const AccountRef&) const -> bool = default;
};

struct VisibleAccounts {
	AccountRef refs[K_MAX_VISIBLE_ACCOUNTS];
	u32        count = 0;

	[[nodiscard]] auto view() const -> std::span<const AccountRef>
	{
		return {refs, count};
	}

	[[nodiscard]] auto row_of(AccountRef t_account) const -> std::optional<u32>;
};

// Orders accounts to be removed from the last place in each game to the first. Removing one then never moves those still to go, and inserting them back in the opposite order puts each where it was.
[[nodiscard]] auto last_used_label(const Account& t_account, u32 t_game, i64 t_now, char (&t_buffer)[48]) -> std::string_view;
auto sort_for_removal(std::span<AccountRef> t_refs) -> void;
auto shift_after_insert(std::optional<AccountRef>* t_ref, AccountRef t_inserted) -> void;
auto shift_after_removal(std::optional<AccountRef>* t_ref, AccountRef t_removed) -> void;

struct AccountDetails {
	std::string_view username;
	std::string_view password;
	std::string_view note;
	std::string_view region;
	std::string_view riot_id;
	u16              visible_games = 0;
};

struct Library {
	Game         games[K_MAX_GAMES];
	u32          game_count = 0;
	u32          next_order = 1;
	SecretString unlisted_games;

	[[nodiscard]] auto add_account(u32 t_game, const Account& t_account) -> std::optional<AccountRef>;
	[[nodiscard]] auto insert_account(AccountRef t_where, const Account& t_account) -> std::optional<AccountRef>;
	[[nodiscard]] auto save_account(std::optional<AccountRef> t_editing, u32 t_game, const AccountDetails& t_details) -> std::optional<AccountRef>;
	auto remove_account(AccountRef t_ref) -> void;
	// Takes the rows out, keeping their order, and puts them back together starting at t_insert among the rows that are left.
	auto move_visible_accounts(u32 t_game, std::span<const u32> t_rows, u32 t_insert) -> void;
	auto order_visible_accounts(std::span<const AccountRef> t_sequence) -> void;
	auto number_unordered_accounts() -> void;
	auto wipe_accounts() -> void;

	[[nodiscard]] auto visible_accounts(u32 t_game) const -> VisibleAccounts;
	[[nodiscard]] auto visible_accounts(u32 t_game, std::string_view t_query) const -> VisibleAccounts;
	[[nodiscard]] auto visible_account_count(u32 t_game) const -> u32;
	[[nodiscard]] auto visible_account(u32 t_game, u32 t_row) const -> std::optional<AccountRef>;

	[[nodiscard]] auto account(AccountRef t_ref) -> Account*
	{
		return &games[t_ref.game].accounts[t_ref.index];
	}

	[[nodiscard]] auto account(AccountRef t_ref) const -> const Account*
	{
		return &games[t_ref.game].accounts[t_ref.index];
	}

	[[nodiscard]] auto find_account(AccountRef t_ref) -> Account*;
	[[nodiscard]] auto find_account(AccountRef t_ref) const -> const Account*;
};
