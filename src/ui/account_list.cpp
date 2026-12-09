#include "ui/account_list.h"

#include <algorithm>
#include <bit>
#include <cctype>
#include <iterator>
#include <ranges>

#include <sodium.h>

#include "core/animation.h"
#include "core/str.h"
#include "core/regions.h"
#include "core/settings.h"
#include "os/input.h"
#include "ui/account_badges.h"
#include "ui/login_session.h"
#include "ui/toasts.h"

namespace {
constexpr float K_LIFT_EASE_RATE         = 16.0f;
constexpr float K_LIFT_GROWTH            = 0.015f;
constexpr float K_HOVER_EASE_RATE        = 20.0f;
constexpr float K_ARRIVE_SECONDS         = 0.25f;
constexpr float K_UNDO_SECONDS           = 6.0f;
constexpr float K_REMOVE_CONFIRM_SECONDS = 3.0f;

constexpr u32                       K_RIOT_ID_LENGTH = sizeof(Account::riot_id) - 1;
constexpr EnumArray<EditField, u32> K_FIELD_LENGTHS{{sizeof(Account::note) - 1, sizeof(Account::username) - 1, sizeof(Account::password) - 1, K_RIOT_ID_LENGTH, K_RIOT_ID_LENGTH}};
constexpr EditField                 K_FIELD_ORDER[]{EditField::USERNAME, EditField::PASSWORD, EditField::RIOT_ID, EditField::RIOT_TAG, EditField::NOTE};
constexpr EditField                 K_SIGN_IN_ORDER[]{EditField::USERNAME, EditField::PASSWORD, EditField::NOTE};
constexpr std::string_view          K_REQUIRED_NOTICE  = "Required";
constexpr std::string_view          K_RIOT_ID_NOTICE   = "Add the name and tag";
constexpr std::string_view          K_REGION_NOTICE    = "Pick a region";
constexpr std::string_view          K_NAME_PLACEHOLDER = "Name";
constexpr std::string_view          K_TAG_PLACEHOLDER  = "Tag";
constexpr u32                       K_TAG_SEPARATOR    = '#';

constexpr i64 K_LOWEST_DIVISION = 4;
constexpr i64 K_DIVISION_STEPS  = 8;
constexpr i64 K_LP_STEPS        = 10000;
constexpr i64 K_NO_STANDING     = -1;

[[nodiscard]] auto shown_tier(const Account& t_account, RankedGame t_game) -> RankTier
{
	if (account_badges::standing(t_account, t_game) != account_badges::Standing::RANKED) return RankTier::UNRANKED;

	return t_account.stats.main_rank(t_game).tier;
}

[[nodiscard]] auto rank_score(const Account& t_account, RankedGame t_game) -> i64
{
	if (shown_tier(t_account, t_game) == RankTier::UNRANKED) return K_NO_STANDING;

	const QueueRank& rank     = t_account.stats.main_rank(t_game);
	const i64        division = t_game == RankedGame::VALORANT ? rank.division : K_LOWEST_DIVISION + 1 - rank.division;

	return (static_cast<i64>(rank.tier) * K_DIVISION_STEPS + division) * K_LP_STEPS + rank.lp;
}

[[nodiscard]] auto win_rate_score(const Account& t_account, RankedGame t_game) -> i64
{
	if (shown_tier(t_account, t_game) == RankTier::UNRANKED) return K_NO_STANDING;

	return t_account.stats.main_rank(t_game).win_rate_percent().value_or(K_NO_STANDING);
}

[[nodiscard]] auto sort_score(const Account& t_account, u32 t_game, RankedGame t_ranked, AccountSort t_sort) -> i64
{
	switch (t_sort) {
		using enum AccountSort;

		case RANK: {
			return rank_score(t_account, t_ranked);
		}

		case LAST_PLAYED: {
			return t_account.last_played[t_game];
		}

		case WIN_RATE: {
			return win_rate_score(t_account, t_ranked);
		}

		case LEVEL: {
			return t_account.stats.level_in(t_ranked);
		}

		case YOUR_ORDER:
		case NAME:
		case COUNT: {
			break;
		}
	}

	return 0;
}

[[nodiscard]] auto sort_name(const Account& t_account) -> std::string_view
{
	return t_account.riot_id[0] != '\0' ? std::string_view{t_account.riot_id} : std::string_view{t_account.username};
}

[[nodiscard]] auto lowered(char t_character) -> int
{
	return std::tolower(static_cast<unsigned char>(t_character));
}

[[nodiscard]] auto comes_before_by_name(const Account& t_first, const Account& t_second) -> bool
{
	return std::ranges::lexicographical_compare(sort_name(t_first), sort_name(t_second), {}, lowered, lowered);
}

[[nodiscard]] auto game_bit(u32 t_game) -> u16
{
	return static_cast<u16>(1u << t_game);
}
}

AccountList::AccountList(Library* t_library, LoginSession* t_session, Toasts* t_toasts, CommandType t_undo_command)
	: m_library(t_library)
	, m_session(t_session)
	, m_toasts(t_toasts)
	, m_undo_command(t_undo_command)
{
}

auto AccountList::has_game() const -> bool
{
	return m_game && *m_game < m_library->game_count;
}

auto AccountList::rows() const -> VisibleAccounts
{
	if (!has_game()) return VisibleAccounts{};

	VisibleAccounts    shown  = m_library->visible_accounts(*m_game, m_query);
	const RankedGame   ranked = account_badges::ranked_game(m_library->games[*m_game]);
	const AccountView& view   = m_view;

	const auto filtered_out = [&](AccountRef t_ref) {
		const Account& account = *m_library->account(t_ref);
		const bool     tier    = view.tier && shown_tier(account, ranked) != *view.tier;
		const bool     region  = view.region[0] != '\0' && std::string_view{account.region} != view.region;

		return tier || region;
	};

	const auto removed = std::ranges::remove_if(std::span{shown.refs, shown.count}, filtered_out);
	shown.count -= static_cast<u32>(removed.size());

	if (view.sort == AccountSort::YOUR_ORDER) return shown;

	const auto comes_first = [&](AccountRef t_first, AccountRef t_second) {
		const Account& first  = *m_library->account(t_first);
		const Account& second = *m_library->account(t_second);
		if (view.sort == AccountSort::NAME) return comes_before_by_name(first, second);

		return sort_score(first, *m_game, ranked, view.sort) > sort_score(second, *m_game, ranked, view.sort);
	};

	std::ranges::stable_sort(std::span{shown.refs, shown.count}, comes_first);

	return shown;
}

auto AccountList::set_query(std::string_view t_query) -> bool
{
	if (t_query == std::string_view{m_query}) return false;

	copy_to(t_query, m_query);
	return true;
}

auto AccountList::shows_every_account() const -> bool
{
	return has_game() && m_query[0] == '\0' && !m_view.tier && m_view.region[0] == '\0';
}

auto AccountList::can_reorder() const -> bool
{
	return shows_every_account();
}

auto AccountList::keep_shown_order() -> void
{
	m_library->order_visible_accounts(rows().view());
	m_view.sort = AccountSort::YOUR_ORDER;
}

auto AccountList::region_codes() const -> std::vector<std::string_view>
{
	std::vector<std::string_view> codes;
	if (!has_game()) return codes;

	for (const AccountRef ref : m_library->visible_accounts(*m_game).view()) {
		const std::string_view region = m_library->account(ref)->region;

		if (!region.empty() && std::ranges::find(codes, region) == codes.end()) {
			codes.push_back(region);
		}
	}

	std::ranges::sort(codes);

	return codes;
}

auto AccountList::shown_tiers() const -> std::vector<RankTier>
{
	std::vector<RankTier> tiers;
	if (!has_game()) return tiers;

	const RankedGame ranked = account_badges::ranked_game(m_library->games[*m_game]);

	for (const AccountRef ref : m_library->visible_accounts(*m_game).view()) {
		const RankTier tier = shown_tier(*m_library->account(ref), ranked);

		if (std::ranges::find(tiers, tier) == tiers.end()) {
			tiers.push_back(tier);
		}
	}

	std::ranges::sort(tiers, std::ranges::greater{});

	return tiers;
}

auto AccountList::lifted_position(Vec2 t_pointer_in_list) const -> Vec2
{
	return t_pointer_in_list - m_drag.grab_offset;
}

auto AccountList::lifted_scale() const -> float
{
	return 1.0f + K_LIFT_GROWTH * m_lift;
}

auto AccountList::block_offset(u32 t_lifted_row, const SlotGrid& t_grid) const -> Vec2
{
	return Vec2{0.0f, m_drag.rows_from_held(t_lifted_row) * t_grid.pitch.y};
}

auto AccountList::lift(const VisibleAccounts& t_rows, u32 t_row, Vec2 t_pointer_in_list, const SlotGrid& t_grid) -> void
{
	const Vec2 held = t_grid.position(t_row) + m_offsets[t_row].value;

	m_drag.lift(t_row, m_selection.m_rows, t_rows.count);
	m_drag.grab_offset = t_pointer_in_list - held;

	if (m_drag.rows.count() == 1) {
		m_selection.clear();
	}

	for (const u32 row : std::views::iota(0u, t_rows.count)) {
		if (!m_drag.rows[row]) continue;

		const Vec2 own   = t_grid.position(row) + m_offsets[row].value;
		const Vec2 block = held + block_offset(row, t_grid);
		m_offsets[row].jump_to(own - block);
	}

	m_raised = m_drag.rows;
}

auto AccountList::drop(Vec2 t_lifted_position, const SlotGrid& t_grid) -> void
{
	if (!m_drag.lifted) {
		m_drag = RowDrag{};
		return;
	}

	const VisibleAccounts before = rows();
	const RowDrag         drag   = m_drag;

	cancel_drag(t_lifted_position, t_grid);

	if (drag.from_row >= before.count || !has_game()) {
		reset_motion();
		return;
	}

	u32 moved_rows[K_MAX_VISIBLE_ACCOUNTS];
	u32 moved_count = 0;

	for (const u32 row : std::views::iota(0u, before.count)) {
		if (drag.rows[row]) {
			moved_rows[moved_count] = row;
			moved_count += 1;
		}
	}

	m_library->move_visible_accounts(*m_game, std::span{moved_rows, moved_count}, drag.insert);
	slide_from(before, t_grid);

	m_raised.reset();
	m_selection.clear();

	for (const u32 row : std::views::iota(drag.insert, drag.insert + moved_count)) {
		m_raised.set(row);
	}

	if (moved_count > 1) {
		m_selection.select_block(drag.insert, moved_count);
	}

	m_selection.set_source_rows(rows());
}

auto AccountList::cancel_drag(Vec2 t_lifted_position, const SlotGrid& t_grid) -> void
{
	if (m_drag.lifted) {
		for (const u32 row : std::views::iota(0u, K_MAX_VISIBLE_ACCOUNTS)) {
			if (!m_drag.rows[row]) continue;

			const Vec2 block = t_lifted_position + block_offset(row, t_grid);
			m_offsets[row].jump_to(m_offsets[row].value + block - t_grid.position(row));
		}
	}

	m_drag = RowDrag{};
}

auto AccountList::update_motion(u32 t_row_count, Vec2 t_lifted_position, const SlotGrid& t_grid, float t_delta_seconds) -> void
{
	if (m_drag.lifted && m_drag.from_row >= t_row_count) {
		reset_motion();
	}

	if (m_drag.lifted) {
		m_drag.aim(t_lifted_position, t_grid);
		animation::request_frame();
	}

	bool raised_settled = true;

	for (const u32 row : std::views::iota(0u, t_row_count)) {
		const bool makes_room = m_drag.lifted && !m_drag.rows[row];
		const Vec2 target     = makes_room ? t_grid.position(m_drag.slot_after_move(row)) - t_grid.position(row) : Vec2{};

		m_offsets[row].aim(target);
		m_offsets[row].update(t_delta_seconds);
		m_arriving[row] = animation::step_toward(m_arriving[row], 0.0f, K_ARRIVE_SECONDS, t_delta_seconds);
		raised_settled  = raised_settled && (!m_raised[row] || m_offsets[row].is_resting());
	}

	const float lift_target = m_drag.lifted ? 1.0f : 0.0f;
	m_lift                  = animation::ease_toward(m_lift, lift_target, K_LIFT_EASE_RATE, t_delta_seconds);

	if (!m_drag.lifted && m_lift == 0.0f && raised_settled) {
		m_raised.reset();
	}
}

auto AccountList::ease_hover(std::optional<u32> t_hovered_row, u32 t_row_count, float t_delta_seconds) -> void
{
	for (const u32 row : std::views::iota(0u, t_row_count)) {
		const float target = row == t_hovered_row ? 1.0f : 0.0f;
		m_hover[row]       = animation::ease_toward(m_hover[row], target, K_HOVER_EASE_RATE, t_delta_seconds);
	}
}

auto AccountList::slide_from(const VisibleAccounts& t_before, const SlotGrid& t_grid) -> void
{
	const VisibleAccounts after = rows();
	const auto            then  = t_before.view();
	Glide                 offsets[K_MAX_VISIBLE_ACCOUNTS]{};
	float                 arriving[K_MAX_VISIBLE_ACCOUNTS]{};

	for (const u32 row : std::views::iota(0u, after.count)) {
		const auto was = std::ranges::find(then, after.refs[row]);
		if (was == then.end()) {
			arriving[row] = 1.0f;
			continue;
		}

		const auto old_row = static_cast<u32>(was - then.begin());
		offsets[row].jump_to(t_grid.position(old_row) - t_grid.position(row) + m_offsets[old_row].value);
		arriving[row] = m_arriving[old_row];
	}

	std::ranges::copy(offsets, m_offsets);
	std::ranges::copy(arriving, m_arriving);
}

auto AccountList::reflow(u32 t_row_count, const SlotGrid& t_from, const SlotGrid& t_to) -> void
{
	for (const u32 row : std::views::iota(0u, t_row_count)) {
		m_offsets[row].jump_to(t_from.position(row) - t_to.position(row) + m_offsets[row].value);
	}
}

auto AccountList::reset_motion() -> void
{
	m_drag = RowDrag{};
	std::ranges::fill(m_offsets, Glide{});
	std::ranges::fill(m_hover, 0.0f);
	std::ranges::fill(m_arriving, 0.0f);
	m_raised.reset();
	m_lift = 0.0f;
}

auto AccountList::select_with_modifiers(u32 t_row) -> bool
{
	const os::Modifiers held = os::modifiers();
	if (!held.shortcut && !held.shift) return false;

	if (held.shift) {
		m_selection.extend_to(t_row);
	} else {
		m_selection.toggle(t_row);
	}

	return true;
}

auto AccountList::select_accounts(std::span<const AccountRef> t_accounts) -> void
{
	const VisibleAccounts shown = rows();
	m_selection.clear();

	for (const u32 row : std::views::iota(0u, shown.count)) {
		if (std::ranges::contains(t_accounts, shown.refs[row])) {
			m_selection.toggle(row);
		}
	}

	m_selection.set_source_rows(shown);
}

auto AccountList::delete_accounts(std::span<const AccountRef> t_accounts) -> std::span<const AccountRef>
{
	if (t_accounts.empty()) return {};

	forget_deleted();

	const usize                 count   = std::min(t_accounts.size(), std::size(m_changed));
	const std::span<AccountRef> removed = std::span{m_changed}.first(count);

	std::ranges::copy(t_accounts.first(count), removed.begin());
	sort_for_removal(removed);

	// Reserved up front so the list never moves, which would leave copies of the passwords behind.
	m_deleted.reserve(count);

	for (const AccountRef account : removed) {
		DeletedAccount& deleted = m_deleted.emplace_back();
		deleted.account         = *m_library->account(account);
		deleted.position        = account;

		m_library->remove_account(account);
		m_session->follow_removal(account);
	}

	char                   several[64];
	const std::string_view message = count == 1 ? std::string_view{"Account deleted. Click to undo."} : format_into(several, "{} accounts deleted. Click to undo.", count);
	m_toasts->notify(Notification{.message = message, .on_click = Command{.type = m_undo_command}, .seconds = K_UNDO_SECONDS, .always_show = true});

	return removed;
}

auto AccountList::take_picked() -> std::span<const AccountRef>
{
	const VisibleAccounts shown        = rows();
	usize                 picked_count = 0;

	for (const u32 row : std::views::iota(0u, shown.count)) {
		if (m_selection.contains(row)) {
			m_picked[picked_count] = shown.refs[row];
			picked_count += 1;
		}
	}

	m_selection.clear();

	return std::span{m_picked}.first(picked_count);
}

auto AccountList::undo_delete() -> std::span<const AccountRef>
{
	if (m_deleted.empty()) return {};

	const usize total    = m_deleted.size();
	usize       restored = 0;

	for (const DeletedAccount& deleted : m_deleted | std::views::reverse) {
		const std::optional<AccountRef> back = m_library->insert_account(deleted.position, deleted.account);
		if (!back) continue;

		m_session->follow_insert(*back);
		m_changed[restored] = *back;
		restored += 1;
	}

	forget_deleted();

	if (restored < total) {
		const std::string_view message = total == 1 ? "There's no room left to restore that account." : "There's no room left to restore them all.";
		m_toasts->notify(Notification{.message = message});
	}

	return std::span{m_changed}.first(restored);
}

auto AccountList::forget_deleted_without_undo() -> void
{
	if (!m_deleted.empty() && !m_toasts->is_offering(m_undo_command)) {
		forget_deleted();
	}
}

auto AccountList::forget_deleted() -> void
{
	for (DeletedAccount& deleted : m_deleted) {
		sodium_memzero(&deleted.account, sizeof(Account));
	}

	m_deleted.clear();
}

auto AccountList::forget_secrets() -> void
{
	forget_deleted();
	reset_motion();
	m_selection.clear();
	sodium_memzero(m_query, sizeof(m_query));
}

AccountForm::AccountForm()
{
	for (const EditField field : each<EditField>()) {
		m_fields[field].set_max_length(K_FIELD_LENGTHS[field]);
	}

	m_fields[EditField::RIOT_ID].m_placeholder  = K_NAME_PLACEHOLDER;
	m_fields[EditField::RIOT_TAG].m_placeholder = K_TAG_PLACEHOLDER;
}

auto AccountForm::start(const Library& t_library, std::optional<AccountRef> t_account, u32 t_game, bool t_asks_riot_id) -> void
{
	m_account              = t_account;
	m_riot_id_shown        = t_account.has_value() || t_asks_riot_id;
	m_show_required        = false;
	m_remove_armed_seconds = 0.0f;

	if (t_account) {
		const Account&              account = *t_library.account(*t_account);
		const std::optional<RiotId> riot_id = parse_riot_id(account.riot_id);

		m_fields[EditField::USERNAME].set_value(account.username);
		m_fields[EditField::PASSWORD].set_value(account.password);
		m_fields[EditField::NOTE].set_value(account.note);
		m_fields[EditField::RIOT_ID].set_value(riot_id ? riot_id->game_name : std::string_view{account.riot_id});
		m_fields[EditField::RIOT_TAG].set_value(riot_id ? riot_id->tag_line : std::string_view{});
		copy_to(std::string_view{account.region}, m_region);
		m_visible_mask = account.visible_games(t_account->game);
	} else {
		for (TextInput& field : m_fields) {
			field.set_value("");
		}

		m_region[0]    = '\0';
		m_visible_mask = game_bit(t_game);
	}

	m_fields[EditField::PASSWORD].m_masked = true;
	focus(field_order().front());
}

auto AccountForm::clear() -> void
{
	for (TextInput& field : m_fields) {
		field.set_value("");
		field.set_focused(false);
	}

	sodium_memzero(m_region, sizeof(m_region));
	m_account.reset();
	m_show_required        = false;
	m_remove_armed_seconds = 0.0f;
}

auto AccountForm::focused_field() const -> std::optional<EditField>
{
	for (const EditField field : each<EditField>()) {
		if (m_fields[field].m_focused) return field;
	}

	return std::nullopt;
}

auto AccountForm::focus(std::optional<EditField> t_field) -> void
{
	for (const EditField field : each<EditField>()) {
		m_fields[field].set_focused(field == t_field);
	}
}

auto AccountForm::next_field(bool t_backwards) const -> EditField
{
	const std::span<const EditField> order   = field_order();
	const auto                       current = std::ranges::find(order, focused_field());
	if (current == order.end()) return order.front();

	const usize position = static_cast<usize>(current - order.begin());
	const usize step     = t_backwards ? order.size() - 1 : 1;

	return order[(position + step) % order.size()];
}

auto AccountForm::field_order() const -> std::span<const EditField>
{
	if (m_riot_id_shown) return K_FIELD_ORDER;

	return K_SIGN_IN_ORDER;
}

auto AccountForm::is_selecting_text() const -> bool
{
	return std::ranges::any_of(m_fields, &TextInput::m_selecting);
}

auto AccountForm::end_text_selection() -> bool
{
	const bool was_selecting = is_selecting_text();

	for (TextInput& field : m_fields) {
		field.on_pointer_up();
	}

	return was_selecting;
}

auto AccountForm::update(float t_delta_seconds) -> void
{
	split_riot_id();

	for (TextInput& field : m_fields) {
		field.update(t_delta_seconds);
	}

	if (m_remove_armed_seconds > 0.0f) {
		m_remove_armed_seconds = std::max(0.0f, m_remove_armed_seconds - t_delta_seconds);
		animation::request_frame();
	}
}

auto AccountForm::split_riot_id() -> void
{
	for (const EditField field : {EditField::RIOT_ID, EditField::RIOT_TAG}) {
		const std::string_view value     = m_fields[field].value();
		const usize            separator = value.find(static_cast<char>(K_TAG_SEPARATOR));
		if (separator == std::string_view::npos) continue;

		const std::string name{trimmed(value.substr(0, separator))};
		const std::string tag{trimmed(value.substr(separator + 1))};

		if (field == EditField::RIOT_ID || !name.empty()) {
			m_fields[EditField::RIOT_ID].set_value(name);
		}

		m_fields[EditField::RIOT_TAG].set_value(tag);
		focus(EditField::RIOT_TAG);
		return;
	}
}

auto AccountForm::press_remove() -> RemovePress
{
	if (m_remove_armed_seconds > 0.0f) return RemovePress::CONFIRMED;

	m_remove_armed_seconds = K_REMOVE_CONFIRM_SECONDS;
	return RemovePress::ARMED;
}

auto AccountForm::remove_fuse() const -> float
{
	return m_remove_armed_seconds / K_REMOVE_CONFIRM_SECONDS;
}

auto AccountForm::is_only_game(u32 t_game) const -> bool
{
	return (m_visible_mask & game_bit(t_game)) != 0 && std::popcount(m_visible_mask) == 1;
}

auto AccountForm::toggle_game(u32 t_game) -> void
{
	if (!is_only_game(t_game)) {
		m_visible_mask ^= game_bit(t_game);
	}
}

auto AccountForm::choose_region(u32 t_index) -> void
{
	if (t_index < K_REGION_COUNT) {
		copy_to(K_REGION_OPTIONS[t_index].code, m_region);
	}
}

auto AccountForm::toggle_password_shown() -> void
{
	TextInput* password = &m_fields[EditField::PASSWORD];
	password->m_masked  = !password->m_masked;
}

auto AccountForm::type(u32 t_character) -> void
{
	const std::optional<EditField> field = focused_field();
	if (!field) return;

	const bool in_riot_id = field == EditField::RIOT_ID || field == EditField::RIOT_TAG;

	if (in_riot_id && t_character == K_TAG_SEPARATOR) {
		focus(EditField::RIOT_TAG);
		return;
	}

	m_fields[*field].on_char(t_character);
}

auto AccountForm::riot_id() const -> std::string
{
	const std::string_view name = trimmed(m_fields[EditField::RIOT_ID].value());
	const std::string_view tag  = trimmed(m_fields[EditField::RIOT_TAG].value());
	if (name.empty() && tag.empty()) return {};

	return std::string{name} + "#" + std::string{tag};
}

auto AccountForm::has_changes(const Library& t_library) const -> bool
{
	const std::string_view note     = m_fields[EditField::NOTE].value();
	const std::string_view username = m_fields[EditField::USERNAME].value();
	const std::string_view password = m_fields[EditField::PASSWORD].value();
	const std::string      riot_id  = this->riot_id();
	const std::string_view region   = m_region;

	if (!m_account) return !note.empty() || !region.empty() || !username.empty() || !password.empty() || !riot_id.empty();

	const Account& account  = *t_library.account(*m_account);
	const bool     details  = note != account.note || region != account.region || riot_id != account.riot_id;
	const bool     sign_in  = username != account.username || password != account.password;
	const bool     shown_in = m_visible_mask != account.visible_games(m_account->game);

	return details || sign_in || shown_in;
}

auto AccountForm::is_required(EditField t_field) -> bool
{
	return t_field == EditField::USERNAME || t_field == EditField::PASSWORD;
}

auto AccountForm::field_problem(EditField t_field) const -> std::optional<std::string_view>
{
	if (!m_show_required) return std::nullopt;

	const std::string_view value = m_fields[t_field].value();

	if (is_required(t_field) && value.empty()) return K_REQUIRED_NOTICE;
	if (t_field != EditField::RIOT_ID) return std::nullopt;

	const std::string riot_id = this->riot_id();
	if (!riot_id.empty() && !parse_riot_id(riot_id)) return K_RIOT_ID_NOTICE;

	return std::nullopt;
}

auto AccountForm::region_problem() const -> std::optional<std::string_view>
{
	if (!m_show_required || m_region[0] != '\0' || riot_id().empty()) return std::nullopt;

	return K_REGION_NOTICE;
}

auto AccountForm::save(Library* t_library, u32 t_game) -> std::expected<AccountRef, SaveProblem>
{
	const std::string_view username      = m_fields[EditField::USERNAME].value();
	const std::string_view password      = m_fields[EditField::PASSWORD].value();
	const std::string_view note          = m_fields[EditField::NOTE].value();
	const std::string      riot_id       = this->riot_id();
	const bool             valid_riot_id = riot_id.empty() || parse_riot_id(riot_id).has_value();
	const bool             lacks_region  = !riot_id.empty() && m_region[0] == '\0';

	if (username.empty() || password.empty() || !valid_riot_id || lacks_region) {
		m_show_required = true;

		const auto first_problem = std::ranges::find_if(K_FIELD_ORDER, [this](EditField t_field) { return field_problem(t_field).has_value(); });
		if (first_problem != std::ranges::end(K_FIELD_ORDER)) {
			focus(*first_problem);
		}

		return std::unexpected(valid_riot_id ? SaveProblem::MISSING_FIELDS : SaveProblem::INVALID_RIOT_ID);
	}

	const AccountDetails details{
		.username      = username,
		.password      = password,
		.note          = note,
		.region        = m_region,
		.riot_id       = riot_id,
		.visible_games = m_visible_mask,
	};
	const std::optional<AccountRef> saved = t_library->save_account(m_account, t_game, details);

	if (!saved) return std::unexpected(SaveProblem::NO_ROOM);

	return *saved;
}
