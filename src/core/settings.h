#pragma once

#include <string_view>

#include "core/app_identity.h"
#include "core/crypto.h"
#include "core/enum_array.h"
#include "core/types.h"

constexpr u32 K_MAX_GAME_ORDER = 16;
constexpr u32 K_MAX_GAME_TITLE = 48;
constexpr u32 K_PATH_CAPACITY  = 1024;

struct BannerPosition {
	char  game[K_MAX_GAME_TITLE]{};
	float focus_y = 0.0f;
};

enum class ThemeKind : u8 {
	DARK,
	LIGHT,
	FOREST,
	OCEAN,
	PINK,
	BLOSSOM,
	GRUVBOX,
	CATPPUCCIN_MOCHA,
	CATPPUCCIN_LATTE,
	NORD,
	DRACULA,
	TOKYO_NIGHT,
	ROSE_PINE,
	COUNT,
};

struct OptionLabel {
	std::string_view id;
	std::string_view name;
};

constexpr EnumArray<ThemeKind, OptionLabel> K_THEME_LABELS{{
	{"dark", "Dark"},
	{"light", "Light"},
	{"forest", "Forest"},
	{"ocean", "Ocean"},
	{"pink", "Pink"},
	{"blossom", "Blossom"},
	{"gruvbox", "Gruvbox"},
	{"catppuccin_mocha", "Catppuccin Mocha"},
	{"catppuccin_latte", "Catppuccin Latte"},
	{"nord", "Nord"},
	{"dracula", "Dracula"},
	{"tokyo_night", "Tokyo Night"},
	{"rose_pine", "Rose Pine"},
}};

constexpr EnumArray<BackgroundStyle, OptionLabel> K_BACKGROUND_LABELS{{
	{"none", "None"},
	{"dots", "Dots"},
	{"grid", "Grid"},
	{"lines", "Lines"},
	{"polka", "Polka"},
	{"topography", "Topography"},
	{"starfield", "Starfield"},
	{"scanlines", "Scanlines"},
	{"crosshatch", "Crosshatch"},
}};

enum class RankBorder : u8 {
	WINGS,
	HELMET,
	OFF,
	COUNT,
};

constexpr EnumArray<RankBorder, OptionLabel> K_RANK_BORDER_LABELS{{
	{"wings", "Wings"},
	{"helmet", "Helmet"},
	{"off", "Off"},
}};

enum class RankEmblem : u8 {
	CLASSIC,
	HELMET,
	COUNT,
};

constexpr EnumArray<RankEmblem, OptionLabel> K_RANK_EMBLEM_LABELS{{
	{"classic", "Classic"},
	{"helmet", "Helmet"},
}};

enum class Weather : u8 {
	OFF,
	SNOW,
	RAIN,
	COUNT,
};

constexpr EnumArray<Weather, OptionLabel> K_WEATHER_LABELS{{
	{"off", "Off"},
	{"snow", "Snow"},
	{"rain", "Rain"},
}};

enum class AccountSort : u8 {
	YOUR_ORDER,
	RANK,
	LAST_PLAYED,
	WIN_RATE,
	LEVEL,
	NAME,
	COUNT,
};

constexpr EnumArray<AccountSort, OptionLabel> K_ACCOUNT_SORT_LABELS{{
	{"your_order", "Your order"},
	{"rank", "Rank"},
	{"last_played", "Last played"},
	{"win_rate", "Win rate"},
	{"level", "Level"},
	{"name", "Name"},
}};

enum class AccountArrangement : u8 {
	CARDS,
	LIST,
	COUNT,
};

constexpr EnumArray<AccountArrangement, OptionLabel> K_ACCOUNT_ARRANGEMENT_LABELS{{
	{"cards", "Cards"},
	{"list", "List"},
}};

constexpr EnumArray<GraphicsApi, std::string_view> K_GRAPHICS_API_IDS{{"native", "opengl"}};
constexpr EnumArray<CaretStyle, std::string_view>  K_CARET_STYLE_IDS{{"bar", "block", "underline"}};

constexpr float K_ANIMATION_SPEED_MIN     = 0.25f;
constexpr float K_ANIMATION_SPEED_MAX     = 3.0f;
constexpr float K_CORNER_ROUNDNESS_MIN    = 0.0f;
constexpr float K_CORNER_ROUNDNESS_MAX    = 1.5f;
constexpr float K_GLASS_TINT_MIN          = 0.3f;
constexpr float K_GLASS_TINT_MAX          = 1.0f;
constexpr float K_GLASS_TINT_DEFAULT      = 0.64f;
constexpr float K_WEATHER_SPEED_MIN       = 0.25f;
constexpr float K_WEATHER_SPEED_MAX       = 2.0f;
constexpr float K_WEATHER_ANGLE_MIN       = -45.0f;
constexpr float K_WEATHER_ANGLE_MAX       = 45.0f;
constexpr float K_SNOW_ANGLE_DEFAULT      = 20.0f;
constexpr float K_RAIN_ANGLE_DEFAULT      = 9.0f;
constexpr float K_GLASS_BLUR_DEFAULT      = 0.3f;
constexpr float K_FONT_SIZE_MIN           = 10.0f;
constexpr float K_FONT_SIZE_MAX           = 24.0f;
constexpr float K_SECONDARY_FONT_SIZE_MIN = 8.0f;
constexpr float K_SECONDARY_FONT_SIZE_MAX = 18.0f;

struct Settings {
	u32 window_width  = 1042;
	u32 window_height = 675;

	bool            animations_enabled         = true;
	float           animation_speed            = 1.0f;
	CaretStyle      caret_style                = CaretStyle::BAR;
	bool            caret_trail                = true;
	float           caret_trail_strength       = 0.5f;
	bool            caret_blink                = true;
	float           corner_roundness           = 1.0f;
	BackgroundStyle background_style           = BackgroundStyle::NONE;
	bool            background_light           = true;
	bool            background_grain           = true;
	float           background_light_intensity = 0.5f;
	float           background_grain_intensity = 0.5f;
	Weather         weather                    = Weather::OFF;
	float           snow_speed                 = 1.0f;
	float           snow_angle                 = K_SNOW_ANGLE_DEFAULT;
	float           rain_speed                 = 1.0f;
	float           rain_angle                 = K_RAIN_ANGLE_DEFAULT;
	float           background_intensity       = 0.5f;
	bool            glass                      = true;
	float           glass_blur                 = K_GLASS_BLUR_DEFAULT;
	float           glass_tint                 = K_GLASS_TINT_DEFAULT;

	float font_size           = 13.0f;
	float secondary_font_size = 12.0f;
	// Braces, not `= "..."`: MSVC zeroes that form whenever a Settings is constant-initialized.
	char      font_name[260]{PULSAR_DEFAULT_FONT_FILE};
	ThemeKind theme = ThemeKind::DARK;
	Color     accent{176, 178, 248, 255};

	bool               show_notifications            = true;
	bool               hide_from_capture             = true;
	bool               block_overlay_injection       = true;
	bool               close_to_tray                 = false;
	bool               start_with_system             = false;
	bool               start_minimized               = true;
	GraphicsApi        renderer                      = GraphicsApi::NATIVE;
	u32                auto_lock_minutes             = 0;
	bool               launch_game_after_login       = true;
	bool               hide_riot_client_during_login = true;
	char               riot_client_path[K_PATH_CAPACITY]{};
	bool               look_up_ranks       = true;
	bool               ask_for_riot_id     = true;
	RankBorder         rank_border         = RankBorder::WINGS;
	RankEmblem         rank_emblem         = RankEmblem::CLASSIC;
	AccountSort        account_sort        = AccountSort::YOUR_ORDER;
	AccountArrangement account_arrangement = AccountArrangement::CARDS;

	bool show_live_view_of_hidden_client = K_IS_DEBUG_BUILD;
	bool write_diagnostic_log            = K_IS_DEBUG_BUILD;

	u32  selected_game = 0;
	char game_order[K_MAX_GAME_ORDER][K_MAX_GAME_TITLE]{};
	u32  game_order_count = 0;

	BannerPosition banner_positions[K_MAX_GAME_ORDER]{};
	u32            banner_position_count = 0;

	char last_run_version[32]{};
	char release_notes_version[32]{};
	char release_notes[1024]{};

	bool            master_password_enabled = false;
	MasterKeyParams master_key;
};
