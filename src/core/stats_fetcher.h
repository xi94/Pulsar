#pragma once

#include <chrono>
#include <condition_variable>
#include <deque>
#include <expected>
#include <mutex>
#include <span>
#include <string>
#include <thread>
#include <vector>

#include "core/account_stats.h"

enum class StatsProblem : u8 {
	NOT_FOUND,
	BUSY,
	OFFLINE,
	UNREADABLE,
};

struct StatsLookup {
	std::string riot_id;
	std::string region;
	RankedGame  game = RankedGame::LEAGUE;

	auto operator==(const StatsLookup&) const -> bool = default;
};

struct StatsResult {
	StatsLookup                               lookup;
	std::expected<AccountStats, StatsProblem> stats;
};

[[nodiscard]] auto profile_icon_path(u32 t_icon) -> std::string;

class StatsFetcher {
  public:
	StatsFetcher() = default;
	~StatsFetcher();

	StatsFetcher(const StatsFetcher&)                    = delete;
	auto operator=(const StatsFetcher&) -> StatsFetcher& = delete;

	auto request(StatsLookup t_lookup) -> void;
	auto forget_pending() -> void;
	[[nodiscard]] auto take_results() -> std::vector<StatsResult>;
	[[nodiscard]] auto has_work() -> bool;

  private:
	using Clock = std::chrono::steady_clock;

	auto work(std::stop_token t_stop) -> void;
	[[nodiscard]] auto look_up(const StatsLookup& t_lookup) -> std::expected<AccountStats, StatsProblem>;
	[[nodiscard]] auto look_up_valorant(RiotId t_riot_id) -> std::expected<AccountStats, StatsProblem>;
	auto keep_icon(u32 t_icon) -> void;
	auto keep_card(std::string_view t_card_id) -> void;
	auto keep_image(const std::string& t_path, std::span<const std::string> t_urls) -> void;
	auto finish(const StatsLookup& t_lookup, std::expected<AccountStats, StatsProblem> t_stats) -> void;

	std::mutex                  m_lock;
	std::condition_variable_any m_wake;
	std::deque<StatsLookup>     m_queue;
	std::vector<StatsLookup>    m_in_flight;
	std::vector<StatsResult>    m_results;
	Clock::time_point           m_busy_until{};
	std::vector<std::jthread>   m_workers;
};
