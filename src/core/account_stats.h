#pragma once

#include <optional>
#include <string>
#include <string_view>

#include "core/enum_array.h"
#include "core/types.h"

constexpr usize K_RIOT_ID_CAPACITY     = 80;
constexpr usize K_PUUID_CAPACITY       = 96;
constexpr u32   K_DEFAULT_PROFILE_ICON = 29;

struct RiotId {
	std::string_view game_name;
	std::string_view tag_line;
};

struct RiotIdInput {
	std::string riot_id;
	std::string region;
};

[[nodiscard]] auto parse_riot_id(std::string_view t_text) -> std::optional<RiotId>;
[[nodiscard]] auto read_riot_id_input(std::string_view t_input) -> std::optional<RiotIdInput>;

enum class RankTier : u8 {
	UNRANKED,
	IRON,
	BRONZE,
	SILVER,
	GOLD,
	PLATINUM,
	EMERALD,
	DIAMOND,
	MASTER,
	GRANDMASTER,
	CHALLENGER,
	COUNT,
};

enum class RankedQueue : u8 {
	SOLO,
	FLEX,
	TFT,
	DOUBLE_UP,
	COUNT,
};

enum class RankedGame : u8 {
	LEAGUE,
	TFT,
};

[[nodiscard]] auto tier_from_name(std::string_view t_name) -> RankTier;
[[nodiscard]] auto tier_key(RankTier t_tier) -> std::string_view;
[[nodiscard]] auto tier_name(RankTier t_tier) -> std::string_view;
[[nodiscard]] auto has_divisions(RankTier t_tier) -> bool;

struct QueueRank {
	RankTier tier     = RankTier::UNRANKED;
	u8       division = 0;
	u16      lp       = 0;
	u32      wins     = 0;
	u32      losses   = 0;

	[[nodiscard]] auto games() const -> u32;
	[[nodiscard]] auto win_rate_percent() const -> std::optional<u32>;
};

struct AccountStats {
	u32                               level   = 0;
	u32                               icon_id = 0;
	EnumArray<RankedQueue, QueueRank> ranks{};
	char                              puuid[K_PUUID_CAPACITY]{};
	i64                               fetched_at      = 0;
	bool                              unknown_riot_id = false;
	bool                              has_tft_ranks   = false;

	[[nodiscard]] auto was_fetched() const -> bool;
	[[nodiscard]] auto shown_icon() const -> u32;
	[[nodiscard]] auto covers(RankedGame t_game) const -> bool;
	[[nodiscard]] auto main_rank(RankedGame t_game) const -> const QueueRank&;
	[[nodiscard]] auto second_rank(RankedGame t_game) const -> const QueueRank&;
};
