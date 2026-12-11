#pragma once

#include <chrono>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "core/crypto.h"
#include "core/library.h"
#include "core/settings.h"
#include "core/stats_fetcher.h"
#include "core/storage.h"
#include "core/updater.h"
#include "gfx/assets.h"
#include "gfx/banner_image.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "os/path_picker.h"
#include "os/process.h"
#include "os/tray.h"
#include "os/window.h"
#include "render/renderer.h"
#include "ui/account_modal.h"
#include "ui/account_search.h"
#include "ui/app_menu.h"
#include "ui/commands.h"
#include "ui/context_menu.h"
#include "ui/library_screen.h"
#include "ui/login_session.h"
#include "ui/profiler_overlay.h"
#include "ui/rainfall.h"
#include "ui/settings_panel.h"
#include "ui/snowfall.h"
#include "ui/title_bar.h"
#include "ui/toasts.h"
#include "ui/truncation_hint.h"
#include "ui/unlock_screen.h"
#include "ui/update_overlay.h"
#include "ui/widget.h"

class App {
  public:
	enum class StartResult : u8 {
		OK,
		ALREADY_RUNNING,
		FAILED,
	};

	App();

	App(const App&)                    = delete;
	auto operator=(const App&) -> App& = delete;

	[[nodiscard]] auto start(bool t_from_startup) -> StartResult;
	auto run() -> void;

  private:
	using Clock = std::chrono::steady_clock;

	struct VaultKey {
		MasterKey       key;
		MasterKeyParams params;
	};

	enum class ProfileSite : u8 {
		OPGG,
		DPM,
	};

	struct ClipboardSecret {
		u32               sequence;
		Clock::time_point clear_at;
	};

	[[nodiscard]] auto create_graphics() -> bool;
	auto add_games() -> void;
	auto stack_widgets() -> void;
	auto apply_settings(storage::LoadResult t_load_result) -> void;
	auto lock() -> void;
	auto unlock() -> void;
	auto lock_vault() -> void;
	auto lock_if_idle() -> void;
	auto wipe_locked_accounts(bool t_now) -> void;

	auto apply_game_order() -> void;
	auto save_settings() -> void;
	auto save_everything() -> void;
	auto request_save() -> void;
	auto save_if_due() -> void;
	auto refresh_account_stats() -> void;
	auto request_stale_stats() -> void;
	auto refresh_game_stats(u32 t_game) -> void;
	auto apply_account_stats(const StatsResult& t_result) -> bool;
	auto apply_valorant_stats(const StatsResult& t_result) -> bool;
	auto load_profile_icons() -> void;
	auto commit_new_vault_key() -> void;
	auto reset_everything() -> void;
	auto copy_password(std::string_view t_password) -> void;
	auto open_account_search() -> void;
	auto start_login(u32 t_game, AccountRef t_account) -> void;
	auto open_setup() -> void;
	auto locate_riot_client(const Command& t_command) -> void;
	auto take_picked_riot_client() -> void;
	auto choose_banner_image(u32 t_game) -> void;
	auto take_picked_banner_image() -> void;
	auto remove_banner_image(u32 t_game) -> void;
	auto load_custom_banner(u32 t_game) -> void;
	auto use_banner(u32 t_game, std::unique_ptr<BannerImage> t_custom, std::span<const u8> t_custom_bytes) -> void;
	auto play_banners(Clock::time_point t_now, bool t_shown) -> void;
	auto clear_clipboard_secret() -> void;

	auto pump_input() -> void;
	auto handle_tray_event() -> void;
	auto handle_input(const os::InputEvent& t_event) -> void;
	auto run_shortcut(os::Key t_key) -> bool;
	auto run_commands() -> void;
	auto run_command(const Command& t_command) -> void;
	auto open_account_menu(const Command& t_command) -> void;
	auto open_library_account_menu(const Command& t_command) -> void;
	auto open_picked_menu(const Command& t_command) -> void;
	auto open_text_menu(const Command& t_command) -> void;
	auto open_banner_menu(const Command& t_command) -> void;
	auto remember_banner_position(u32 t_game) -> void;
	[[nodiscard]] auto saved_banner_focus(std::string_view t_game) const -> std::optional<float>;
	auto add_profile_items(AccountRef t_account, std::vector<ContextMenuItem>* t_items) const -> void;
	[[nodiscard]] auto profile_page_url(AccountRef t_account, ProfileSite t_site) const -> std::string;
	auto fill_tray_menu(os::TrayMenu* t_menu) -> void;
	auto fill_tray_account_form(u32 t_game, u32 t_row, os::TrayAccountForm* t_form) -> void;
	auto save_tray_account() -> void;
	auto finish_tray_account_change() -> void;
	auto update_login_toast() -> void;

	auto announce_update_stage() -> void;
	auto announce_first_run_after_update() -> void;
	auto announce_unreadable_storage() -> void;
	auto relaunch_if_update_installed() -> void;

	auto redraw_while_resizing() -> void;
	auto reload_fonts() -> bool;
	auto recover_graphics() -> void;
	auto frame() -> void;
	auto render() -> void;
	[[nodiscard]] auto is_title_bar_control(Vec2 t_point) const -> bool;
	auto draw_status_bar() -> void;
	auto draw_auto_lock_countdown(float t_x, float t_baseline) -> void;

	os::SingleInstanceGuard m_instance_guard;
	Settings                m_settings;
	Library                 m_library;
	MasterKey               m_master_key;
	Updater                 m_updater;
	StatsFetcher            m_stats_fetcher;
	CommandQueue            m_commands;
	LoginSession            m_login_session;

	os::Window m_window;
	Renderer   m_renderer;
	Assets     m_assets;
	Fonts      m_fonts;
	os::Tray   m_tray;
	DrawList   m_draw_list;

	LibraryScreen  m_library_screen;
	Snowfall       m_snowfall;
	Rainfall       m_rainfall;
	Toasts         m_toasts;
	AccountModal   m_account_modal;
	SettingsPanel  m_settings_panel;
	UnlockScreen   m_unlock_screen;
	AppMenu        m_app_menu;
	UpdateOverlay  m_update_overlay;
	AccountSearch  m_account_search;
	ContextMenu    m_context_menu;
	char           m_picked_label[32]{};
	TitleBar       m_title_bar;
	TruncationHint m_truncation_hint;
#ifdef PULSAR_PROFILING
	ProfilerOverlay m_profiler_overlay;
#endif
	WidgetStack m_widgets;

	bool        m_locked                       = true;
	bool        m_just_updated                 = false;
	bool        m_unreadable_storage_announced = false;
	bool        m_in_frame                     = false;
	bool        m_start_with_system            = false;
	UpdateStage m_announced_update_stage       = UpdateStage::IDLE;
	Vec2        m_mouse{-1.0f, -1.0f};
	bool        m_pointer_down = false;
	bool        m_login_toast  = false;

	std::chrono::steady_clock::time_point m_start_time;
	std::chrono::steady_clock::time_point m_last_frame_time;
	float                                 m_intro = 0.0f;
	Clock::time_point                     m_last_activity;

	std::optional<Clock::time_point> m_save_due;
	Clock::time_point                m_stats_check_due;
	std::optional<Clock::time_point> m_wipe_due;
	Clock::time_point                m_graphics_retry_at;
	std::optional<VaultKey>          m_replaced_vault_key;
	std::optional<ClipboardSecret>   m_clipboard_secret;

	os::PathPicker         m_client_picker;
	std::optional<Command> m_locate_request;

	os::PathPicker               m_banner_picker;
	std::optional<u32>           m_banner_picker_game;
	std::unique_ptr<BannerImage> m_custom_banners[K_MAX_GAMES];
};
