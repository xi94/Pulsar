#pragma once

#include <expected>
#include <optional>
#include <string>
#include <string_view>

#include "core/account_stats.h"

namespace opgg {

constexpr std::string_view K_ENDPOINT     = "https://mcp-api.op.gg/mcp";
constexpr std::string_view K_CONTENT_TYPE = "application/json";
constexpr std::string_view K_ACCEPT       = "application/json, text/event-stream";

enum class ProfileProblem : u8 {
	NOT_FOUND,
	REFUSED,
	UNREADABLE,
};

[[nodiscard]] auto supports_region(std::string_view t_region) -> bool;
[[nodiscard]] auto profile_request(RiotId t_riot_id, std::string_view t_region) -> std::string;
[[nodiscard]] auto read_profile(std::string_view t_reply) -> std::expected<AccountStats, ProfileProblem>;
[[nodiscard]] auto icon_id_from_url(std::string_view t_url) -> u32;
[[nodiscard]] auto tft_page_url(RiotId t_riot_id, std::string_view t_region) -> std::string;
[[nodiscard]] auto league_page_url(RiotId t_riot_id, std::string_view t_region) -> std::string;
[[nodiscard]] auto dpm_page_url(RiotId t_riot_id) -> std::string;
[[nodiscard]] auto read_tft_ranks(std::string_view t_page, AccountStats* t_stats) -> bool;
[[nodiscard]] auto valorant_page_url(RiotId t_riot_id) -> std::string;
[[nodiscard]] auto valorant_card_url(std::string_view t_card_id) -> std::string;
[[nodiscard]] auto read_valorant_profile(std::string_view t_page) -> std::optional<ValorantStats>;

}
