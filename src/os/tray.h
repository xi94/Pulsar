#pragma once

#include <functional>
#include <memory>
#include <optional>
#include <span>
#include <string_view>
#include <vector>

#include "core/account_stats.h"
#include "core/types.h"

namespace os {

enum class TrayEventType : u8 {
	NONE,
	SHOW_WINDOW,
	LOCK,
	EXIT,
	QUICK_LOGIN,
	RETRY_LOGIN,
	SHOW_UPDATES,
	UNLOCK,
	MOVE_ACCOUNT,
	SAVE_ACCOUNT,
	REMOVE_ACCOUNT,
	COPY_USERNAME,
	COPY_PASSWORD,
	OPEN_OPGG_PAGE,
	OPEN_DPM_PAGE,
};

// An account is named by its game and its row among that game's accounts. A move also names the row it lands on.
struct TrayEvent {
	TrayEventType type   = TrayEventType::NONE;
	u32           game   = 0;
	u32           row    = 0;
	u32           to_row = 0;
};

constexpr u32 K_TRAY_MAX_GAMES       = 16;
constexpr u32 K_TRAY_MAX_ACCOUNTS    = 256;
constexpr u32 K_TRAY_PASSWORD_LENGTH = 128;
constexpr u32 K_TRAY_PASSWORD_BYTES  = K_TRAY_PASSWORD_LENGTH * 4;

struct TrayGame {
	char  title[64];
	char  short_title[16];
	u32   game;
	u32   first_account;
	u32   account_count;
	float banner_focus_y;
};

constexpr usize K_TRAY_NAME_CAPACITY = 64;
constexpr usize K_TRAY_TAG_CAPACITY  = 24;

struct TrayStanding {
	bool                 show_profile = false;
	bool                 blank_icon   = false;
	bool                 looking_up   = false;
	u32                  icon         = 0;
	std::optional<u32>   crest;
	bool                 unranked = false;
	char                 tier[32]{};
	char                 points[24]{};
	std::optional<Color> tier_color;
	std::optional<u32>   frame;
	float                frame_width_per_icon  = 0.0f;
	float                frame_center_from_top = 0.0f;
};

struct TrayAccount {
	char         name[K_TRAY_NAME_CAPACITY];
	char         username[64];
	char         note[32];
	char         region[8];
	u32          game;
	u32          row;
	u64          id;
	bool         has_profile_page;
	TrayStanding standing;
};

struct TrayAccountForm {
	bool editing = false;
	u32  game    = 0;
	u32  row     = 0;
	char username[64]{};
	char password[128]{};
	char note[32]{};
	char region[8]{};
	char riot_id[K_RIOT_ID_CAPACITY]{};
	u16  visible_games = 0;
};

struct TrayColors {
	Color background;
	Color border;
	Color separator;
	Color scroll_thumb;
	Color shadow;
	Color text;
	Color text_dim;
	Color text_disabled;
	Color accent;
	Color accent_ink;
	Color success;
	Color error;

	auto operator==(const TrayColors&) const -> bool = default;
};

enum class TrayUpdate : u8 {
	NONE,
	AVAILABLE,
	INSTALLING,
};

enum class TrayLoginState : u8 {
	RUNNING,
	SUCCEEDED,
	FAILED,
};

enum class TrayStepState : u8 {
	WAITING,
	RUNNING,
	DONE,
	FAILED,
	LEFT_TO_USER,
};

constexpr u32 K_TRAY_MAX_LOGIN_STEPS = 3;

struct TrayLoginStep {
	char          label[32]{};
	TrayStepState state   = TrayStepState::WAITING;
	float         seconds = 0.0f;
};

struct TrayLogin {
	TrayLoginState state = TrayLoginState::RUNNING;
	char           name[K_TRAY_NAME_CAPACITY]{};
	char           tag[K_TRAY_TAG_CAPACITY]{};
	TrayStanding   standing;
	u32            game           = 0;
	float          banner_focus_y = 0.0f;
	char           message[160]{};
	TrayLoginStep  steps[K_TRAY_MAX_LOGIN_STEPS]{};
	u32            step_count    = 0;
	float          total_seconds = 0.0f;
};

struct TrayMenu {
	TrayGame    games[K_TRAY_MAX_GAMES];
	u32         game_count;
	TrayAccount accounts[K_TRAY_MAX_ACCOUNTS];
	u32         account_count;
	bool        locked;
	bool        can_lock;
	bool        can_unlock;
	bool        asks_riot_id;
	TrayUpdate  update;
};

class Tray {
  public:
	Tray();
	~Tray();

	Tray(const Tray&)                    = delete;
	auto operator=(const Tray&) -> Tray& = delete;

	auto create(std::string_view t_tooltip) -> bool;

	auto on_menu_open(std::function<void(TrayMenu*)> t_fill_menu) -> void;
	auto on_account_edit(std::function<void(u32 t_game, u32 t_row, TrayAccountForm*)> t_fill_form) -> void;
	auto set_game_icon(u32 t_game, std::span<const u8> t_png) -> void;
	auto set_profile_icon(u32 t_icon, std::vector<u8> t_image) -> void;
	auto set_rank_crest(u32 t_crest, std::span<const u8> t_png) -> void;
	auto set_rank_frame(u32 t_frame, std::span<const u8> t_png) -> void;
	auto set_game_banner(u32 t_game, std::span<const u8> t_encoded) -> void;
	auto set_colors(const TrayColors& t_colors) -> void;
	auto set_locked(bool t_locked) -> void;
	auto set_update(TrayUpdate t_update) -> void;

	// A finished login closes itself after a moment.
	auto show_login(const TrayLogin& t_login) -> void;
	auto hide_login() -> void;

	[[nodiscard]] auto is_icon_visible() const -> bool;
	[[nodiscard]] auto take_event() -> TrayEvent;

	// The master password typed into the tray menu, as UTF-8 in t_out. The tray forgets its own copy as it hands it over.
	[[nodiscard]] auto take_unlock_password(std::span<char> t_out) -> std::string_view;
	auto show_unlock_failure() -> void;

	auto take_account_form(TrayAccountForm* t_form) -> void;
	auto reload_menu() -> void;

  private:
	struct Native;

	std::unique_ptr<Native> m_native;
};

}
