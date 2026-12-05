#include "core/stats_fetcher.h"

#include <algorithm>
#include <ctime>
#include <filesystem>
#include <format>

#include "core/debug_log.h"
#include "core/file.h"
#include "core/opgg.h"
#include "os/http.h"

namespace {
constexpr const char* K_LOG_CATEGORY    = "stats";
constexpr const char* K_ICON_FOLDER     = "profile_icons";
constexpr usize       K_WORKER_COUNT    = 4;
constexpr usize       K_MAX_REPLY_BYTES = 64 * 1024;
constexpr usize       K_MAX_ICON_BYTES  = 1024 * 1024;
constexpr usize       K_MAX_PAGE_BYTES  = 4 * 1024 * 1024;
constexpr u32         K_TOO_MANY        = 429;
constexpr u32         K_SERVER_ERRORS   = 500;
constexpr auto        K_BUSY_COOLDOWN   = std::chrono::seconds(60);

constexpr std::string_view K_ICON_SOURCES[]{
	"https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/profile-icons/{}.jpg",
	"https://opgg-static.akamaized.net/meta/images/profile_icons/profileIcon{}.jpg",
};

[[nodiscard]] auto problem_for(opgg::ProfileProblem t_problem) -> StatsProblem
{
	switch (t_problem) {
		case opgg::ProfileProblem::NOT_FOUND: {
			return StatsProblem::NOT_FOUND;
		}

		case opgg::ProfileProblem::REFUSED: {
			return StatsProblem::BUSY;
		}

		case opgg::ProfileProblem::UNREADABLE: {
			return StatsProblem::UNREADABLE;
		}
	}

	return StatsProblem::UNREADABLE;
}

[[nodiscard]] auto is_busy(u32 t_status) -> bool
{
	return t_status == K_TOO_MANY || t_status >= K_SERVER_ERRORS;
}
}

auto profile_icon_path(u32 t_icon) -> std::string
{
	const std::string folder = app_data_subdirectory(K_ICON_FOLDER);

	return folder.empty() ? std::string{} : joined_path(folder, std::format("{}.image", t_icon));
}

StatsFetcher::~StatsFetcher()
{
	m_workers.clear();
}

auto StatsFetcher::request(StatsLookup t_lookup) -> void
{
	std::scoped_lock lock{m_lock};

	if (std::ranges::contains(m_queue, t_lookup) || std::ranges::contains(m_in_flight, t_lookup)) return;

	m_queue.push_back(std::move(t_lookup));

	while (m_workers.size() < std::min(K_WORKER_COUNT, m_queue.size() + m_in_flight.size())) {
		m_workers.emplace_back([this](std::stop_token t_stop) { work(t_stop); });
	}

	m_wake.notify_one();
}

auto StatsFetcher::forget_pending() -> void
{
	std::scoped_lock lock{m_lock};
	m_queue.clear();
	m_results.clear();
}

auto StatsFetcher::take_results() -> std::vector<StatsResult>
{
	std::scoped_lock lock{m_lock};

	return std::exchange(m_results, {});
}

auto StatsFetcher::work(std::stop_token t_stop) -> void
{
	while (!t_stop.stop_requested()) {
		StatsLookup lookup;

		{
			std::unique_lock lock{m_lock};
			if (!m_wake.wait(lock, t_stop, [this] { return !m_queue.empty(); })) return;

			if (Clock::now() < m_busy_until) {
				std::ignore = m_wake.wait_until(lock, t_stop, m_busy_until, [] { return false; });
				continue;
			}

			lookup = std::move(m_queue.front());
			m_queue.pop_front();
			m_in_flight.push_back(lookup);
		}

		std::expected<AccountStats, StatsProblem> stats = look_up(lookup);

		if (stats) {
			keep_icon(stats->icon_id);
			keep_card(stats->valorant.card_id);
		}

		finish(lookup, std::move(stats));
	}
}

auto StatsFetcher::look_up(const StatsLookup& t_lookup) -> std::expected<AccountStats, StatsProblem>
{
	const std::optional<RiotId> riot_id = parse_riot_id(t_lookup.riot_id);
	if (riot_id && t_lookup.game == RankedGame::VALORANT) return look_up_valorant(*riot_id);
	if (!riot_id || !opgg::supports_region(t_lookup.region)) return std::unexpected(StatsProblem::NOT_FOUND);

	const std::string     body = opgg::profile_request(*riot_id, t_lookup.region);
	const os::HttpRequest request{
		.method       = os::HttpMethod::POST,
		.url          = opgg::K_ENDPOINT,
		.content_type = opgg::K_CONTENT_TYPE,
		.accept       = opgg::K_ACCEPT,
		.body         = body,
		.max_bytes    = K_MAX_REPLY_BYTES,
	};

	os::HttpReply reply;
	if (os::http_send(request, os::HttpProgress{}, &reply) != os::HttpResult::OK) {
		debug_log::write(K_LOG_CATEGORY, "OP.GG lookup failed: %s", reply.error.c_str());
		return std::unexpected(is_busy(reply.status) ? StatsProblem::BUSY : StatsProblem::OFFLINE);
	}

	std::expected<AccountStats, opgg::ProfileProblem> profile = opgg::read_profile(std::string_view{reinterpret_cast<const char*>(reply.body.data()), reply.body.size()});
	if (!profile) return std::unexpected(problem_for(profile.error()));

	if (t_lookup.game == RankedGame::TFT) {
		std::vector<u8> page;
		std::string     failure;

		if (os::http_get(opgg::tft_page_url(*riot_id, t_lookup.region), K_MAX_PAGE_BYTES, &page, os::HttpProgress{}, &failure) != os::HttpResult::OK) {
			debug_log::write(K_LOG_CATEGORY, "OP.GG TFT page failed: %s", failure.c_str());
			return std::unexpected(StatsProblem::OFFLINE);
		}

		profile->has_tft_ranks = true;

		if (!opgg::read_tft_ranks(std::string_view{reinterpret_cast<const char*>(page.data()), page.size()}, &*profile)) {
			debug_log::write(K_LOG_CATEGORY, "OP.GG TFT page had no ranks");
		}
	}

	profile->fetched_at = std::time(nullptr);

	return *profile;
}

auto StatsFetcher::look_up_valorant(RiotId t_riot_id) -> std::expected<AccountStats, StatsProblem>
{
	std::vector<u8> page;
	std::string     failure;

	if (os::http_get(opgg::valorant_page_url(t_riot_id), K_MAX_PAGE_BYTES, &page, os::HttpProgress{}, &failure) != os::HttpResult::OK) {
		debug_log::write(K_LOG_CATEGORY, "OP.GG Valorant page failed: %s", failure.c_str());
		return std::unexpected(StatsProblem::OFFLINE);
	}

	std::optional<ValorantStats> valorant = opgg::read_valorant_profile(std::string_view{reinterpret_cast<const char*>(page.data()), page.size()});
	if (!valorant) return std::unexpected(StatsProblem::NOT_FOUND);

	valorant->fetched_at = std::time(nullptr);

	return AccountStats{.valorant = *valorant};
}

auto StatsFetcher::keep_icon(u32 t_icon) -> void
{
	if (t_icon == 0) return;

	std::vector<std::string> urls;

	for (const std::string_view source : K_ICON_SOURCES) {
		urls.push_back(std::vformat(source, std::make_format_args(t_icon)));
	}

	keep_image(profile_icon_path(t_icon), urls);
}

auto StatsFetcher::keep_card(std::string_view t_card_id) -> void
{
	if (t_card_id.empty()) return;

	const std::string urls[]{opgg::valorant_card_url(t_card_id)};

	keep_image(profile_icon_path(valorant_card_key(t_card_id)), urls);
}

auto StatsFetcher::keep_image(const std::string& t_path, std::span<const std::string> t_urls) -> void
{
	if (t_path.empty()) return;

	std::error_code error;
	if (std::filesystem::exists(to_path(t_path), error)) return;

	for (const std::string& url : t_urls) {
		std::vector<u8> bytes;
		std::string     failure;

		if (os::http_get(url, K_MAX_ICON_BYTES, &bytes, os::HttpProgress{}, &failure) == os::HttpResult::OK && !bytes.empty()) {
			std::ignore = write_file_atomic(t_path, std::string_view{reinterpret_cast<const char*>(bytes.data()), bytes.size()});
			return;
		}

		debug_log::write(K_LOG_CATEGORY, "profile image was not at one source: %s", failure.c_str());
	}
}

auto StatsFetcher::finish(const StatsLookup& t_lookup, std::expected<AccountStats, StatsProblem> t_stats) -> void
{
	std::scoped_lock lock{m_lock};

	if (!t_stats && t_stats.error() == StatsProblem::BUSY) {
		m_busy_until = Clock::now() + K_BUSY_COOLDOWN;
	}

	std::erase(m_in_flight, t_lookup);
	m_results.push_back(StatsResult{.lookup = t_lookup, .stats = std::move(t_stats)});
}

auto StatsFetcher::has_work() -> bool
{
	std::scoped_lock lock{m_lock};

	return !m_queue.empty() || !m_in_flight.empty();
}
