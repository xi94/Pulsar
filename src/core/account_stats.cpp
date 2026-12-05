#include "core/account_stats.h"

#include <algorithm>
#include <cmath>
#include <ranges>

#include "core/regions.h"
#include "core/str.h"

namespace {
constexpr usize K_MAX_GAME_NAME_CHARACTERS = 16;
constexpr usize K_MAX_TAG_LINE_CHARACTERS  = 5;
constexpr u32   K_PERCENT                  = 100;
constexpr u8    K_FIRST_HEX_LETTER_VALUE   = 10;
constexpr u32   K_BITS_PER_HEX_DIGIT       = 4;
constexpr u32   K_FNV_OFFSET               = 2166136261u;
constexpr u32   K_FNV_PRIME                = 16777619u;
constexpr u32   K_CARD_KEY_FLAG            = 1u << 31;

constexpr std::string_view K_OPGG_PROFILE_PATH = "summoners/";

constexpr EnumArray<RankTier, std::string_view> K_TIER_KEYS{{"UNRANKED", "IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER", "GRANDMASTER", "CHALLENGER", "ASCENDANT", "IMMORTAL", "RADIANT"}};
constexpr EnumArray<RankTier, std::string_view> K_TIER_NAMES{{"Unranked", "Iron", "Bronze", "Silver", "Gold", "Platinum", "Emerald", "Diamond", "Master", "Grandmaster", "Challenger", "Ascendant", "Immortal", "Radiant"}};

constexpr RankTier K_UNDIVIDED_TIERS[]{RankTier::UNRANKED, RankTier::MASTER, RankTier::GRANDMASTER, RankTier::CHALLENGER, RankTier::RADIANT};

constexpr QueueRank K_NO_RANK{};

[[nodiscard]] auto same_ignoring_case(std::string_view t_a, std::string_view t_b) -> bool
{
	return t_a.size() == t_b.size() && find_ignoring_case(t_a, t_b) == 0;
}

[[nodiscard]] auto character_count(std::string_view t_text) -> usize
{
	usize count = 0;

	for (usize index = 0; index < t_text.size(); index = next_codepoint(t_text, index)) {
		count += 1;
	}

	return count;
}

[[nodiscard]] auto hex_value(char t_digit) -> std::optional<u8>
{
	if (t_digit >= '0' && t_digit <= '9') return static_cast<u8>(t_digit - '0');
	if (t_digit >= 'a' && t_digit <= 'f') return static_cast<u8>(t_digit - 'a' + K_FIRST_HEX_LETTER_VALUE);
	if (t_digit >= 'A' && t_digit <= 'F') return static_cast<u8>(t_digit - 'A' + K_FIRST_HEX_LETTER_VALUE);

	return std::nullopt;
}

[[nodiscard]] auto url_decoded(std::string_view t_text) -> std::string
{
	std::string decoded;

	for (usize index = 0; index < t_text.size(); index += 1) {
		const char character = t_text[index];
		const auto high      = character == '%' && index + 2 < t_text.size() ? hex_value(t_text[index + 1]) : std::nullopt;
		const auto low       = high ? hex_value(t_text[index + 2]) : std::nullopt;

		if (high && low) {
			decoded.push_back(static_cast<char>((*high << K_BITS_PER_HEX_DIGIT) | *low));
			index += 2;
		} else {
			decoded.push_back(character == '+' ? ' ' : character);
		}
	}

	return decoded;
}

[[nodiscard]] auto region_code(std::string_view t_text) -> std::string
{
	for (const RegionOption& option : K_REGION_OPTIONS) {
		if (!option.code.empty() && same_ignoring_case(option.code, t_text)) return std::string{option.code};
	}

	return {};
}

[[nodiscard]] auto read_opgg_link(std::string_view t_input) -> std::optional<RiotIdInput>
{
	const usize path_at = find_ignoring_case(t_input, K_OPGG_PROFILE_PATH);
	if (path_at == std::string_view::npos || find_ignoring_case(t_input, "op.gg") == std::string_view::npos) return std::nullopt;

	const std::string_view rest       = t_input.substr(path_at + K_OPGG_PROFILE_PATH.size());
	const usize            region_end = rest.find('/');
	if (region_end == std::string_view::npos) return std::nullopt;

	const std::string_view after_region = rest.substr(region_end + 1);
	const std::string_view slug         = after_region.substr(0, after_region.find_first_of("/?#"));
	const std::string      name_and_tag = url_decoded(slug);
	const usize            dash         = name_and_tag.rfind('-');
	if (dash == std::string::npos || dash == 0) return std::nullopt;

	const std::string riot_id = name_and_tag.substr(0, dash) + "#" + name_and_tag.substr(dash + 1);
	if (!parse_riot_id(riot_id)) return std::nullopt;

	return RiotIdInput{.riot_id = riot_id, .region = region_code(rest.substr(0, region_end))};
}
}

auto parse_riot_id(std::string_view t_text) -> std::optional<RiotId>
{
	const std::string_view text = trimmed(t_text);
	const usize            hash = text.rfind('#');
	if (hash == std::string_view::npos) return std::nullopt;

	const std::string_view game_name = trimmed(text.substr(0, hash));
	const std::string_view tag_line  = trimmed(text.substr(hash + 1));
	const usize            name_size = character_count(game_name);
	const usize            tag_size  = character_count(tag_line);

	if (name_size == 0 || name_size > K_MAX_GAME_NAME_CHARACTERS) return std::nullopt;
	if (tag_size == 0 || tag_size > K_MAX_TAG_LINE_CHARACTERS) return std::nullopt;

	return RiotId{.game_name = game_name, .tag_line = tag_line};
}

auto read_riot_id_input(std::string_view t_input) -> std::optional<RiotIdInput>
{
	if (std::optional<RiotIdInput> link = read_opgg_link(t_input)) return link;

	const std::optional<RiotId> riot_id = parse_riot_id(t_input);
	if (!riot_id) return std::nullopt;

	return RiotIdInput{.riot_id = std::string{riot_id->game_name} + "#" + std::string{riot_id->tag_line}};
}

auto tier_from_name(std::string_view t_name) -> RankTier
{
	for (const RankTier tier : each<RankTier>()) {
		if (same_ignoring_case(K_TIER_KEYS[tier], t_name)) return tier;
	}

	return RankTier::UNRANKED;
}

auto tier_key(RankTier t_tier) -> std::string_view
{
	return K_TIER_KEYS[t_tier];
}

auto tier_name(RankTier t_tier) -> std::string_view
{
	return K_TIER_NAMES[t_tier];
}

auto has_divisions(RankTier t_tier) -> bool
{
	return !std::ranges::contains(K_UNDIVIDED_TIERS, t_tier);
}

auto valorant_card_key(std::string_view t_card_id) -> u32
{
	u32 hash = K_FNV_OFFSET;

	for (const char character : t_card_id) {
		hash = (hash ^ static_cast<u8>(character)) * K_FNV_PRIME;
	}

	return hash | K_CARD_KEY_FLAG;
}

auto QueueRank::games() const -> u32
{
	return wins + losses;
}

auto QueueRank::win_rate_percent() const -> std::optional<u32>
{
	if (games() == 0) return std::nullopt;

	return static_cast<u32>(std::lround(static_cast<double>(wins) * K_PERCENT / static_cast<double>(games())));
}

auto AccountStats::was_fetched() const -> bool
{
	return fetched_at != 0;
}

auto AccountStats::shown_icon() const -> u32
{
	return icon_id != 0 ? icon_id : K_DEFAULT_PROFILE_ICON;
}

auto AccountStats::icon_in(RankedGame t_game) const -> u32
{
	if (t_game != RankedGame::VALORANT) return shown_icon();

	return valorant.card_id[0] != '\0' ? valorant_card_key(valorant.card_id) : K_DEFAULT_PROFILE_ICON;
}

auto AccountStats::level_in(RankedGame t_game) const -> u32
{
	return t_game == RankedGame::VALORANT ? valorant.level : level;
}

auto AccountStats::fetched_time(RankedGame t_game) const -> i64
{
	return t_game == RankedGame::VALORANT ? valorant.fetched_at : fetched_at;
}

auto AccountStats::is_unknown(RankedGame t_game) const -> bool
{
	return t_game == RankedGame::VALORANT ? valorant.unknown_riot_id : unknown_riot_id;
}

auto AccountStats::covers(RankedGame t_game) const -> bool
{
	switch (t_game) {
		case RankedGame::LEAGUE: {
			return was_fetched();
		}

		case RankedGame::TFT: {
			return was_fetched() && has_tft_ranks;
		}

		case RankedGame::VALORANT: {
			return valorant.fetched_at != 0;
		}
	}

	return false;
}

auto AccountStats::main_rank(RankedGame t_game) const -> const QueueRank&
{
	switch (t_game) {
		case RankedGame::LEAGUE: {
			return ranks[RankedQueue::SOLO];
		}

		case RankedGame::TFT: {
			return ranks[RankedQueue::TFT];
		}

		case RankedGame::VALORANT: {
			return valorant.rank;
		}
	}

	return ranks[RankedQueue::SOLO];
}

auto AccountStats::second_rank(RankedGame t_game) const -> const QueueRank&
{
	switch (t_game) {
		case RankedGame::LEAGUE: {
			return ranks[RankedQueue::FLEX];
		}

		case RankedGame::TFT: {
			return ranks[RankedQueue::DOUBLE_UP];
		}

		case RankedGame::VALORANT: {
			return K_NO_RANK;
		}
	}

	return K_NO_RANK;
}
