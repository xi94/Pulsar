#include "core/library.h"

#include <algorithm>
#include <bitset>
#include <cassert>
#include <cstddef>
#include <ranges>
#include <span>
#include <vector>

#include <sodium.h>

#include "core/str.h"

auto Account::assign(std::string_view t_username, std::string_view t_note, std::string_view t_password) -> void
{
	Account kept{
		.visible_game_mask = visible_game_mask,
		.order             = order,
		.stats             = stats,
	};
	std::ranges::copy(last_played, kept.last_played);

	sodium_memzero(password, sizeof(password));
	*this = kept;

	copy_to(t_username, username);
	copy_to(t_note, note);
	copy_to(t_password, password);
}

auto Account::visible_games(u32 t_owning_game) const -> u16
{
	return visible_game_mask != 0 ? visible_game_mask : static_cast<u16>(1u << t_owning_game);
}

auto Account::matches(std::string_view t_query) const -> bool
{
	const auto contains = [t_query](std::string_view t_text) { return find_ignoring_case(t_text, t_query) != std::string_view::npos; };

	return contains(username) || contains(note) || contains(region) || contains(riot_id);
}

auto Account::display_name() const -> std::string_view
{
	return note[0] != '\0' ? std::string_view{note} : std::string_view{username};
}

auto VisibleAccounts::row_of(AccountRef t_account) const -> std::optional<u32>
{
	const std::span<const AccountRef> shown = view();
	const auto                        found = std::ranges::find(shown, t_account);
	if (found == shown.end()) return std::nullopt;

	return static_cast<u32>(found - shown.begin());
}

auto Library::add_account(u32 t_game, const Account& t_account) -> std::optional<AccountRef>
{
	Game* game = &games[t_game];
	if (game->account_count >= K_MAX_ACCOUNTS_PER_GAME) return std::nullopt;

	Account* added = &game->accounts[game->account_count];
	*added         = t_account;
	added->order   = next_order;

	next_order += 1;
	game->account_count += 1;

	return AccountRef{t_game, game->account_count - 1};
}

auto Library::save_account(std::optional<AccountRef> t_editing, u32 t_game, const AccountDetails& t_details) -> std::optional<AccountRef>
{
	if (t_editing) {
		Account*   account       = this->account(*t_editing);
		const bool same_identity = t_details.riot_id == account->riot_id && t_details.region == account->region;

		account->assign(t_details.username, t_details.note, t_details.password);
		copy_to(t_details.region, account->region);
		copy_to(t_details.riot_id, account->riot_id);

		if (!same_identity) {
			account->stats = AccountStats{};
		}

		account->visible_game_mask = t_details.visible_games;

		return t_editing;
	}

	Account account{.visible_game_mask = t_details.visible_games};
	account.assign(t_details.username, t_details.note, t_details.password);
	copy_to(t_details.region, account.region);
	copy_to(t_details.riot_id, account.riot_id);

	const std::optional<AccountRef> added = add_account(t_game, account);
	sodium_memzero(&account, sizeof(account));

	return added;
}

auto Library::insert_account(AccountRef t_where, const Account& t_account) -> std::optional<AccountRef>
{
	Game* game = &games[t_where.game];
	if (game->account_count >= K_MAX_ACCOUNTS_PER_GAME) return std::nullopt;

	const u32                index = std::min(t_where.index, game->account_count);
	const std::span<Account> grown{game->accounts, game->account_count + 1};
	std::shift_right(grown.begin() + index, grown.end(), 1);

	game->accounts[index] = t_account;
	game->account_count += 1;

	return AccountRef{t_where.game, index};
}

auto Library::remove_account(AccountRef t_ref) -> void
{
	Game* game = &games[t_ref.game];
	assert(t_ref.index < game->account_count);

	const std::span<Account> accounts{game->accounts, game->account_count};
	std::shift_left(accounts.begin() + t_ref.index, accounts.end(), 1);

	game->account_count -= 1;
	sodium_memzero(&game->accounts[game->account_count], sizeof(Account));
}

auto Library::move_visible_accounts(u32 t_game, std::span<const u32> t_rows, u32 t_insert) -> void
{
	const VisibleAccounts visible = visible_accounts(t_game);

	std::bitset<K_MAX_VISIBLE_ACCOUNTS> taken;
	for (const u32 row : t_rows) {
		if (row < visible.count) {
			taken.set(row);
		}
	}

	if (taken.none()) return;

	std::vector<AccountRef> block;
	std::vector<AccountRef> sequence;

	for (const u32 i : std::views::iota(0u, visible.count)) {
		(taken[i] ? block : sequence).push_back(visible.refs[i]);
	}

	const auto insert = static_cast<std::ptrdiff_t>(std::min<usize>(t_insert, sequence.size()));
	sequence.insert(sequence.begin() + insert, block.begin(), block.end());

	order_visible_accounts(sequence);
}

auto Library::order_visible_accounts(std::span<const AccountRef> t_sequence) -> void
{
	std::vector<u32> orders(t_sequence.size());
	std::ranges::transform(t_sequence, orders.begin(), [this](AccountRef t_ref) { return account(t_ref)->order; });
	std::ranges::sort(orders);

	for (const usize i : std::views::iota(usize{0}, t_sequence.size())) {
		account(t_sequence[i])->order = orders[i];
	}
}

auto Library::number_unordered_accounts() -> void
{
	u32 highest = 0;
	for (const Game& game : std::span{games, game_count}) {
		for (const u32 i : std::views::iota(0u, game.account_count)) {
			highest = std::max(highest, game.accounts[i].order);
		}
	}

	next_order = highest + 1;

	for (Game& game : std::span{games, game_count}) {
		for (const u32 i : std::views::iota(0u, game.account_count)) {
			if (game.accounts[i].order == 0) {
				game.accounts[i].order = next_order;
				next_order += 1;
			}
		}
	}
}

auto Library::wipe_accounts() -> void
{
	for (Game& game : std::span{games, game_count}) {
		sodium_memzero(game.accounts, sizeof(game.accounts));
		game.account_count = 0;
	}

	sodium_memzero(unlisted_games.data(), unlisted_games.size());
	unlisted_games.clear();
}

auto Library::visible_accounts(u32 t_game) const -> VisibleAccounts
{
	VisibleAccounts visible;
	if (t_game >= game_count) return visible;

	const u16 target_bit = static_cast<u16>(1u << t_game);

	for (const u32 game : std::views::iota(0u, game_count)) {
		for (const u32 i : std::views::iota(0u, games[game].account_count)) {
			if ((games[game].accounts[i].visible_games(game) & target_bit) == 0) continue;

			visible.refs[visible.count] = AccountRef{game, i};
			visible.count += 1;
		}
	}

	const auto list_order = [this](AccountRef t_a, AccountRef t_b) {
		const Account* a = account(t_a);
		const Account* b = account(t_b);

		if (a->order != b->order) return a->order < b->order;
		if (t_a.game != t_b.game) return t_a.game < t_b.game;

		return t_a.index < t_b.index;
	};

	std::ranges::sort(std::span{visible.refs, visible.count}, list_order);

	return visible;
}

auto Library::visible_accounts(u32 t_game, std::string_view t_query) const -> VisibleAccounts
{
	VisibleAccounts visible = visible_accounts(t_game);
	if (t_query.empty()) return visible;

	const auto misses_query = [this, t_query](AccountRef t_account) { return !account(t_account)->matches(t_query); };
	const auto removed      = std::ranges::remove_if(std::span{visible.refs, visible.count}, misses_query);
	visible.count -= static_cast<u32>(removed.size());

	return visible;
}

auto Library::visible_account_count(u32 t_game) const -> u32
{
	const u16 bit   = static_cast<u16>(1u << t_game);
	u32       count = 0;

	for (const u32 game : std::views::iota(0u, game_count)) {
		const std::span<const Account> accounts{games[game].accounts, games[game].account_count};
		const auto                     shows_here = [bit, game](const Account& t_account) { return (t_account.visible_games(game) & bit) != 0; };

		count += static_cast<u32>(std::ranges::count_if(accounts, shows_here));
	}

	return count;
}

auto Library::find_account(AccountRef t_ref) -> Account*
{
	if (t_ref.game >= game_count || t_ref.index >= games[t_ref.game].account_count) return nullptr;

	return account(t_ref);
}

auto Library::find_account(AccountRef t_ref) const -> const Account*
{
	if (t_ref.game >= game_count || t_ref.index >= games[t_ref.game].account_count) return nullptr;

	return account(t_ref);
}

auto Library::visible_account(u32 t_game, u32 t_row) const -> std::optional<AccountRef>
{
	const VisibleAccounts visible = visible_accounts(t_game);
	if (t_row >= visible.count) return std::nullopt;

	return visible.refs[t_row];
}

auto Account::last_played_anywhere() const -> i64
{
	return std::ranges::max(last_played);
}

auto last_used_label(const Account& t_account, u32 t_game, i64 t_now, char (&t_buffer)[48]) -> std::string_view
{
	const i64 played = t_account.last_played[t_game];
	if (played == 0) return {};

	char                   relative[32];
	const std::string_view when = relative_time(played, t_now, relative);

	if (t_account.note[0] != '\0') return format_into(t_buffer, "{}", when);

	return format_into(t_buffer, "Last used {}", when);
}

auto sort_for_removal(std::span<AccountRef> t_refs) -> void
{
	std::ranges::sort(t_refs, [](AccountRef t_a, AccountRef t_b) { return t_a.game != t_b.game ? t_a.game > t_b.game : t_a.index > t_b.index; });
}

auto shift_after_insert(std::optional<AccountRef>* t_ref, AccountRef t_inserted) -> void
{
	if (!t_ref->has_value()) return;

	AccountRef* ref = &t_ref->value();
	if (ref->game == t_inserted.game && ref->index >= t_inserted.index) {
		ref->index += 1;
	}
}

auto shift_after_removal(std::optional<AccountRef>* t_ref, AccountRef t_removed) -> void
{
	if (!t_ref->has_value() || t_ref->value().game != t_removed.game) return;

	AccountRef* ref = &t_ref->value();
	if (ref->index == t_removed.index) {
		t_ref->reset();
	} else if (ref->index > t_removed.index) {
		ref->index -= 1;
	}
}
