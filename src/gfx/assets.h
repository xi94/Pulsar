#pragma once

#include <chrono>
#include <memory>
#include <optional>
#include <span>
#include <thread>
#include <vector>

#include "core/account_stats.h"
#include "core/enum_array.h"
#include "render/renderer.h"

enum class Asset : u8 {
	ICON_ARROW_BACK,
	ICON_CLOSE,
	ICON_MINIMIZE,
	ICON_SETTINGS,
	ICON_MENU,
	ICON_ADD,
	ICON_EDIT,
	ICON_FOLDER_OPEN,
	ICON_GRID,
	ICON_EYE_VISIBLE,
	ICON_EYE_HIDDEN,
	ICON_UPDATE,
	ICON_RESET,
	ICON_ACCOUNT,
	ICON_IMAGE,
	ICON_LOCK,
	ICON_FOLDER,
	ICON_FILE,
	ICON_DOWNLOAD,
	ICON_CHECK,
	ICON_APP,
	ICON_LOGO,
	ICON_LEAGUE_OF_LEGENDS,
	ICON_VALORANT,
	ICON_TWO_XKO,
	ICON_RUNETERRA,
	ICON_TEAMFIGHT_TACTICS,
	ICON_EDIT_BOX,
	ICON_COPY,
	ICON_KEY,
	ICON_TRASH,
	ICON_DEFAULT_PROFILE,
	ICON_LIST,
	ICON_SYNC,
	BANNER_LEAGUE_OF_LEGENDS,
	BANNER_VALORANT,
	BANNER_TWO_XKO,
	BANNER_RUNETERRA,
	BANNER_TEAMFIGHT_TACTICS,
	RANK_UNRANKED,
	RANK_IRON,
	RANK_BRONZE,
	RANK_SILVER,
	RANK_GOLD,
	RANK_PLATINUM,
	RANK_EMERALD,
	RANK_DIAMOND,
	RANK_MASTER,
	RANK_GRANDMASTER,
	RANK_CHALLENGER,
	CREST_UNRANKED,
	CREST_IRON,
	CREST_BRONZE,
	CREST_SILVER,
	CREST_GOLD,
	CREST_PLATINUM,
	CREST_EMERALD,
	CREST_DIAMOND,
	CREST_MASTER,
	CREST_GRANDMASTER,
	CREST_CHALLENGER,
	VALORANT_IRON_1,
	VALORANT_IRON_2,
	VALORANT_IRON_3,
	VALORANT_BRONZE_1,
	VALORANT_BRONZE_2,
	VALORANT_BRONZE_3,
	VALORANT_SILVER_1,
	VALORANT_SILVER_2,
	VALORANT_SILVER_3,
	VALORANT_GOLD_1,
	VALORANT_GOLD_2,
	VALORANT_GOLD_3,
	VALORANT_PLATINUM_1,
	VALORANT_PLATINUM_2,
	VALORANT_PLATINUM_3,
	VALORANT_DIAMOND_1,
	VALORANT_DIAMOND_2,
	VALORANT_DIAMOND_3,
	VALORANT_ASCENDANT_1,
	VALORANT_ASCENDANT_2,
	VALORANT_ASCENDANT_3,
	VALORANT_IMMORTAL_1,
	VALORANT_IMMORTAL_2,
	VALORANT_IMMORTAL_3,
	VALORANT_RADIANT,
	WINGS_IRON,
	WINGS_BRONZE,
	WINGS_SILVER,
	WINGS_GOLD,
	WINGS_PLATINUM,
	WINGS_EMERALD,
	WINGS_DIAMOND,
	WINGS_MASTER,
	WINGS_GRANDMASTER,
	WINGS_CHALLENGER,
	RING_IRON,
	RING_BRONZE,
	RING_SILVER,
	RING_GOLD,
	RING_PLATINUM,
	RING_DIAMOND,
	RING_MASTER,
	RING_GRANDMASTER,
	RING_CHALLENGER,
	HELMET_IRON,
	HELMET_BRONZE,
	HELMET_GOLD,
	HELMET_PLATINUM,
	HELMET_EMERALD,
	HELMET_DIAMOND,
	HELMET_MASTER,
	HELMET_GRANDMASTER,
	HELMET_CHALLENGER,
	COUNT,
};
[[nodiscard]] auto rank_emblem(RankTier t_tier) -> Asset;
[[nodiscard]] auto rank_crest(RankTier t_tier) -> Asset;
[[nodiscard]] auto rank_wings(RankTier t_tier) -> std::optional<Asset>;
[[nodiscard]] auto rank_ring(RankTier t_tier) -> std::optional<Asset>;
[[nodiscard]] auto rank_helmet(RankTier t_tier) -> std::optional<Asset>;
[[nodiscard]] auto valorant_rank_image(const QueueRank& t_rank) -> std::optional<Asset>;
[[nodiscard]] auto rank_badge_images() -> std::vector<Asset>;

class Assets {
  public:
	struct Animation {
		std::vector<u8>                        pixels;
		std::vector<std::chrono::milliseconds> frame_lengths;
		u32                                    width  = 0;
		u32                                    height = 0;
	};

	Assets() = default;
	~Assets();

	Assets(const Assets&)                    = delete;
	auto operator=(const Assets&) -> Assets& = delete;

	auto begin_decode() -> void;
	[[nodiscard]] auto finish_upload(Renderer* t_renderer) -> bool;
	auto restore(Renderer* t_renderer) -> void;

	[[nodiscard]] auto texture(Asset t_asset) const -> const Texture*
	{
		return m_textures[t_asset].get();
	}

	[[nodiscard]] auto muted_texture(Asset t_asset) const -> const Texture*;

	auto load_profile_icons(Renderer* t_renderer, std::span<const u32> t_icons) -> void;
	[[nodiscard]] auto profile_icon(u32 t_icon) const -> const Texture*;

	[[nodiscard]] static auto encoded_bytes(Asset t_asset) -> std::span<const u8>;
	[[nodiscard]] static auto create_texture(Renderer* t_renderer, const u8* t_rgba_pixels, u32 t_width, u32 t_height) -> std::unique_ptr<Texture>;
	[[nodiscard]] static auto decode_texture_within(Renderer* t_renderer, std::span<const u8> t_encoded, u32 t_max_width) -> std::unique_ptr<Texture>;
	[[nodiscard]] static auto decode_animation_within(std::span<const u8> t_encoded, u32 t_max_width, usize t_max_bytes) -> std::optional<Animation>;

  private:
	struct MipLevel {
		u32   width;
		u32   height;
		usize offset;
	};

	struct ProfileIcon {
		u32                      icon;
		std::unique_ptr<Texture> texture;
	};

	struct MutedTexture {
		Asset                    asset;
		std::unique_ptr<Texture> texture;
	};

	struct DecodedImage {
		std::vector<u8>       pixels;
		std::vector<MipLevel> levels;
	};

	auto upload_muted(Renderer* t_renderer) -> void;

	[[nodiscard]] static auto with_mipmaps(const u8* t_rgba_pixels, u32 t_width, u32 t_height) -> DecodedImage;
	[[nodiscard]] static auto levels_of(const DecodedImage& t_image) -> std::vector<TextureLevel>;
	[[nodiscard]] static auto upload(Renderer* t_renderer, const DecodedImage& t_image) -> std::unique_ptr<Texture>;

	EnumArray<Asset, std::unique_ptr<Texture>> m_textures{};
	std::thread                                m_decoder;
	EnumArray<Asset, DecodedImage>             m_decoded{};
	std::vector<ProfileIcon>                   m_profile_icons;
	std::vector<MutedTexture>                  m_muted;
};
