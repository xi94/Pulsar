#include "app.h"

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <optional>
#include <ctime>
#include <limits>
#include <print>
#include <ranges>
#include <span>
#include <tuple>
#include <utility>

#include <sodium.h>

#include "core/animation.h"
#include "core/app_identity.h"
#include "core/debug_log.h"
#include "core/file.h"
#include "core/opgg.h"
#include "core/profiler.h"
#include "core/str.h"
#include "games.h"
#include "login/riot_client.h"
#include "os/clipboard.h"
#include "os/crash_handler.h"
#include "os/installation.h"
#include "ui/account_badges.h"
#include "ui/controls.h"
#include "ui/text.h"
#include "ui/text_input.h"
#include "ui/theme.h"
#include "ui/window_layout.h"

namespace {
constexpr u32   K_DRAW_LIST_VERTEX_CAPACITY = 1 << 16;
constexpr u32   K_DRAW_LIST_INDEX_CAPACITY  = (1 << 16) * 3 / 2;
constexpr auto  K_SAVE_DELAY                = std::chrono::milliseconds(500);
constexpr auto  K_WIPE_GRACE                = std::chrono::milliseconds(600);
constexpr float K_IDLE_POLL_SECONDS         = 0.25f;
constexpr auto  K_RESUME_FRAME_TIME         = std::chrono::duration_cast<std::chrono::steady_clock::duration>(std::chrono::duration<float>(animation::K_RESUME_FRAME_SECONDS));
constexpr auto  K_CLIPBOARD_SECRET_LIFETIME = std::chrono::seconds(30);
constexpr auto  K_GRAPHICS_RETRY            = std::chrono::seconds(1);
constexpr auto  K_STATS_CHECK_INTERVAL      = std::chrono::minutes(10);
constexpr i64   K_STATS_MAX_AGE_SECONDS     = 30 * 60;
constexpr float K_PICKER_POLL_SECONDS       = 0.1f;
constexpr float K_CUSTOM_BANNER_FOCUS       = 0.5f;
constexpr auto  K_BANNER_IMAGE_PATTERN      = "*.png;*.jpg;*.jpeg;*.gif";
constexpr float K_INTRO_SECONDS             = 0.5f;
constexpr float K_INTRO_MAX_STEP            = 1.0f / 30.0f;
constexpr float K_INTRO_START_SCALE         = 0.97f;
constexpr float K_TRAY_ACCENT_TINT          = 0.06f;

constexpr float K_STATUS_PADDING        = 14.0f;
constexpr float K_STATUS_MARK_SIZE      = 15.0f;
constexpr float K_STATUS_MARK_GAP       = 7.0f;
constexpr float K_STATUS_DOT_SIZE       = 3.0f;
constexpr float K_STATUS_DOT_GAP        = 7.0f;
constexpr float K_STATUS_BASELINE_NUDGE = 2.0f;
constexpr float K_STATUS_DOT_RISE       = 0.35f;
constexpr float K_COUNTDOWN_REDRAW_LAG  = 0.05f;

constexpr os::AppMenuItem K_APP_MENU_ITEMS[]{
	{.label = "Settings\u2026", .shortcut = os::Key::COMMA, .id = enum_index(CommandType::OPEN_SETTINGS)},
	{.label = "Check for Updates\u2026", .shortcut = os::Key::NONE, .id = enum_index(CommandType::CHECK_FOR_UPDATES)},
};

static_assert(os::K_TRAY_MAX_GAMES >= K_MAX_GAMES);
static_assert(os::K_TRAY_MAX_LOGIN_STEPS >= K_ENUM_COUNT<LoginStep>);

[[nodiscard]] auto game_info(std::string_view t_launch_product) -> const GameInfo&
{
	return *std::ranges::find(K_GAME_INFOS, t_launch_product, &GameInfo::launch_product);
}

[[nodiscard]] auto tray_step_state(StepState t_state) -> os::TrayStepState
{
	switch (t_state) {
		using enum StepState;

		case WAITING: {
			return os::TrayStepState::WAITING;
		}

		case RUNNING: {
			return os::TrayStepState::RUNNING;
		}

		case DONE: {
			return os::TrayStepState::DONE;
		}

		case FAILED: {
			return os::TrayStepState::FAILED;
		}

		case LEFT_TO_USER: {
			return os::TrayStepState::LEFT_TO_USER;
		}
	}

	return os::TrayStepState::WAITING;
}

auto copy_timed_steps(const LoginTimeline& t_timeline, os::TrayLogin* t_login) -> bool
{
	const WatchClock::time_point now          = WatchClock::now();
	bool                         left_to_user = false;

	t_login->step_count    = t_timeline.step_count();
	t_login->total_seconds = t_timeline.total_seconds(now);

	for (const LoginStep step : each<LoginStep>()) {
		if (enum_index(step) >= t_login->step_count) break;

		const TimedStep    timed = t_timeline.step(step, now);
		os::TrayLoginStep& shown = t_login->steps[enum_index(step)];

		copy_to(step_label(step, timed.state), shown.label);
		shown.state   = tray_step_state(timed.state);
		shown.seconds = timed.seconds;
		left_to_user  = left_to_user || timed.state == StepState::LEFT_TO_USER;
	}

	return left_to_user;
}

auto log_startup_phase(const char* t_phase) -> void
{
	using Clock = std::chrono::steady_clock;

	static const Clock::time_point PROCESS_START  = Clock::now();
	static Clock::time_point       phase_start    = PROCESS_START;
	static const char*             previous_phase = nullptr;

	const Clock::time_point now = Clock::now();

	if (previous_phase != nullptr) {
		debug_log::write("startup", "%-20s %6.1f ms   (%6.1f ms in)", previous_phase, std::chrono::duration<float, std::milli>(now - phase_start).count(), std::chrono::duration<float, std::milli>(now - PROCESS_START).count());
	}

	previous_phase = t_phase;
	phase_start    = now;
}

[[nodiscard]] auto update_status(UpdateStage t_stage) -> std::string_view
{
	switch (t_stage) {
		using enum UpdateStage;

		case UP_TO_DATE: {
			return "Up to date";
		}

		case AVAILABLE:
		case MANUAL_UPGRADE_REQUIRED: {
			return "Update available";
		}

		case CHECKING: {
			return "Checking...";
		}

		case DOWNLOADING:
		case VERIFYING:
		case INSTALLING: {
			return "Updating...";
		}

		case READY_TO_RELAUNCH: {
			return "Restart to update";
		}

		case IDLE:
		case CHECK_FAILED:
		case UPDATE_FAILED:
		case CANCELLED: {
			break;
		}
	}

	return "";
}

[[nodiscard]] auto is_shown_in(const Library& t_library, u32 t_owner, const Account& t_account, RankedGame t_ranked) -> bool
{
	const u16  shown_in = t_account.visible_games(t_owner);
	const auto shows    = [&](u32 t_game) {
		const Game& game = t_library.games[t_game];
		return (shown_in & (1u << t_game)) != 0 && account_badges::has_ranks(game) && account_badges::ranked_game(game) == t_ranked;
	};

	return std::ranges::any_of(std::views::iota(0u, t_library.game_count), shows);
}

[[nodiscard]] auto has_league_profile(const Game& t_game) -> bool
{
	return account_badges::has_profile(t_game) && account_badges::ranked_game(t_game) != RankedGame::VALORANT;
}

[[nodiscard]] auto stats_lookups(const Library& t_library, u32 t_owner, const Account& t_account) -> std::vector<StatsLookup>
{
	std::vector<StatsLookup> lookups;
	if (t_account.riot_id[0] == '\0') return lookups;

	const bool shows_tft    = is_shown_in(t_library, t_owner, t_account, RankedGame::TFT);
	const bool shows_league = shows_tft || is_shown_in(t_library, t_owner, t_account, RankedGame::LEAGUE);

	if (shows_league && t_account.region[0] != '\0') {
		lookups.push_back(StatsLookup{.riot_id = t_account.riot_id, .region = t_account.region, .game = shows_tft ? RankedGame::TFT : RankedGame::LEAGUE});
	}

	if (is_shown_in(t_library, t_owner, t_account, RankedGame::VALORANT)) {
		lookups.push_back(StatsLookup{.riot_id = t_account.riot_id, .game = RankedGame::VALORANT});
	}

	return lookups;
}

// An update that failed to install or was cancelled is still there to get, so the tray offers it again.
auto describe_standing(const Game& t_game, const Account& t_account, os::TrayStanding* t_item) -> void
{
	using account_badges::Standing;

	if (!account_badges::has_ranks(t_game)) return;

	const RankedGame ranked = account_badges::ranked_game(t_game);
	const Standing   state  = account_badges::standing(t_account, ranked);
	const bool       known  = state == Standing::RANKED || state == Standing::UNRANKED;

	t_item->show_profile = account_badges::has_profile(t_game);
	t_item->blank_icon   = !known;
	t_item->icon         = known ? t_account.stats.icon_in(ranked) : K_DEFAULT_PROFILE_ICON;
	t_item->looking_up   = state == Standing::LOOKING_UP;

	if (!known) return;

	const QueueRank&           rank  = t_account.stats.main_rank(ranked);
	const std::optional<Asset> crest = account_badges::crest_image(ranked, rank);
	const u32                  level = t_account.stats.level_in(ranked);
	char                       tier_text[32];
	char                       points_text[32];

	t_item->crest      = crest ? std::optional{static_cast<u32>(*crest)} : std::nullopt;
	t_item->unranked   = rank.tier == RankTier::UNRANKED;
	t_item->tier_color = account_badges::tier_color(rank.tier);
	copy_to(account_badges::tier_label(ranked, rank, tier_text), t_item->tier);

	if (!t_item->unranked) {
		copy_to(account_badges::rank_detail(ranked, rank, points_text), t_item->points);
	} else if (level > 0) {
		copy_to(format_into(points_text, "Level {}", level), t_item->points);
	}
}

[[nodiscard]] auto shown_name(const Account& t_account) -> std::string_view
{
	const std::optional<RiotId> riot_id = parse_riot_id(t_account.riot_id);

	return riot_id ? riot_id->game_name : std::string_view{t_account.username};
}

auto copy_shown_tag(const Account& t_account, char (&t_tag)[os::K_TRAY_TAG_CAPACITY]) -> void
{
	if (const std::optional<RiotId> riot_id = parse_riot_id(t_account.riot_id)) {
		std::ignore = format_into(t_tag, "#{}", riot_id->tag_line);
	}
}

[[nodiscard]] auto tray_update(UpdateStage t_stage) -> os::TrayUpdate
{
	switch (t_stage) {
		using enum UpdateStage;

		case AVAILABLE:
		case MANUAL_UPGRADE_REQUIRED:
		case UPDATE_FAILED:
		case CANCELLED: {
			return os::TrayUpdate::AVAILABLE;
		}

		case DOWNLOADING:
		case VERIFYING:
		case INSTALLING:
		case READY_TO_RELAUNCH: {
			return os::TrayUpdate::INSTALLING;
		}

		case IDLE:
		case CHECKING:
		case UP_TO_DATE:
		case CHECK_FAILED: {
			break;
		}
	}

	return os::TrayUpdate::NONE;
}

auto guard_against_overlays(bool t_block_injection) -> void
{
	os::register_app_identity();

	if (!t_block_injection) {
		debug_log::write("app", "overlay injection guard disabled by setting");
		return;
	}

	switch (os::block_injection()) {
		using enum os::InjectionGuard;

		case BLOCKED: {
			debug_log::write("app", "extension-point DLL injection blocked");
			break;
		}

		case REFUSED: {
			debug_log::write("app", "extension-point block refused, err=%u", os::last_error());
			break;
		}

		case UNSUPPORTED: {
			debug_log::write("app", "extension-point block unsupported on this system");
			break;
		}
	}

	if (const std::optional<std::string> module = os::injected_overlay()) {
		debug_log::write("app", "an overlay module was already loaded before the guard ran: %s", module->c_str());
	}
}
}

App::App()
	: m_login_session(&m_library, &m_settings, &m_commands)
	, m_library_screen(&m_library, &m_settings, &m_fonts, &m_assets, &m_toasts, &m_login_session, &m_commands)
	, m_toasts(&m_settings, &m_fonts, &m_assets, &m_window, &m_commands)
	, m_account_modal(&m_library, &m_settings, &m_fonts, &m_assets, &m_window, &m_toasts, &m_login_session, &m_commands)
	, m_settings_panel(&m_settings, &m_library, &m_library_screen.m_library_view, &m_fonts, &m_renderer, &m_window, &m_assets, &m_commands)
	, m_unlock_screen(&m_settings, &m_master_key, &m_fonts, &m_assets, &m_window, &m_commands)
	, m_app_menu(&m_window, &m_fonts, &m_assets, &m_commands)
	, m_update_overlay(&m_updater, &m_settings, &m_fonts, &m_assets, &m_window)
	, m_account_search(&m_library, &m_settings, &m_fonts, &m_assets, &m_window, &m_commands)
	, m_context_menu(&m_fonts, &m_assets, &m_commands)
	, m_title_bar(&m_window, &m_updater, &m_update_overlay, &m_fonts, &m_assets, &m_commands)
	, m_truncation_hint(&m_fonts)
#ifdef PULSAR_PROFILING
	, m_profiler_overlay(&m_fonts)
#endif
{
}

auto App::start(bool t_from_startup) -> App::StartResult
{
	if (!m_instance_guard.m_first_instance) {
		const bool activated = os::activate_running_instance();
		debug_log::write("app", "another instance is already running (%s) - exiting", activated ? "brought it to the front" : "it never answered");

		return StartResult::ALREADY_RUNNING;
	}

	m_assets.begin_decode();
	os::installation::refresh_registration();

	log_startup_phase("LoadSettings");
	const storage::LoadResult settings_result = storage::load_settings(&m_settings);
	m_settings.start_with_system              = os::installation::starts_with_system();
	m_start_with_system                       = m_settings.start_with_system;

	debug_log::set_enabled(m_settings.write_diagnostic_log);
	account_badges::set_profiles_shown(m_settings.look_up_ranks);
	account_badges::set_rank_border(m_settings.rank_border);
	account_badges::set_rank_emblem(m_settings.rank_emblem);

	log_startup_phase("GuardAgainstOverlays");
	guard_against_overlays(m_settings.block_overlay_injection);
	RiotClient::prepare_automation();
	RiotClient::show_windows_left_hidden();
	os::set_crash_cleanup(RiotClient::show_hidden_windows_after_crash);

	if (sodium_init() < 0) {
		std::println("Failed to initialize libsodium.");
		return StartResult::FAILED;
	}

	log_startup_phase("CreateGraphics");
	if (!create_graphics()) return StartResult::FAILED;

	log_startup_phase("CreateTray");
	m_tray.create(K_APP_NAME);
	m_draw_list.init(K_DRAW_LIST_VERTEX_CAPACITY, K_DRAW_LIST_INDEX_CAPACITY);

	log_startup_phase("AddGames");
	add_games();
	m_updater.check_for_update();

	log_startup_phase("ApplySettings");
	apply_settings(settings_result);
	stack_widgets();
	lock();

	if (m_settings.master_password_enabled) {
		m_unlock_screen.show_unlock(false);
	} else {
		m_unlock_screen.show_setup(false);
	}

	m_window.on_redraw([this] { redraw_while_resizing(); });
	m_window.on_dpi_changed([this] { reload_fonts(); });
	m_window.on_session_end([this] {
		save_everything();
		clear_clipboard_secret();
	});

	m_start_time      = std::chrono::steady_clock::now();
	m_last_frame_time = m_start_time;
	m_last_activity   = m_start_time;

	log_startup_phase("FirstFrame");
	frame();

	if (!t_from_startup || !m_settings.start_minimized) {
		m_window.show();
	} else if (!m_settings.close_to_tray || !m_tray.is_icon_visible()) {
		m_window.show_minimized();
	}

	log_startup_phase("Done");

	return StartResult::OK;
}

auto App::create_graphics() -> bool
{
	const u32 width  = std::max(m_settings.window_width, static_cast<u32>(K_MIN_WINDOW_WIDTH));
	const u32 height = std::max(m_settings.window_height, static_cast<u32>(K_MIN_WINDOW_HEIGHT));

	if (!m_window.create(K_APP_NAME, width, height)) {
		std::println("Failed to create window.");
		return false;
	}

	m_window.set_min_size(Vec2{K_MIN_WINDOW_WIDTH, K_MIN_WINDOW_HEIGHT});
	m_window.set_title_bar(K_TITLE_BAR_HEIGHT, [this](Vec2 t_point) { return is_title_bar_control(t_point); });
	m_window.set_app_menu(K_APP_MENU_ITEMS);

	if (!m_renderer.init(&m_window, m_settings.renderer)) {
		std::println("Failed to initialize renderer.");
		return false;
	}

	if (!m_assets.finish_upload(&m_renderer)) {
		std::println("Failed to load one or more embedded assets.");
		return false;
	}

	m_snowfall.create_texture(&m_renderer);
	m_rainfall.create_texture(&m_renderer);

	m_unlock_screen.m_app_icon = m_assets.texture(Asset::ICON_LOGO);

	if (!reload_fonts()) {
		std::println("Failed to load the UI font.");
		return false;
	}

	return true;
}

auto App::add_games() -> void
{
	for (const GameInfo& info : K_GAME_INFOS) {
		if (!RiotClient::supports_product(info.launch_product)) continue;

		m_tray.set_game_icon(m_library.game_count, Assets::encoded_bytes(info.icon));
		m_library.games[m_library.game_count] = Game{
			.title          = info.title,
			.short_title    = info.short_title,
			.launch_product = info.launch_product,
			.accent         = info.accent,
			.icon           = m_assets.texture(info.icon),
			.muted_icon     = m_assets.muted_texture(info.icon),
		};

		load_custom_banner(m_library.game_count);
		Game& added          = m_library.games[m_library.game_count];
		added.banner_focus_y = saved_banner_focus(info.title).value_or(added.default_banner_focus_y);
		m_library.game_count += 1;
	}

	m_tray.set_profile_icon(K_DEFAULT_PROFILE_ICON, std::vector<u8>(std::from_range, Assets::encoded_bytes(Asset::ICON_DEFAULT_PROFILE)));

	for (const Asset badge : rank_badge_images()) {
		m_tray.set_rank_crest(static_cast<u32>(badge), Assets::encoded_bytes(badge));
	}

	m_tray.on_menu_open([this](os::TrayMenu* t_menu) { fill_tray_menu(t_menu); });
	m_tray.on_account_edit([this](u32 t_game, u32 t_row, os::TrayAccountForm* t_form) { fill_tray_account_form(t_game, t_row, t_form); });
}

auto App::stack_widgets() -> void
{
	m_widgets.push(&m_library_screen);
	m_widgets.push(&m_account_modal);
	m_widgets.push(&m_settings_panel);
	m_widgets.push(&m_unlock_screen);
	m_widgets.push(&m_app_menu);
	m_widgets.push(&m_update_overlay);
	m_widgets.push(&m_account_search);
	m_widgets.push(&m_context_menu);

	m_widgets.push_overlay(&m_toasts);
	m_widgets.push_overlay(&m_title_bar);
#ifdef PULSAR_PROFILING
	m_widgets.push_overlay(&m_profiler_overlay);
#endif
}

auto App::apply_settings(storage::LoadResult t_load_result) -> void
{
	apply_theme(m_settings.theme);
	apply_game_order();
	m_library_screen.restore(m_settings.selected_game);

	if (t_load_result == storage::LoadResult::FAILED) return;

	animation::set_enabled(m_settings.animations_enabled);
	animation::set_speed(m_settings.animation_speed);
	set_corner_roundness(m_settings.corner_roundness);
	m_settings_panel.sync_with_settings();

	const std::string_view last_run_version = m_settings.last_run_version;

	m_just_updated = !last_run_version.empty() && last_run_version != K_APP_VERSION;
	copy_to(K_APP_VERSION, m_settings.last_run_version);
}

auto App::lock() -> void
{
	m_locked = true;
	m_stats_fetcher.forget_pending();
	m_account_search.close();
	m_title_bar.m_search_visible = false;
	m_tray.set_locked(true);
}

auto App::unlock() -> void
{
	m_locked                     = false;
	m_title_bar.m_search_visible = true;
	m_unlock_screen.hide();
	m_tray.set_locked(false);
	m_last_activity   = Clock::now();
	m_stats_check_due = Clock::now();
	load_profile_icons();
}

auto App::lock_vault() -> void
{
	if (m_locked || !m_settings.master_password_enabled) return;

	m_save_due.reset();
	save_everything();
	clear_clipboard_secret();

	m_account_modal.forget_secrets();
	m_library_screen.m_library_view.forget_secrets();
	m_settings_panel.close();
	m_app_menu.close();
	m_context_menu.close();
	m_toasts.dismiss();

	m_master_key.lock();
	m_wipe_due = Clock::now() + K_WIPE_GRACE;

	lock();
	m_unlock_screen.show_unlock(true);
	wipe_locked_accounts(m_window.is_hidden() || m_window.is_minimized());
}

// The accounts stay in memory until the lock screen covers the window, so what's on screen fades under it instead of emptying first.
auto App::wipe_locked_accounts(bool t_now) -> void
{
	if (!m_wipe_due) return;
	if (!t_now && !m_unlock_screen.covers_window() && Clock::now() < *m_wipe_due) return;

	m_wipe_due.reset();
	m_library.wipe_accounts();
}

auto App::lock_if_idle() -> void
{
	if (m_locked || m_settings.auto_lock_minutes == 0) return;
	if (Clock::now() - m_last_activity < std::chrono::minutes(m_settings.auto_lock_minutes)) return;

	lock_vault();
}

auto App::apply_game_order() -> void
{
	u8  order[K_MAX_GAMES]{};
	u32 count = 0;

	for (const u32 i : std::views::iota(0u, m_settings.game_order_count)) {
		for (const u32 game : std::views::iota(0u, m_library.game_count)) {
			if (m_library.games[game].title == m_settings.game_order[i]) {
				order[count] = static_cast<u8>(game);
				count += 1;
				break;
			}
		}
	}

	m_library_screen.set_order({order, count});
}

auto App::save_settings() -> void
{
	m_settings.selected_game = m_library_screen.selected_game();

	m_settings.game_order_count = 0;
	for (const u8 game : m_library_screen.order()) {
		copy_to(m_library.games[game].title, m_settings.game_order[m_settings.game_order_count]);
		m_settings.game_order_count += 1;
	}

	storage::save_settings(&m_settings);
}

auto App::save_everything() -> void
{
	storage::save_accounts(&m_library, &m_master_key);
	save_settings();
}

auto App::request_save() -> void
{
	m_save_due        = Clock::now() + K_SAVE_DELAY;
	m_stats_check_due = Clock::now();
}

auto App::refresh_account_stats() -> void
{
	if (m_locked) return;

	bool changed = false;
	for (const StatsResult& result : m_stats_fetcher.take_results()) {
		changed = apply_account_stats(result) || changed;
	}

	if (changed) {
		request_save();
		load_profile_icons();
		m_tray.reload_menu();
	}

	m_account_modal.set_refreshing(m_stats_fetcher.has_work());
	m_library_screen.m_library_view.set_refreshing(m_stats_fetcher.has_work());

	if (Clock::now() < m_stats_check_due) return;

	m_stats_check_due = Clock::now() + K_STATS_CHECK_INTERVAL;
	request_stale_stats();
}

auto App::request_stale_stats() -> void
{
	const i64 now = std::time(nullptr);

	for (const u32 owner : std::views::iota(0u, m_library.game_count)) {
		const Game& game = m_library.games[owner];

		for (const Account& account : std::span{game.accounts, game.account_count}) {
			for (StatsLookup& lookup : stats_lookups(m_library, owner, account)) {
				const bool fresh = account.stats.covers(lookup.game) && now - account.stats.fetched_time(lookup.game) < K_STATS_MAX_AGE_SECONDS;

				if (!fresh) {
					m_stats_fetcher.request(std::move(lookup));
				}
			}
		}
	}
}

auto App::refresh_game_stats(u32 t_game) -> void
{
	for (const AccountRef ref : m_library.visible_accounts(t_game).view()) {
		for (StatsLookup& lookup : stats_lookups(m_library, ref.game, *m_library.account(ref))) {
			m_stats_fetcher.request(std::move(lookup));
		}
	}
}

auto App::apply_valorant_stats(const StatsResult& t_result) -> bool
{
	const ValorantStats valorant = t_result.stats ? t_result.stats->valorant : ValorantStats{.fetched_at = std::time(nullptr), .unknown_riot_id = true};
	bool                changed  = false;

	for (Game& game : std::span{m_library.games, m_library.game_count}) {
		for (Account& account : std::span{game.accounts, game.account_count}) {
			if (t_result.lookup.riot_id != account.riot_id) continue;

			account.stats.valorant = valorant;
			changed                = true;
		}
	}

	return changed;
}

auto App::apply_account_stats(const StatsResult& t_result) -> bool
{
	const bool unknown = !t_result.stats && t_result.stats.error() == StatsProblem::NOT_FOUND;
	if (!t_result.stats && !unknown) return false;
	if (t_result.lookup.game == RankedGame::VALORANT) return apply_valorant_stats(t_result);

	const bool         has_tft = t_result.lookup.game == RankedGame::TFT;
	const AccountStats stats   = t_result.stats ? *t_result.stats : AccountStats{.fetched_at = std::time(nullptr), .unknown_riot_id = true, .has_tft_ranks = has_tft};
	bool               changed = false;

	for (const u32 owner : std::views::iota(0u, m_library.game_count)) {
		Game& game = m_library.games[owner];

		for (Account& account : std::span{game.accounts, game.account_count}) {
			if (t_result.lookup.riot_id != account.riot_id || t_result.lookup.region != account.region) continue;
			if (!has_tft && is_shown_in(m_library, owner, account, RankedGame::TFT)) continue;

			const ValorantStats valorant = account.stats.valorant;
			account.stats                = stats;
			account.stats.valorant       = valorant;
			changed                      = true;
		}
	}

	return changed;
}

auto App::load_profile_icons() -> void
{
	std::vector<u32> icons;

	for (const Game& game : std::span{m_library.games, m_library.game_count}) {
		for (const Account& account : std::span{game.accounts, game.account_count}) {
			if (account.stats.was_fetched()) {
				icons.push_back(account.stats.shown_icon());
			}

			if (account.stats.valorant.card_id[0] != '\0') {
				icons.push_back(account.stats.icon_in(RankedGame::VALORANT));
			}
		}
	}

	std::ranges::sort(icons);
	const auto repeated = std::ranges::unique(icons);
	icons.erase(repeated.begin(), repeated.end());

	m_assets.load_profile_icons(&m_renderer, icons);

	for (const u32 icon : icons) {
		std::vector<u8> image;

		if (read_whole_file(profile_icon_path(icon), &image)) {
			m_tray.set_profile_icon(icon, std::move(image));
		}
	}
}

auto App::save_if_due() -> void
{
	if (!m_save_due || Clock::now() < *m_save_due) return;

	m_save_due.reset();
	save_everything();
}

auto App::commit_new_vault_key() -> void
{
	if (storage::save_accounts(&m_library, &m_master_key)) {
		save_settings();
	} else if (m_replaced_vault_key) {
		m_master_key.swap(&m_replaced_vault_key->key);
		m_settings.master_key = m_replaced_vault_key->params;
		m_toasts.notify(Notification{.message = "Your vault could not be saved, so the password was not changed."});
	}

	m_replaced_vault_key.reset();
}

auto App::reset_everything() -> void
{
	if (!m_locked) return;

	if (!storage::delete_all_data()) {
		debug_log::write("app", "reset could not delete every saved file");
	}

	m_library.wipe_accounts();
	m_wipe_due.reset();
	m_save_due.reset();
	m_replaced_vault_key.reset();
	m_master_key.lock();

	Settings fresh{};
	fresh.window_width      = m_settings.window_width;
	fresh.window_height     = m_settings.window_height;
	fresh.start_with_system = m_settings.start_with_system;
	m_settings              = fresh;

	for (const u32 game : std::views::iota(0u, m_library.game_count)) {
		use_banner(game, nullptr, {});
		m_library.games[game].banner_focus_y = m_library.games[game].default_banner_focus_y;
	}

	apply_settings(storage::LoadResult::NO_FILE);
	reload_fonts();
	save_settings();
	m_unlock_screen.show_setup(true);
}

auto App::copy_password(std::string_view t_password) -> void
{
	os::set_clipboard_secret(t_password);
	m_clipboard_secret = ClipboardSecret{os::clipboard_sequence(), Clock::now() + K_CLIPBOARD_SECRET_LIFETIME};

	constexpr auto LIFETIME_SECONDS = std::chrono::duration<float>(K_CLIPBOARD_SECRET_LIFETIME).count();
	m_toasts.notify_countdown("Password copied - it clears itself in 30 seconds.", LIFETIME_SECONDS);
}

auto App::open_setup() -> void
{
	if (!os::bring_window_to_front(os::WindowKind::DIALOG)) {
		os::launch_process(os::executable_path(), "--setup");
	}
}

auto App::locate_riot_client(const Command& t_command) -> void
{
	if (m_client_picker.is_open()) return;

	os::PathRequest request{
		.kind              = os::PathKind::FILE,
		.title             = "Locate the Riot Client",
		.ok_label          = "Use this client",
		.start_path        = m_settings.riot_client_path[0] != '\0' ? std::string{m_settings.riot_client_path} : RiotClient::default_install_folder(),
		.file_type_name    = "Riot Client",
		.file_type_pattern = RiotClient::executable_name(),
	};

	m_locate_request = t_command;
	m_client_picker.open(&m_window, std::move(request));
}

auto App::take_picked_riot_client() -> void
{
	if (m_client_picker.is_open()) {
		animation::request_frame_after(K_PICKER_POLL_SECONDS);
		return;
	}

	const std::optional<std::string> picked  = m_client_picker.take_result();
	const std::optional<Command>     request = std::exchange(m_locate_request, std::nullopt);
	if (!picked || !request) return;

	const std::string client = RiotClient::executable_near(*picked);
	if (client.empty()) {
		m_toasts.notify(Notification{.message = "That isn't the Riot Client - pick RiotClientServices.exe.", .always_show = true});
		return;
	}

	copy_to(client, m_settings.riot_client_path);
	request_save();

	if (request->game && m_library.find_account(request->account) != nullptr) {
		start_login(*request->game, request->account);
	} else {
		m_toasts.notify(Notification{.message = "Riot Client location saved."});
	}
}

auto App::use_banner(u32 t_game, std::unique_ptr<BannerImage> t_custom, std::span<const u8> t_custom_bytes) -> void
{
	Game&           game = m_library.games[t_game];
	const GameInfo& info = game_info(game.launch_product);

	m_custom_banners[t_game]    = std::move(t_custom);
	game.custom_banner          = m_custom_banners[t_game] != nullptr;
	game.banner                 = game.custom_banner ? m_custom_banners[t_game]->texture() : m_assets.texture(info.banner);
	game.default_banner_focus_y = game.custom_banner ? K_CUSTOM_BANNER_FOCUS : info.banner_focus_y;
	m_tray.set_game_banner(t_game, game.custom_banner ? std::span<const u8>{t_custom_bytes} : Assets::encoded_bytes(info.banner));
}

auto App::load_custom_banner(u32 t_game) -> void
{
	std::vector<u8> bytes;
	const bool      saved = storage::read_custom_banner(m_library.games[t_game].launch_product, &bytes);

	use_banner(t_game, saved ? BannerImage::decode(&m_renderer, bytes) : nullptr, bytes);
}

auto App::play_banners(Clock::time_point t_now, bool t_shown) -> void
{
	for (const std::unique_ptr<BannerImage>& banner : std::span{m_custom_banners, m_library.game_count}) {
		if (banner == nullptr) continue;

		if (!m_settings.animations_enabled) {
			banner->rewind(t_now);
		} else if (t_shown && m_library_screen.m_visible) {
			banner->play(t_now);
		}
	}
}

auto App::choose_banner_image(u32 t_game) -> void
{
	if (m_banner_picker.is_open()) return;

	os::PathRequest request{
		.kind              = os::PathKind::FILE,
		.title             = "Choose a banner image",
		.ok_label          = "Use this image",
		.file_type_name    = "PNG, JPEG or GIF image",
		.file_type_pattern = K_BANNER_IMAGE_PATTERN,
	};

	m_banner_picker_game = t_game;
	m_banner_picker.open(&m_window, std::move(request));
}

auto App::take_picked_banner_image() -> void
{
	if (m_banner_picker.is_open()) {
		animation::request_frame_after(K_PICKER_POLL_SECONDS);
		return;
	}

	const std::optional<std::string> picked = m_banner_picker.take_result();
	const std::optional<u32>         game   = std::exchange(m_banner_picker_game, std::nullopt);
	if (!picked || !game) return;

	std::vector<u8>              bytes;
	std::unique_ptr<BannerImage> image = read_whole_file(*picked, &bytes) ? BannerImage::decode(&m_renderer, bytes) : nullptr;

	if (image == nullptr) {
		m_toasts.notify(Notification{.message = "That image couldn't be opened - pick a PNG, JPEG or GIF file.", .always_show = true});
		return;
	}

	if (!storage::save_custom_banner(m_library.games[*game].launch_product, bytes)) {
		m_toasts.notify(Notification{.message = "The banner image couldn't be saved.", .always_show = true});
		return;
	}

	Game& chosen = m_library.games[*game];
	use_banner(*game, std::move(image), bytes);
	chosen.banner_focus_y = chosen.default_banner_focus_y;
	remember_banner_position(*game);
	animation::request_frame();
}

auto App::remove_banner_image(u32 t_game) -> void
{
	Game& game = m_library.games[t_game];
	if (!game.custom_banner) return;

	storage::remove_custom_banner(game.launch_product);
	use_banner(t_game, nullptr, {});
	game.banner_focus_y = game.default_banner_focus_y;
	remember_banner_position(t_game);
	animation::request_frame();
}

auto App::start_login(u32 t_game, AccountRef t_account) -> void
{
	m_settings_panel.close();
	m_account_modal.quick_login(t_game, t_account, AfterLogin::CLOSE);
}

auto App::open_account_search() -> void
{
	if (m_locked) return;

	m_app_menu.close();
	m_context_menu.close();
	m_update_overlay.close();
	m_account_search.open();
}

// A login that runs while Pulsar isn't the window in front shows in a small window by the tray, because the app is in the tray or the Riot Client has opened over it. Once shown for a login, it follows that login to the end.
auto App::update_login_toast() -> void
{
	const std::optional<AccountRef> shown   = m_login_session.m_shown_account;
	const bool                      running = shown && !m_login_session.is_finished();

	if (running && m_window.is_hidden()) {
		m_login_toast = true;
	}

	if (!m_login_toast) return;

	const Account* account = shown ? m_library.find_account(*shown) : nullptr;
	if (account == nullptr || m_login_session.stage() == LoginStage::CANCELLED) {
		m_tray.hide_login();
		m_login_toast = false;
		return;
	}

	os::TrayLogin login{.state = os::TrayLoginState::RUNNING};

	if (!running) {
		login.state   = m_login_session.stage() == LoginStage::SUCCESS ? os::TrayLoginState::SUCCEEDED : os::TrayLoginState::FAILED;
		m_login_toast = false;
	}

	const bool left_to_user = copy_timed_steps(m_login_session.timeline(), &login);

	if (login.state == os::TrayLoginState::FAILED || left_to_user) {
		copy_to(m_login_session.m_status, login.message);
	}

	copy_to(shown_name(*account), login.name);
	copy_shown_tag(*account, login.tag);
	describe_standing(m_library.games[m_login_session.m_shown_game], *account, &login.standing);
	login.game           = m_login_session.m_shown_game;
	login.banner_focus_y = m_library.games[login.game].banner_focus_y;
	m_tray.show_login(login);
}

auto App::clear_clipboard_secret() -> void
{
	if (!m_clipboard_secret) return;

	os::clear_clipboard_if_unchanged(m_clipboard_secret->sequence);
	m_clipboard_secret.reset();
}

auto App::fill_tray_menu(os::TrayMenu* t_menu) -> void
{
	m_updater.check_for_update();
	t_menu->update       = tray_update(m_updater.stage());
	t_menu->can_unlock   = m_locked && m_settings.master_password_enabled;
	t_menu->asks_riot_id = m_settings.ask_for_riot_id;

	if (m_locked) return;

	t_menu->can_lock = m_settings.master_password_enabled;

	for (const u8 game : m_library_screen.order()) {
		if (t_menu->game_count == os::K_TRAY_MAX_GAMES) break;

		const VisibleAccounts visible = m_library.visible_accounts(game);
		const u32             room    = os::K_TRAY_MAX_ACCOUNTS - t_menu->account_count;
		const auto            listed  = visible.view().first(std::min(visible.count, room));

		os::TrayGame* entry = &t_menu->games[t_menu->game_count];
		t_menu->game_count += 1;

		copy_to(m_library.games[game].title, entry->title);
		copy_to(m_library.games[game].short_title, entry->short_title);
		entry->game           = game;
		entry->first_account  = t_menu->account_count;
		entry->banner_focus_y = m_library.games[game].banner_focus_y;
		entry->account_count  = static_cast<u32>(listed.size());

		for (const u32 row : std::views::iota(0u, entry->account_count)) {
			const Account&   account = *m_library.account(listed[row]);
			os::TrayAccount* item    = &t_menu->accounts[entry->first_account + row];

			copy_to(shown_name(account), item->name);
			copy_to(std::string_view{account.username}, item->username);
			copy_to(std::string_view{account.note}, item->note);
			copy_to(std::string_view{account.region}, item->region);
			item->game = game;
			item->row  = row;
			item->id   = (u64{listed[row].game} << std::numeric_limits<u32>::digits) | listed[row].index;

			describe_standing(m_library.games[game], account, &item->standing);
			item->has_profile_page = !profile_page_url(listed[row], ProfileSite::OPGG).empty();
		}

		t_menu->account_count += entry->account_count;
	}
}

auto App::fill_tray_account_form(u32 t_game, u32 t_row, os::TrayAccountForm* t_form) -> void
{
	const std::optional<AccountRef> ref = m_locked ? std::nullopt : m_library.visible_account(t_game, t_row);
	if (!ref) return;

	const Account& account = *m_library.account(*ref);

	t_form->editing = true;
	t_form->game    = t_game;
	t_form->row     = t_row;
	copy_to(std::string_view{account.username}, t_form->username);
	copy_to(std::string_view{account.password}, t_form->password);
	copy_to(std::string_view{account.note}, t_form->note);
	copy_to(std::string_view{account.region}, t_form->region);
	copy_to(std::string_view{account.riot_id}, t_form->riot_id);
	t_form->visible_games = account.visible_games(ref->game);
}

auto App::save_tray_account() -> void
{
	os::TrayAccountForm form;
	m_tray.take_account_form(&form);

	const std::optional<AccountRef> editing     = form.editing ? m_library.visible_account(form.game, form.row) : std::nullopt;
	const bool                      still_there = !form.editing || editing.has_value();

	if (!m_locked && still_there) {
		const AccountDetails details{
			.username      = form.username,
			.password      = form.password,
			.note          = form.note,
			.region        = form.region,
			.riot_id       = form.riot_id,
			.visible_games = form.visible_games,
		};

		const std::optional<AccountRef> saved = m_library.save_account(editing, form.game, details);
		if (saved && !editing) {
			m_login_session.follow_insert(*saved);
		}

		finish_tray_account_change();
	}

	sodium_memzero(&form, sizeof(form));
}

auto App::finish_tray_account_change() -> void
{
	m_commands.push(Command{.type = CommandType::SAVE_CHANGES});
	m_tray.reload_menu();
}

auto App::pump_input() -> void
{
	PULSAR_PROFILE_SCOPE("Input");

	m_window.pump_messages();
	m_window.m_close_to_tray = m_settings.close_to_tray && m_tray.is_icon_visible();
	m_tray.set_colors(os::TrayColors{
		.background    = mix(g_theme.surface, m_settings.accent, K_TRAY_ACCENT_TINT),
		.border        = g_theme.border,
		.separator     = g_theme.separator,
		.scroll_thumb  = g_theme.scroll_thumb,
		.shadow        = g_theme.shadow,
		.text          = g_theme.text,
		.text_dim      = g_theme.text_dim,
		.text_disabled = g_theme.text_faint,
		.accent        = m_settings.accent,
		.accent_ink    = controls::contrasting_theme_text(m_settings.accent),
		.success       = g_theme.success,
		.error         = g_theme.error,
	});

	handle_tray_event();
	m_tray.set_update(tray_update(m_updater.stage()));

	for (const os::InputEvent& event : m_window.input_events()) {
		handle_input(event);
	}
}

auto App::handle_tray_event() -> void
{
	const os::TrayEvent event = m_tray.take_event();
	if (event.type != os::TrayEventType::NONE) {
		m_last_activity = Clock::now();
	}

	switch (event.type) {
		using enum os::TrayEventType;

		case EXIT: {
			m_window.request_quit();
			break;
		}

		case SHOW_WINDOW: {
			m_window.restore();
			break;
		}

		case LOCK: {
			lock_vault();
			break;
		}

		case UNLOCK: {
			char                   password[os::K_TRAY_PASSWORD_BYTES];
			const std::string_view typed = m_tray.take_unlock_password(password);

			if (m_locked && m_settings.master_password_enabled && !typed.empty()) {
				m_unlock_screen.unlock_with(typed);
			} else if (m_locked) {
				m_tray.show_unlock_failure();
			}

			sodium_memzero(password, sizeof(password));
			break;
		}

		case RETRY_LOGIN: {
			if (!m_locked) {
				m_login_session.retry();
			}

			break;
		}

		case SHOW_UPDATES: {
			m_window.restore();
			m_commands.push(Command{.type = CommandType::OPEN_UPDATE_OVERLAY});
			break;
		}

		case QUICK_LOGIN: {
			if (m_locked) break;

			if (const auto account = m_library.visible_account(event.game, event.row)) {
				start_login(event.game, *account);
			}

			break;
		}

		case MOVE_ACCOUNT: {
			if (m_locked) break;

			const u32 moved_rows[]{event.row};
			m_library.move_visible_accounts(event.game, moved_rows, event.to_row);
			finish_tray_account_change();
			break;
		}

		case SAVE_ACCOUNT: {
			save_tray_account();
			break;
		}

		case REMOVE_ACCOUNT: {
			if (m_locked) break;

			if (const auto account = m_library.visible_account(event.game, event.row)) {
				m_library.remove_account(*account);
				m_login_session.follow_removal(*account);
				finish_tray_account_change();
			}

			break;
		}

		case COPY_USERNAME: {
			if (m_locked) break;

			if (const auto account = m_library.visible_account(event.game, event.row)) {
				os::set_clipboard_text(m_library.account(*account)->username);
			}

			break;
		}

		case COPY_PASSWORD: {
			if (m_locked) break;

			if (const auto account = m_library.visible_account(event.game, event.row)) {
				copy_password(m_library.account(*account)->password);
			}

			break;
		}

		case OPEN_OPGG_PAGE:
		case OPEN_DPM_PAGE: {
			if (m_locked) break;

			if (const auto account = m_library.visible_account(event.game, event.row)) {
				os::open_url(profile_page_url(*account, event.type == OPEN_OPGG_PAGE ? ProfileSite::OPGG : ProfileSite::DPM));
			}

			break;
		}

		case NONE: {
			break;
		}
	}
}

auto App::handle_input(const os::InputEvent& t_event) -> void
{
	m_last_activity = Clock::now();

	switch (t_event.type) {
		using enum os::InputEventType;

		case MENU_ITEM: {
			m_commands.push(Command{.type = enum_at<CommandType>(t_event.menu_item)});
			return;
		}

		case KEY_DOWN: {
			if (run_shortcut(t_event.key)) return;

			break;
		}

		case MOUSE_MOVE: {
			m_mouse = t_event.position;
			break;
		}

		case MOUSE_DOWN: {
			m_pointer_down = true;
			break;
		}

		case MOUSE_UP: {
			m_pointer_down = false;
			break;
		}

		default: {
			break;
		}
	}

	const bool consumed = m_widgets.dispatch(t_event);
	run_commands();

	const bool is_action = t_event.type == os::InputEventType::MOUSE_UP || t_event.type == os::InputEventType::KEY_DOWN || t_event.type == os::InputEventType::RIGHT_CLICK;
	if (consumed && is_action) {
		request_save();
	}
}

auto App::run_shortcut(os::Key t_key) -> bool
{
	if (m_locked || !os::modifiers().shortcut) return false;

	switch (t_key) {
		using enum os::Key;

		case L: {
			lock_vault();
			return true;
		}

		case F: {
			if (m_account_search.m_open) {
				m_account_search.close();
				return true;
			}

			if (m_account_modal.is_blocking() || m_settings_panel.is_open()) return false;

			open_account_search();
			return true;
		}

		case COMMA: {
			m_app_menu.close();

			if (m_settings_panel.is_open()) {
				m_settings_panel.close();
			} else {
				m_settings_panel.open();
			}

			return true;
		}

		default: {
			return false;
		}
	}
}

auto App::run_commands() -> void
{
	while (const std::optional<Command> command = m_commands.pop()) {
		run_command(*command);
	}
}

auto App::run_command(const Command& t_command) -> void
{
	animation::request_frame();

	switch (t_command.type) {
		using enum CommandType;

		case TOGGLE_APP_MENU: {
			if (m_app_menu.m_open) {
				m_app_menu.close();
			} else {
				m_update_overlay.close();
				m_app_menu.open(!m_locked, update_status(m_updater.stage()), t_command.anchor);
			}

			break;
		}

		case TOGGLE_UPDATE_OVERLAY: {
			if (m_update_overlay.m_open) {
				m_update_overlay.close();
			} else {
				m_update_overlay.open();
			}

			break;
		}

		case OPEN_UPDATE_OVERLAY: {
			m_update_overlay.open();
			break;
		}

		case OPEN_SETTINGS: {
			if (m_locked) break;

			// Setup can change whether Pulsar starts with the system, so the panel shows what is set now.
			m_settings.start_with_system = os::installation::starts_with_system();
			m_start_with_system          = m_settings.start_with_system;

			m_app_menu.close();
			m_settings_panel.open();
			break;
		}

		case CLOSE_SETTINGS: {
			m_settings_panel.close();
			break;
		}

		case OPEN_SETUP: {
			open_setup();
			break;
		}

		case OPEN_DATA_FOLDER: {
			const std::string directory = storage::data_directory();
			if (!directory.empty()) {
				os::open_path(directory);
			}

			break;
		}

		case OPEN_PERMISSION_SETTINGS: {
			RiotClient::open_automation_permission_settings();
			break;
		}

		case CHECK_FOR_UPDATES: {
			m_updater.check_for_update();
			m_update_overlay.begin_check();
			break;
		}

		case OPEN_GAME: {
			if (!t_command.game) break;

			m_account_modal.open(*t_command.game);
			break;
		}

		case SAVE_CHANGES: {
			request_save();
			break;
		}

		case REQUEST_NEW_MASTER_PASSWORD: {
			m_replaced_vault_key.emplace();
			m_replaced_vault_key->key.swap(&m_master_key);
			m_replaced_vault_key->params = m_settings.master_key;
			lock();
			m_unlock_screen.show_setup(true);
			break;
		}

		case VAULT_UNLOCKED: {
			wipe_locked_accounts(true);
			storage::load_accounts(&m_library, &m_master_key);
			unlock();
			break;
		}

		case VAULT_CREATED: {
			commit_new_vault_key();
			unlock();
			break;
		}

		case VAULT_UNLOCK_FAILED: {
			m_tray.show_unlock_failure();
			break;
		}

		case RESET_EVERYTHING: {
			reset_everything();
			break;
		}

		case SHOW_ACCOUNT_MENU: {
			open_account_menu(t_command);
			break;
		}

		case SHOW_TEXT_MENU: {
			open_text_menu(t_command);
			break;
		}

		case COPY_USERNAME: {
			if (const Account* account = m_account_modal.account_at_row(t_command.row)) {
				os::set_clipboard_text(account->username);
			}

			break;
		}

		case COPY_PASSWORD: {
			if (const Account* account = m_account_modal.account_at_row(t_command.row)) {
				copy_password(account->password);
			}

			break;
		}

		case EDIT_TEXT: {
			t_command.text_input->apply(t_command.text_edit);
			break;
		}

		case UNDO_DELETE: {
			m_account_modal.undo_delete();
			break;
		}

		case EDIT_ROW: {
			m_account_modal.edit_row(t_command.row);
			break;
		}

		case DELETE_ROW: {
			m_account_modal.delete_row(t_command.row);
			break;
		}

		case DELETE_PICKED_ROWS: {
			m_account_modal.delete_picked();
			break;
		}

		case LOCK_VAULT: {
			lock_vault();
			break;
		}

		case OPEN_ACCOUNT_SEARCH: {
			open_account_search();
			break;
		}

		case EDIT_ACCOUNT: {
			if (m_library.find_account(t_command.account) != nullptr) {
				m_settings_panel.close();
				m_account_modal.edit_account(t_command.account);
			}

			break;
		}

		case LOGIN_ACCOUNT: {
			if (m_library.find_account(t_command.account) != nullptr && t_command.game) {
				start_login(*t_command.game, t_command.account);
			}

			break;
		}

		case UNDO_LIBRARY_DELETE: {
			m_library_screen.m_library_view.undo_delete();
			break;
		}

		case EDIT_ACCOUNT_IN_PLACE: {
			if (m_library.find_account(t_command.account) != nullptr) {
				m_library_screen.m_library_view.edit(t_command.account);
			}

			break;
		}

		case DELETE_ACCOUNT_IN_PLACE: {
			if (m_library.find_account(t_command.account) != nullptr) {
				m_library_screen.m_library_view.delete_account(t_command.account);
			}

			break;
		}

		case DELETE_PICKED_IN_PLACE: {
			m_library_screen.m_library_view.delete_picked();
			break;
		}

		case COPY_ACCOUNT_USERNAME: {
			if (const Account* account = m_library.find_account(t_command.account)) {
				os::set_clipboard_text(account->username);
				m_toasts.notify(Notification{.message = "Username copied."});
			}

			break;
		}

		case COPY_ACCOUNT_PASSWORD: {
			if (const Account* account = m_library.find_account(t_command.account)) {
				copy_password(account->password);
			}

			break;
		}

		case OPEN_OPGG_PAGE: {
			os::open_url(profile_page_url(t_command.account, ProfileSite::OPGG));
			break;
		}

		case OPEN_DPM_PAGE: {
			os::open_url(profile_page_url(t_command.account, ProfileSite::DPM));
			break;
		}

		case REFRESH_RANKS: {
			for (const u32 game : std::views::iota(0u, m_library.game_count)) {
				if (!t_command.game || *t_command.game == game) {
					refresh_game_stats(game);
				}
			}
			break;
		}

		case LOCATE_RIOT_CLIENT: {
			locate_riot_client(t_command);
			break;
		}

		case SHOW_BANNER_MENU: {
			open_banner_menu(t_command);
			break;
		}

		case REPOSITION_BANNER: {
			m_library_screen.m_library_view.reposition_banner();
			break;
		}

		case RESET_BANNER_POSITION: {
			if (!t_command.game) break;

			Game& game          = m_library.games[*t_command.game];
			game.banner_focus_y = game.default_banner_focus_y;
			remember_banner_position(*t_command.game);
			break;
		}

		case SAVE_BANNER_POSITION: {
			if (t_command.game) {
				remember_banner_position(*t_command.game);
			}

			break;
		}

		case CHOOSE_BANNER_IMAGE: {
			if (t_command.game) {
				choose_banner_image(*t_command.game);
			}

			break;
		}

		case REMOVE_BANNER_IMAGE: {
			if (t_command.game) {
				remove_banner_image(*t_command.game);
			}

			break;
		}

		case SET_ACCOUNT_SORT: {
			if (t_command.row && *t_command.row < K_ENUM_COUNT<AccountSort>) {
				m_settings.account_sort = enum_at<AccountSort>(*t_command.row);
				request_save();
			}

			break;
		}

		case SET_ACCOUNT_ARRANGEMENT: {
			if (t_command.row && *t_command.row < K_ENUM_COUNT<AccountArrangement>) {
				m_settings.account_arrangement = enum_at<AccountArrangement>(*t_command.row);
				request_save();
			}

			break;
		}
	}
}

auto App::open_account_menu(const Command& t_command) -> void
{
	if (t_command.picked > 1) {
		open_picked_menu(t_command);
		return;
	}

	if (!t_command.row) {
		open_library_account_menu(t_command);
		return;
	}

	if (m_account_modal.account_at_row(t_command.row) == nullptr) return;

	const std::optional<u32>     row = t_command.row;
	std::vector<ContextMenuItem> items{
		{.label = "Edit", .command = Command{.type = CommandType::EDIT_ROW, .row = row}, .icon = Asset::ICON_EDIT_BOX},
		{.label = "Delete", .command = Command{.type = CommandType::DELETE_ROW, .row = row}, .icon = Asset::ICON_TRASH, .destructive = true},
		{.label = "Copy username", .command = Command{.type = CommandType::COPY_USERNAME, .row = row}, .icon = Asset::ICON_COPY, .separated = true},
		{.label = "Copy password", .command = Command{.type = CommandType::COPY_PASSWORD, .row = row}, .icon = Asset::ICON_KEY},
	};

	if (const std::optional<AccountRef> account = m_account_modal.row_account(row)) {
		add_profile_items(*account, &items);
	}

	m_context_menu.open(t_command.position, items, m_window.size());
}

auto App::open_library_account_menu(const Command& t_command) -> void
{
	const Account* account = m_library.find_account(t_command.account);
	if (account == nullptr) return;

	const AccountRef             target = t_command.account;
	const Command                remove{.type = CommandType::DELETE_ACCOUNT_IN_PLACE, .account = target};
	const Command                copy_username{.type = CommandType::COPY_ACCOUNT_USERNAME, .account = target};
	std::vector<ContextMenuItem> items{
		{.label = "Edit", .command = Command{.type = CommandType::EDIT_ACCOUNT_IN_PLACE, .account = target}, .icon = Asset::ICON_EDIT_BOX},
		{.label = "Delete", .command = remove, .icon = Asset::ICON_TRASH, .destructive = true},
		{.label = "Copy username", .command = copy_username, .icon = Asset::ICON_COPY, .separated = true},
		{.label = "Copy password", .command = Command{.type = CommandType::COPY_ACCOUNT_PASSWORD, .account = target}, .icon = Asset::ICON_KEY},
	};

	add_profile_items(target, &items);
	m_context_menu.open(t_command.position, items, m_window.size());
}

auto App::add_profile_items(AccountRef t_account, std::vector<ContextMenuItem>* t_items) const -> void
{
	if (profile_page_url(t_account, ProfileSite::OPGG).empty()) return;

	t_items->push_back({.label = "Open on OP.GG", .command = Command{.type = CommandType::OPEN_OPGG_PAGE, .account = t_account}, .icon = Asset::ICON_ACCOUNT, .separated = true});
	t_items->push_back({.label = "Open on DPM.LOL", .command = Command{.type = CommandType::OPEN_DPM_PAGE, .account = t_account}, .icon = Asset::ICON_ACCOUNT});
}

auto App::profile_page_url(AccountRef t_account, ProfileSite t_site) const -> std::string
{
	const Account*              account = m_library.find_account(t_account);
	const std::optional<RiotId> riot_id = account != nullptr ? parse_riot_id(account->riot_id) : std::nullopt;
	if (!riot_id || account->region[0] == '\0' || !has_league_profile(m_library.games[t_account.game])) return {};

	if (t_site == ProfileSite::DPM) return opgg::dpm_page_url(*riot_id);

	const bool tft = account_badges::ranked_game(m_library.games[t_account.game]) == RankedGame::TFT;

	return tft ? opgg::tft_page_url(*riot_id, account->region) : opgg::league_page_url(*riot_id, account->region);
}

auto App::open_picked_menu(const Command& t_command) -> void
{
	const CommandType      remove = !t_command.row ? CommandType::DELETE_PICKED_IN_PLACE : CommandType::DELETE_PICKED_ROWS;
	const std::string_view label  = format_into(m_picked_label, "Delete {} accounts", t_command.picked);

	const ContextMenuItem items[]{
		{.label = label, .command = Command{.type = remove}, .icon = Asset::ICON_TRASH, .destructive = true},
	};

	m_context_menu.open(t_command.position, items, m_window.size());
}

auto App::open_text_menu(const Command& t_command) -> void
{
	TextInput* input = t_command.text_input;

	const auto item = [input](std::string_view t_label, TextEdit t_edit, std::string_view t_shortcut) {
		const Command edit{.type = CommandType::EDIT_TEXT, .text_input = input, .text_edit = t_edit};

		return ContextMenuItem{t_label, edit, input->can_apply(t_edit), t_shortcut};
	};

	const ContextMenuItem items[]{
		item("Cut", TextEdit::CUT, PULSAR_SHORTCUT_KEY "+X"),
		item("Copy", TextEdit::COPY, PULSAR_SHORTCUT_KEY "+C"),
		item("Paste", TextEdit::PASTE, PULSAR_SHORTCUT_KEY "+V"),
		item("Select all", TextEdit::SELECT_ALL, PULSAR_SHORTCUT_KEY "+A"),
	};

	m_context_menu.open(t_command.position, items, m_window.size());
}

auto App::open_banner_menu(const Command& t_command) -> void
{
	if (!t_command.game) return;

	const Game&           game = m_library.games[*t_command.game];
	const ContextMenuItem items[]{
		{.label = "Reposition banner", .command = Command{.type = CommandType::REPOSITION_BANNER, .game = t_command.game}, .icon = Asset::ICON_IMAGE},
		{.label = "Reset position", .command = Command{.type = CommandType::RESET_BANNER_POSITION, .game = t_command.game}, .enabled = game.banner_focus_y != game.default_banner_focus_y, .icon = Asset::ICON_RESET},
		{.label = "Change banner image", .command = Command{.type = CommandType::CHOOSE_BANNER_IMAGE, .game = t_command.game}, .icon = Asset::ICON_FOLDER_OPEN, .separated = true},
		{.label = "Use default banner", .command = Command{.type = CommandType::REMOVE_BANNER_IMAGE, .game = t_command.game}, .enabled = game.custom_banner, .icon = Asset::ICON_TRASH},
	};

	m_context_menu.open(t_command.position, items, m_window.size());
}

auto App::saved_banner_focus(std::string_view t_game) const -> std::optional<float>
{
	for (const BannerPosition& position : std::span{m_settings.banner_positions, m_settings.banner_position_count}) {
		if (std::string_view{position.game} == t_game) return position.focus_y;
	}

	return std::nullopt;
}

auto App::remember_banner_position(u32 t_game) -> void
{
	const Game&     game       = m_library.games[t_game];
	const std::span positions  = std::span{m_settings.banner_positions, m_settings.banner_position_count};
	const auto      found      = std::ranges::find(positions, game.title, [](const BannerPosition& t_position) { return std::string_view{t_position.game}; });
	const bool      is_default = game.banner_focus_y == game.default_banner_focus_y;

	if (found != positions.end() && is_default) {
		*found = positions.back();
		m_settings.banner_position_count -= 1;
	} else if (found != positions.end()) {
		found->focus_y = game.banner_focus_y;
	} else if (!is_default && m_settings.banner_position_count < K_MAX_GAME_ORDER) {
		BannerPosition& added = m_settings.banner_positions[m_settings.banner_position_count];
		copy_to(game.title, added.game);
		added.focus_y = game.banner_focus_y;
		m_settings.banner_position_count += 1;
	}

	request_save();
}

auto App::announce_update_stage() -> void
{
	const UpdateStage stage = m_updater.stage();
	if (stage == m_announced_update_stage) return;

	m_announced_update_stage = stage;

	const Command open_updates{.type = CommandType::OPEN_UPDATE_OVERLAY};
	const bool    watching  = m_update_overlay.m_open || m_update_overlay.wants_status();
	const bool    available = stage == UpdateStage::AVAILABLE || stage == UpdateStage::MANUAL_UPGRADE_REQUIRED;
	if (watching) return;

	if (available) {
		char                   message[96];
		const std::string_view text = format_into(message, "Version {} available", std::string_view{m_updater.m_manifest.version});
		m_toasts.notify(Notification{.message = text, .icon = Asset::ICON_DOWNLOAD, .on_click = open_updates});
	} else if (stage == UpdateStage::UPDATE_FAILED) {
		m_toasts.notify(Notification{.message = "The update could not be installed.", .icon = Asset::ICON_UPDATE, .on_click = open_updates});
	}
}

auto App::announce_first_run_after_update() -> void
{
	if (m_locked || !std::exchange(m_just_updated, false)) return;

	const std::string_view notes_version = m_settings.release_notes_version;
	const std::string_view notes         = m_settings.release_notes;

	if (notes_version == K_APP_VERSION && !notes.empty()) {
		m_update_overlay.show_release_notes(notes_version, notes);
		m_settings.release_notes_version[0] = '\0';
		m_settings.release_notes[0]         = '\0';
		request_save();
		return;
	}

	char                   message[96];
	const std::string_view text = format_into(message, "Updated to {}", K_APP_VERSION);
	m_toasts.notify(Notification{.message = text, .icon = Asset::ICON_UPDATE});
}

auto App::announce_unreadable_storage() -> void
{
	if (m_unreadable_storage_announced || (storage::can_save_settings() && storage::can_save_accounts())) return;

	m_unreadable_storage_announced = true;
	m_toasts.notify(Notification{.message = "Saved data could not be read - changes will not be kept"});
}

auto App::relaunch_if_update_installed() -> void
{
	if (!m_updater.consume_ready_to_relaunch()) return;

	copy_to(m_updater.m_manifest.version, m_settings.release_notes_version);
	copy_to(m_updater.m_manifest.notes, m_settings.release_notes);
	save_everything();

	// The replacement build would otherwise find this process's mutex and exit as a duplicate.
	m_instance_guard.release();

	os::launch_process(os::executable_path());
	m_window.request_quit();
}

auto App::redraw_while_resizing() -> void
{
	if (m_window.m_physical_width == 0 || m_window.m_physical_height == 0) return;

	m_renderer.resize(&m_window);
	frame();
}

auto App::reload_fonts() -> bool
{
	const auto load = [this] { return m_fonts.load(&m_renderer, m_settings.font_name, m_settings.font_size, m_settings.secondary_font_size, m_window.m_dpi_scale); };

	if (load()) return true;

	copy_to(Settings{}.font_name, m_settings.font_name);

	return load();
}

auto App::recover_graphics() -> void
{
	if (!m_renderer.is_device_lost()) return;

	if (Clock::now() < m_graphics_retry_at || !m_renderer.recover(&m_window)) {
		m_graphics_retry_at = std::max(m_graphics_retry_at, Clock::now() + K_GRAPHICS_RETRY);
		animation::request_frame_after(std::chrono::duration<float>(K_GRAPHICS_RETRY).count());
		return;
	}

	m_assets.restore(&m_renderer);

	for (const u32 game : std::views::iota(0u, m_library.game_count)) {
		load_custom_banner(game);
	}

	load_profile_icons();
	m_snowfall.create_texture(&m_renderer);
	m_rainfall.create_texture(&m_renderer);
	std::ignore = reload_fonts();
	animation::request_frame();
}

auto App::frame() -> void
{
	if (m_in_frame) return;

	m_in_frame = true;
	PULSAR_PROFILE_FRAME_BEGIN();

	const auto  now           = std::chrono::steady_clock::now();
	const float delta_seconds = std::chrono::duration<float>(now - m_last_frame_time).count();
	m_last_frame_time         = now;
	m_intro                   = animation::step_toward(m_intro, 1.0f, K_INTRO_SECONDS, std::min(delta_seconds, K_INTRO_MAX_STEP));

	const Vec2 restored = m_window.restored_size();
	if (restored.x >= K_MIN_WINDOW_WIDTH && restored.y >= K_MIN_WINDOW_HEIGHT) {
		m_settings.window_width  = static_cast<u32>(std::lround(restored.x));
		m_settings.window_height = static_cast<u32>(std::lround(restored.y));
	}

	// The games stay drawn under the lock screen until it covers them, so locking fades over them instead of blanking first.
	m_library_screen.m_visible = !m_locked || !m_unlock_screen.covers_window();
	set_chrome_floats(m_library_screen.m_visible);
	m_library_screen.m_rail_top = m_window.m_native_controls_width > 0.0f ? K_TITLE_BAR_HEIGHT : 0.0f;
	m_library_screen.m_bounds   = chrome_floats() ? Rect{0.0f, 0.0f, m_window.size().x, m_window.size().y} : content_rect(m_window.size());
	m_library_screen.m_cover    = m_settings_panel.open_amount();
	m_settings_panel.m_bounds   = m_library_screen.library_pane();
	set_pixel_scale(m_window.m_dpi_scale);
	set_caret_style(m_settings.caret_style, m_settings.caret_trail, m_settings.caret_trail_strength);
	set_caret_blinks(m_settings.caret_blink);
	controls::set_glass(m_renderer.supports_backdrop_blur(), m_settings.glass, m_settings.glass_tint, m_settings.glass_blur);
	update_theme(delta_seconds);

	{
		PULSAR_PROFILE_SCOPE("Widgets.Update");
		m_login_session.update(delta_seconds);
		update_login_toast();
		m_widgets.update(m_mouse, delta_seconds);
	}

	m_truncation_hint.update(delta_seconds, m_pointer_down);

	if (!m_window.m_mouse_over_resize_border) {
		m_window.set_cursor(m_widgets.cursor());
	}

	const bool shown = !m_window.is_minimized() && !m_window.is_hidden();
	play_banners(now, shown);

	const Weather weather = m_settings.animations_enabled ? m_settings.weather : Weather::OFF;
	const Rect    whole_window{0.0f, 0.0f, m_window.size().x, m_window.size().y};
	const Rect    weather_area = chrome_floats() ? whole_window : content_rect(m_window.size());

	if (weather != Weather::SNOW) {
		m_snowfall.clear();
	} else if (shown) {
		m_snowfall.update(delta_seconds, weather_area, m_window.is_focused(), m_settings.snow_speed, m_settings.snow_angle);
	}

	if (weather != Weather::RAIN) {
		m_rainfall.clear();
	} else if (shown) {
		m_rainfall.update(delta_seconds, weather_area, m_window.is_focused(), m_settings.rain_speed, m_settings.rain_angle);
	}

	if (shown) {
		render();
	}

	PULSAR_PROFILE_FRAME_END();
	m_in_frame = false;
}

auto App::is_title_bar_control(Vec2 t_point) const -> bool
{
	const TitleBarLayout layout = m_title_bar.layout();
	if (layout.button_at(t_point) != TitleBarButton::NONE) return true;
	if (m_app_menu.is_blocking() || m_context_menu.is_blocking()) return true;

	return layout.floating && (t_point.y >= K_FLOATING_BAR_HEIGHT || m_library_screen.is_over_rail_menu(t_point));
}

auto App::draw_status_bar() -> void
{
	if (chrome_floats()) return;

	const Vec2 window = m_window.size();
	const Rect status_bar{0.0f, window.y - K_STATUS_BAR_HEIGHT, window.x, K_STATUS_BAR_HEIGHT};
	const Rect title_seam{0.0f, K_TITLE_BAR_HEIGHT, window.x, 1.0f};
	const Rect status_seam{0.0f, status_bar.y - 1.0f, window.x, 1.0f};

	m_draw_list.add_rect(title_seam, g_theme.chrome_seam);
	m_draw_list.add_rect(status_seam, g_theme.chrome_seam);
	m_draw_list.add_rect(status_bar, g_theme.chrome);

	const Font& font   = m_fonts.secondary;
	const float mark_y = status_bar.y + (K_STATUS_BAR_HEIGHT - K_STATUS_MARK_SIZE) * 0.5f;
	const Rect  mark{K_STATUS_PADDING, mark_y, K_STATUS_MARK_SIZE, K_STATUS_MARK_SIZE};
	const float baseline        = font.centered_baseline(status_bar) - K_STATUS_BASELINE_NUDGE;
	const bool  protected_vault = m_settings.master_password_enabled;

	controls::draw_lock(&m_draw_list, mark, g_theme.text_dim, g_theme.chrome, !m_locked);

	std::string_view state = "Vault unlocked";
	if (m_locked) {
		state = "Vault locked";
	} else if (!protected_vault) {
		state = "No master password";
	}

	const Vec2 state_baseline{mark.right() + K_STATUS_MARK_GAP, baseline};
	draw_text(&m_draw_list, font, state_baseline, state, g_theme.text_dim);

	if (!m_locked && protected_vault && m_settings.auto_lock_minutes != 0) {
		const float state_end = state_baseline.x + text_width(font, state);
		draw_auto_lock_countdown(state_end, baseline);
	}
}

auto App::draw_auto_lock_countdown(float t_x, float t_baseline) -> void
{
	using std::chrono::seconds;

	const Font& font      = m_fonts.secondary;
	const auto  limit     = std::chrono::minutes(m_settings.auto_lock_minutes);
	const auto  idle      = std::chrono::duration_cast<seconds>(Clock::now() - m_last_activity);
	const auto  remaining = std::max(seconds(1), limit - idle);
	const auto  minutes   = static_cast<u32>(std::chrono::ceil<std::chrono::minutes>(remaining).count());

	char                   countdown[48];
	const std::string_view text  = format_into(countdown, "auto-locks in {} min", minutes);
	const float            dot_y = t_baseline - font.ascent * K_STATUS_DOT_RISE - K_STATUS_DOT_SIZE * 0.5f;
	const Rect             dot{t_x + K_STATUS_DOT_GAP, dot_y, K_STATUS_DOT_SIZE, K_STATUS_DOT_SIZE};
	const Vec2             text_baseline{dot.right() + K_STATUS_DOT_GAP, t_baseline};
	const auto             next_minute_in = remaining - std::chrono::minutes(minutes - 1);
	const float            redraw_after   = std::chrono::duration<float>(next_minute_in).count() + K_COUNTDOWN_REDRAW_LAG;

	m_draw_list.add_rounded_rect(dot, rounded(K_STATUS_DOT_SIZE * 0.5f), g_theme.text_faint);
	draw_text(&m_draw_list, font, text_baseline, text, g_theme.text_faint);
	animation::request_frame_after(redraw_after);
}

auto App::render() -> void
{
	PULSAR_PROFILE_SCOPE("Render");

	m_draw_list.clear();

	const Vec2  window = m_window.size();
	const Rect  whole_window{0.0f, 0.0f, window.x, window.y};
	const Color backdrop = g_theme.window;
	m_draw_list.add_backdrop(whole_window, backdrop, backdrop, backdrop, backdrop);

	const float intro       = 1.0f - std::pow(1.0f - m_intro, 3.0f);
	const bool  in_intro    = intro < 1.0f;
	const float intro_scale = lerp(K_INTRO_START_SCALE, 1.0f, intro);
	if (in_intro) {
		m_draw_list.push_scale(whole_window.center(), intro_scale);
	}

	begin_truncation_probe(&m_draw_list, m_mouse);
	draw_status_bar();
	m_snowfall.draw(&m_draw_list);
	m_rainfall.draw(&m_draw_list);

	{
		PULSAR_PROFILE_SCOPE("Render.BuildGeometry");
		m_widgets.draw(&m_draw_list);
		m_truncation_hint.capture(&m_draw_list);
		m_truncation_hint.draw(&m_draw_list, content_rect(m_window.size()));

		if (in_intro) {
			const Color cover = faded(backdrop, to_alpha(1.0f - intro));

			m_draw_list.pop_scale();
			m_draw_list.add_rect(whole_window, cover);
		}

		m_draw_list.finish();
	}

	m_renderer.m_backdrop = Backdrop{.style = m_settings.background_style, .intensity = m_settings.background_intensity, .light = m_settings.background_light ? m_settings.background_light_intensity : 0.0f, .grain = m_settings.background_grain ? m_settings.background_grain_intensity : 0.0f};
	m_renderer.render(&m_draw_list, g_theme.window);
}

auto App::run() -> void
{
	while (!m_window.m_should_quit) {
		pump_input();
		announce_first_run_after_update();
		announce_unreadable_storage();
		frame();
		recover_graphics();

		m_updater.update();
		announce_update_stage();
		run_commands();
		take_picked_riot_client();
		take_picked_banner_image();
		relaunch_if_update_installed();
		save_if_due();
		refresh_account_stats();
		lock_if_idle();
		wipe_locked_accounts(m_window.is_hidden() || m_window.is_minimized());
		if (m_clipboard_secret && Clock::now() >= m_clipboard_secret->clear_at) {
			clear_clipboard_secret();
		}

		m_window.set_excluded_from_capture(m_settings.hide_from_capture);
		debug_log::set_enabled(m_settings.write_diagnostic_log);
		account_badges::set_profiles_shown(m_settings.look_up_ranks);
		account_badges::set_rank_border(m_settings.rank_border);
		account_badges::set_rank_emblem(m_settings.rank_emblem);

		if (m_settings.start_with_system != m_start_with_system) {
			m_start_with_system = m_settings.start_with_system;
			os::installation::set_starts_with_system(m_start_with_system);
		}

		const float requested_wait = animation::take_idle_wait(K_IDLE_POLL_SECONDS);
		const float wait           = m_window.is_hidden() || m_window.is_minimized() ? K_IDLE_POLL_SECONDS : requested_wait;

		if (wait > 0.0f && m_window.wait_for_messages(wait)) {
			m_last_frame_time = std::chrono::steady_clock::now() - K_RESUME_FRAME_TIME;
		}

		debug_log::mark_ui_thread_alive();
	}

	save_everything();
	clear_clipboard_secret();
}
