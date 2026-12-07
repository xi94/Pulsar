#pragma once

#include <optional>
#include <span>
#include <string_view>

#include "core/library.h"
#include "core/settings.h"

enum class Asset : u8;
class Assets;
class DrawList;
struct Font;
struct Fonts;

namespace account_badges {

enum class Standing : u8 {
	NO_RIOT_ID,
	NO_REGION,
	NOT_FOUND,
	LOOKING_UP,
	UNRANKED,
	RANKED,
};

constexpr std::string_view K_ADD_RIOT_ID_LABEL = "Add Riot ID";
constexpr std::string_view K_NOT_FOUND_LABEL   = "Riot ID not found";

auto set_profiles_shown(bool t_shown) -> void;
[[nodiscard]] auto has_profile(const Game& t_game) -> bool;
[[nodiscard]] auto has_ranks(const Game& t_game) -> bool;
[[nodiscard]] auto ranked_game(const Game& t_game) -> RankedGame;
[[nodiscard]] auto win_rate_title(const Game& t_game) -> std::string_view;
[[nodiscard]] auto record_label(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto standing(const Account& t_account, RankedGame t_game) -> Standing;
[[nodiscard]] auto tier_color(RankTier t_tier) -> std::optional<Color>;
[[nodiscard]] auto tier_label(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto rank_detail(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto crest_image(RankedGame t_game, const QueueRank& t_rank) -> std::optional<Asset>;
[[nodiscard]] auto emblem_image(RankedGame t_game, const QueueRank& t_rank) -> std::optional<Asset>;
[[nodiscard]] auto newest_fetch(const Library& t_library, const VisibleAccounts& t_accounts, RankedGame t_game) -> i64;

[[nodiscard]] auto widest_tier_width(const Font& t_font) -> float;
[[nodiscard]] auto widest_record_width(const Font& t_font) -> float;
[[nodiscard]] auto rank_cell_width(const Fonts* t_fonts) -> float;
[[nodiscard]] auto win_rate_cell_width(const Fonts* t_fonts) -> float;
[[nodiscard]] auto add_riot_id_rect(const Font& t_font, Vec2 t_baseline) -> Rect;

[[nodiscard]] auto has_blank_face(const Account& t_account, RankedGame t_game) -> bool;
auto draw_face(DrawList* t_draw_list, const Assets* t_assets, Rect t_icon, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void;
auto draw_avatar(DrawList* t_draw_list, const Assets* t_assets, const Font& t_level_font, Rect t_icon, const Account& t_account, RankedGame t_game, Color t_level_fill, u8 t_alpha) -> void;

enum class FrameSize : u8 {
	FULL,
	COMPACT,
};

struct FrameReach {
	float up;
	float down;
};

auto set_rank_border(RankBorder t_border) -> void;
auto set_rank_emblem(RankEmblem t_emblem) -> void;
struct FrameLook {
	Asset image;
	float width_per_icon;
	float center_from_top;
};

[[nodiscard]] auto frame_image(const Account& t_account, RankedGame t_game, FrameSize t_size) -> std::optional<Asset>;
[[nodiscard]] auto frame_look(const Account& t_account, RankedGame t_game, FrameSize t_size) -> std::optional<FrameLook>;
[[nodiscard]] auto frame_reach(const Account& t_account, RankedGame t_game, float t_icon_size) -> FrameReach;
[[nodiscard]] auto widest_frame_reach(float t_icon_size) -> FrameReach;
[[nodiscard]] auto frames_ranks(RankedGame t_game) -> bool;
auto draw_framed_avatar(DrawList* t_draw_list, const Assets* t_assets, const Font& t_level_font, Rect t_icon, const Account& t_account, RankedGame t_game, FrameSize t_size, Color t_level_fill, u8 t_alpha) -> void;
[[nodiscard]] auto name_width(const Font& t_font, const Account& t_account) -> float;
[[nodiscard]] auto name_width(const Font& t_name_font, const Font& t_tag_font, const Account& t_account) -> float;
auto draw_name(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, Color t_color, u8 t_alpha) -> void;
auto draw_name(DrawList* t_draw_list, const Font& t_name_font, const Font& t_tag_font, Vec2 t_baseline, float t_max_width, const Account& t_account, Color t_color, u8 t_alpha) -> void;
auto draw_subline(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, RankedGame t_game, Color t_link, u8 t_alpha) -> void;
auto draw_rank_cell(DrawList* t_draw_list, const Assets* t_assets, const Fonts* t_fonts, Rect t_cell, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void;
auto draw_win_rate_cell(DrawList* t_draw_list, const Fonts* t_fonts, Rect t_cell, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void;
auto draw_placeholder(DrawList* t_draw_list, Rect t_rect, u8 t_alpha) -> void;
auto draw_rank_image(DrawList* t_draw_list, const Assets* t_assets, Rect t_box, std::optional<Asset> t_image, u8 t_alpha) -> void;

}
