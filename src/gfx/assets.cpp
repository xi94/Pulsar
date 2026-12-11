#include "gfx/assets.h"

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cstring>
#include <print>
#include <ranges>

#include "core/file.h"
#include "core/stats_fetcher.h"

#include "embeds/banners/2XKO.hpp"
#include "embeds/banners/LeagueOfLegends.hpp"
#include "embeds/banners/Runeterra.hpp"
#include "embeds/banners/TeamfightTactics.hpp"
#include "embeds/banners/Valorant.hpp"
#include "embeds/icons/2XKOIcon.hpp"
#include "embeds/icons/AccountIcon.hpp"
#include "embeds/icons/AddIcon.hpp"
#include "embeds/icons/AppMark.hpp"
#include "embeds/icons/ArrowBack.hpp"
#include "embeds/icons/CheckedIcon.hpp"
#include "embeds/icons/Close.hpp"
#include "embeds/icons/CopyIcon.hpp"
#include "embeds/icons/DefaultProfileIcon.hpp"
#include "embeds/icons/DownloadIcon.hpp"
#include "embeds/icons/EditBoxIcon.hpp"
#include "embeds/icons/EditIcon.hpp"
#include "embeds/icons/EyeHiddenIcon.hpp"
#include "embeds/icons/EyeVisible.hpp"
#include "embeds/icons/FileIcon.hpp"
#include "embeds/icons/FolderBlankIcon.hpp"
#include "embeds/icons/FolderOpenIcon.hpp"
#include "embeds/icons/GridIcon.hpp"
#include "embeds/icons/ImageIcon.hpp"
#include "embeds/icons/KeyIcon.hpp"
#include "embeds/icons/LeagueIcon.hpp"
#include "embeds/icons/LockIcon.hpp"
#include "embeds/icons/LogoIcon.hpp"
#include "embeds/icons/MenuIcon.hpp"
#include "embeds/icons/Minimize.hpp"
#include "embeds/icons/ResetIcon.hpp"
#include "embeds/icons/RuneterraIcon.hpp"
#include "embeds/icons/Settings.hpp"
#include "embeds/icons/TFTIcon.hpp"
#include "embeds/icons/TrashIcon.hpp"
#include "embeds/icons/UpdateIcon.hpp"
#include "embeds/icons/ValorantIcon.hpp"
#include "embeds/icons/ListIcon.hpp"
#include "embeds/icons/SyncIcon.hpp"
#include "embeds/ranks/CrestBronze.hpp"
#include "embeds/ranks/CrestChallenger.hpp"
#include "embeds/ranks/CrestDiamond.hpp"
#include "embeds/ranks/CrestEmerald.hpp"
#include "embeds/ranks/CrestGold.hpp"
#include "embeds/ranks/CrestGrandmaster.hpp"
#include "embeds/ranks/CrestIron.hpp"
#include "embeds/ranks/CrestMaster.hpp"
#include "embeds/ranks/CrestPlatinum.hpp"
#include "embeds/ranks/CrestSilver.hpp"
#include "embeds/ranks/CrestUnranked.hpp"
#include "embeds/ranks/RankBronze.hpp"
#include "embeds/ranks/RankChallenger.hpp"
#include "embeds/ranks/RankDiamond.hpp"
#include "embeds/ranks/RankEmerald.hpp"
#include "embeds/ranks/RankGold.hpp"
#include "embeds/ranks/RankGrandmaster.hpp"
#include "embeds/ranks/RankIron.hpp"
#include "embeds/ranks/RankMaster.hpp"
#include "embeds/ranks/RankPlatinum.hpp"
#include "embeds/ranks/RankSilver.hpp"
#include "embeds/ranks/HelmetBronze.hpp"
#include "embeds/ranks/HelmetChallenger.hpp"
#include "embeds/ranks/HelmetDiamond.hpp"
#include "embeds/ranks/HelmetEmerald.hpp"
#include "embeds/ranks/HelmetGold.hpp"
#include "embeds/ranks/HelmetGrandmaster.hpp"
#include "embeds/ranks/HelmetIron.hpp"
#include "embeds/ranks/HelmetMaster.hpp"
#include "embeds/ranks/HelmetPlatinum.hpp"
#include "embeds/ranks/RankUnranked.hpp"
#include "embeds/ranks/RingBronze.hpp"
#include "embeds/ranks/RingChallenger.hpp"
#include "embeds/ranks/RingDiamond.hpp"
#include "embeds/ranks/RingGold.hpp"
#include "embeds/ranks/RingGrandmaster.hpp"
#include "embeds/ranks/RingIron.hpp"
#include "embeds/ranks/RingMaster.hpp"
#include "embeds/ranks/RingPlatinum.hpp"
#include "embeds/ranks/RingSilver.hpp"
#include "embeds/ranks/ValorantIron1.hpp"
#include "embeds/ranks/ValorantIron2.hpp"
#include "embeds/ranks/ValorantIron3.hpp"
#include "embeds/ranks/ValorantBronze1.hpp"
#include "embeds/ranks/ValorantBronze2.hpp"
#include "embeds/ranks/ValorantBronze3.hpp"
#include "embeds/ranks/ValorantSilver1.hpp"
#include "embeds/ranks/ValorantSilver2.hpp"
#include "embeds/ranks/ValorantSilver3.hpp"
#include "embeds/ranks/ValorantGold1.hpp"
#include "embeds/ranks/ValorantGold2.hpp"
#include "embeds/ranks/ValorantGold3.hpp"
#include "embeds/ranks/ValorantPlatinum1.hpp"
#include "embeds/ranks/ValorantPlatinum2.hpp"
#include "embeds/ranks/ValorantPlatinum3.hpp"
#include "embeds/ranks/ValorantDiamond1.hpp"
#include "embeds/ranks/ValorantDiamond2.hpp"
#include "embeds/ranks/ValorantDiamond3.hpp"
#include "embeds/ranks/ValorantAscendant1.hpp"
#include "embeds/ranks/ValorantAscendant2.hpp"
#include "embeds/ranks/ValorantAscendant3.hpp"
#include "embeds/ranks/ValorantImmortal1.hpp"
#include "embeds/ranks/ValorantImmortal2.hpp"
#include "embeds/ranks/ValorantImmortal3.hpp"
#include "embeds/ranks/ValorantRadiant.hpp"
#include "embeds/ranks/WingsIron.hpp"
#include "embeds/ranks/WingsBronze.hpp"
#include "embeds/ranks/WingsSilver.hpp"
#include "embeds/ranks/WingsGold.hpp"
#include "embeds/ranks/WingsPlatinum.hpp"
#include "embeds/ranks/WingsEmerald.hpp"
#include "embeds/ranks/WingsDiamond.hpp"
#include "embeds/ranks/WingsMaster.hpp"
#include "embeds/ranks/WingsGrandmaster.hpp"
#include "embeds/ranks/WingsChallenger.hpp"

#include "stb/stb_image.h"

namespace {
using namespace pulsar::embed;

struct EncodedAsset {
	Asset               asset;
	std::span<const u8> bytes;
	const char*         name;
};

auto shrink_by_half(const u8* t_source, u32 t_source_width, u32 t_source_height, u8* t_target, u32 t_target_width, u32 t_target_height) -> void
{
	for (const u32 y : std::views::iota(0u, t_target_height)) {
		const u32 rows[2]{std::min(y * 2, t_source_height - 1), std::min(y * 2 + 1, t_source_height - 1)};

		for (const u32 x : std::views::iota(0u, t_target_width)) {
			const u32 columns[2]{std::min(x * 2, t_source_width - 1), std::min(x * 2 + 1, t_source_width - 1)};

			u32 alpha_total = 0;
			u32 color_total[3]{};

			for (const u32 row : rows) {
				for (const u32 column : columns) {
					const u8* texel = t_source + (static_cast<usize>(row) * t_source_width + column) * 4;
					alpha_total += texel[3];

					for (const u32 channel : std::views::iota(0u, 3u)) {
						color_total[channel] += texel[channel] * texel[3];
					}
				}
			}

			u8* target = t_target + (static_cast<usize>(y) * t_target_width + x) * 4;
			for (const u32 channel : std::views::iota(0u, 3u)) {
				target[channel] = alpha_total > 0 ? static_cast<u8>(color_total[channel] / alpha_total) : 0;
			}
			target[3] = static_cast<u8>((alpha_total + 2) / 4);
		}
	}
}

constexpr std::chrono::milliseconds K_FASTEST_GIF_FRAME{20};
constexpr std::chrono::milliseconds K_DEFAULT_GIF_FRAME{100};

[[nodiscard]] auto rgba_bytes(u32 t_width, u32 t_height) -> usize
{
	return static_cast<usize>(t_width) * t_height * 4;
}

[[nodiscard]] auto gif_frame_length(int t_delay_ms) -> std::chrono::milliseconds
{
	const std::chrono::milliseconds delay{t_delay_ms};

	return delay < K_FASTEST_GIF_FRAME ? K_DEFAULT_GIF_FRAME : delay;
}

[[nodiscard]] auto halved_frames(const Assets::Animation& t_animation) -> std::vector<u8>
{
	const u32   width        = std::max(1u, t_animation.width / 2);
	const u32   height       = std::max(1u, t_animation.height / 2);
	const usize source_bytes = rgba_bytes(t_animation.width, t_animation.height);
	const usize target_bytes = rgba_bytes(width, height);

	std::vector<u8> halved(target_bytes * t_animation.frame_lengths.size());

	for (const usize frame : std::views::iota(usize{0}, t_animation.frame_lengths.size())) {
		shrink_by_half(t_animation.pixels.data() + frame * source_bytes, t_animation.width, t_animation.height, halved.data() + frame * target_bytes, width, height);
	}

	return halved;
}

constexpr EnumArray<Asset, EncodedAsset> K_ENCODED_ASSETS{{
	{Asset::ICON_ARROW_BACK, icon::arrow_back_icon, "ArrowBack"},
	{Asset::ICON_CLOSE, icon::close_icon, "Close"},
	{Asset::ICON_MINIMIZE, icon::minimize_icon, "Minimize"},
	{Asset::ICON_SETTINGS, icon::settings_icon, "Settings"},
	{Asset::ICON_MENU, icon::menu_icon, "MenuIcon"},
	{Asset::ICON_ADD, icon::add_icon, "AddIcon"},
	{Asset::ICON_EDIT, icon::edit_icon, "EditIcon"},
	{Asset::ICON_FOLDER_OPEN, icon::folder_open_icon, "FolderOpenIcon"},
	{Asset::ICON_GRID, icon::grid_icon, "GridIcon"},
	{Asset::ICON_EYE_VISIBLE, icon::eye_visible_icon, "EyeVisible"},
	{Asset::ICON_EYE_HIDDEN, icon::eye_hidden_icon, "EyeHiddenIcon"},
	{Asset::ICON_UPDATE, icon::update_icon, "UpdateIcon"},
	{Asset::ICON_RESET, icon::reset_icon, "ResetIcon"},
	{Asset::ICON_ACCOUNT, icon::account_icon, "AccountIcon"},
	{Asset::ICON_IMAGE, icon::image_icon, "ImageIcon"},
	{Asset::ICON_LOCK, icon::lock_icon, "LockIcon"},
	{Asset::ICON_FOLDER, icon::folder_icon, "FolderBlankIcon"},
	{Asset::ICON_FILE, icon::file_icon, "FileIcon"},
	{Asset::ICON_DOWNLOAD, icon::download_icon, "DownloadIcon"},
	{Asset::ICON_CHECK, icon::check_icon, "CheckedIcon"},
	{Asset::ICON_APP, icon::app_mark, "AppMark"},
	{Asset::ICON_LOGO, icon::logo_icon, "LogoIcon"},
	{Asset::ICON_LEAGUE_OF_LEGENDS, icon::league_of_legends_icon, "LeagueIcon"},
	{Asset::ICON_VALORANT, icon::valorant_icon, "ValorantIcon"},
	{Asset::ICON_TWO_XKO, icon::two_xko_icon, "2XKOIcon"},
	{Asset::ICON_RUNETERRA, icon::runeterra_icon, "RuneterraIcon"},
	{Asset::ICON_TEAMFIGHT_TACTICS, icon::teamfight_tactics_icon, "TFTIcon"},
	{Asset::ICON_EDIT_BOX, icon::edit_box_icon, "EditBoxIcon"},
	{Asset::ICON_COPY, icon::copy_icon, "CopyIcon"},
	{Asset::ICON_KEY, icon::key_icon, "KeyIcon"},
	{Asset::ICON_TRASH, icon::trash_icon, "TrashIcon"},
	{Asset::ICON_DEFAULT_PROFILE, icon::default_profile_icon, "DefaultProfileIcon"},
	{Asset::ICON_LIST, icon::list_icon, "ListIcon"},
	{Asset::ICON_SYNC, icon::sync_icon, "SyncIcon"},
	{Asset::BANNER_LEAGUE_OF_LEGENDS, banner::league_of_legends, "LeagueOfLegends"},
	{Asset::BANNER_VALORANT, banner::valorant, "Valorant"},
	{Asset::BANNER_TWO_XKO, banner::two_xko, "2XKO"},
	{Asset::BANNER_RUNETERRA, banner::runeterra, "Runeterra"},
	{Asset::BANNER_TEAMFIGHT_TACTICS, banner::teamfight_tactics, "TeamfightTactics"},
	{Asset::RANK_UNRANKED, rank::unranked_emblem, "RankUnranked"},
	{Asset::RANK_IRON, rank::iron_emblem, "RankIron"},
	{Asset::RANK_BRONZE, rank::bronze_emblem, "RankBronze"},
	{Asset::RANK_SILVER, rank::silver_emblem, "RankSilver"},
	{Asset::RANK_GOLD, rank::gold_emblem, "RankGold"},
	{Asset::RANK_PLATINUM, rank::platinum_emblem, "RankPlatinum"},
	{Asset::RANK_EMERALD, rank::emerald_emblem, "RankEmerald"},
	{Asset::RANK_DIAMOND, rank::diamond_emblem, "RankDiamond"},
	{Asset::RANK_MASTER, rank::master_emblem, "RankMaster"},
	{Asset::RANK_GRANDMASTER, rank::grandmaster_emblem, "RankGrandmaster"},
	{Asset::RANK_CHALLENGER, rank::challenger_emblem, "RankChallenger"},
	{Asset::CREST_UNRANKED, rank::unranked_crest, "CrestUnranked"},
	{Asset::CREST_IRON, rank::iron_crest, "CrestIron"},
	{Asset::CREST_BRONZE, rank::bronze_crest, "CrestBronze"},
	{Asset::CREST_SILVER, rank::silver_crest, "CrestSilver"},
	{Asset::CREST_GOLD, rank::gold_crest, "CrestGold"},
	{Asset::CREST_PLATINUM, rank::platinum_crest, "CrestPlatinum"},
	{Asset::CREST_EMERALD, rank::emerald_crest, "CrestEmerald"},
	{Asset::CREST_DIAMOND, rank::diamond_crest, "CrestDiamond"},
	{Asset::CREST_MASTER, rank::master_crest, "CrestMaster"},
	{Asset::CREST_GRANDMASTER, rank::grandmaster_crest, "CrestGrandmaster"},
	{Asset::CREST_CHALLENGER, rank::challenger_crest, "CrestChallenger"},
	{Asset::VALORANT_IRON_1, rank::valorant_iron_1, "ValorantIron1"},
	{Asset::VALORANT_IRON_2, rank::valorant_iron_2, "ValorantIron2"},
	{Asset::VALORANT_IRON_3, rank::valorant_iron_3, "ValorantIron3"},
	{Asset::VALORANT_BRONZE_1, rank::valorant_bronze_1, "ValorantBronze1"},
	{Asset::VALORANT_BRONZE_2, rank::valorant_bronze_2, "ValorantBronze2"},
	{Asset::VALORANT_BRONZE_3, rank::valorant_bronze_3, "ValorantBronze3"},
	{Asset::VALORANT_SILVER_1, rank::valorant_silver_1, "ValorantSilver1"},
	{Asset::VALORANT_SILVER_2, rank::valorant_silver_2, "ValorantSilver2"},
	{Asset::VALORANT_SILVER_3, rank::valorant_silver_3, "ValorantSilver3"},
	{Asset::VALORANT_GOLD_1, rank::valorant_gold_1, "ValorantGold1"},
	{Asset::VALORANT_GOLD_2, rank::valorant_gold_2, "ValorantGold2"},
	{Asset::VALORANT_GOLD_3, rank::valorant_gold_3, "ValorantGold3"},
	{Asset::VALORANT_PLATINUM_1, rank::valorant_platinum_1, "ValorantPlatinum1"},
	{Asset::VALORANT_PLATINUM_2, rank::valorant_platinum_2, "ValorantPlatinum2"},
	{Asset::VALORANT_PLATINUM_3, rank::valorant_platinum_3, "ValorantPlatinum3"},
	{Asset::VALORANT_DIAMOND_1, rank::valorant_diamond_1, "ValorantDiamond1"},
	{Asset::VALORANT_DIAMOND_2, rank::valorant_diamond_2, "ValorantDiamond2"},
	{Asset::VALORANT_DIAMOND_3, rank::valorant_diamond_3, "ValorantDiamond3"},
	{Asset::VALORANT_ASCENDANT_1, rank::valorant_ascendant_1, "ValorantAscendant1"},
	{Asset::VALORANT_ASCENDANT_2, rank::valorant_ascendant_2, "ValorantAscendant2"},
	{Asset::VALORANT_ASCENDANT_3, rank::valorant_ascendant_3, "ValorantAscendant3"},
	{Asset::VALORANT_IMMORTAL_1, rank::valorant_immortal_1, "ValorantImmortal1"},
	{Asset::VALORANT_IMMORTAL_2, rank::valorant_immortal_2, "ValorantImmortal2"},
	{Asset::VALORANT_IMMORTAL_3, rank::valorant_immortal_3, "ValorantImmortal3"},
	{Asset::VALORANT_RADIANT, rank::valorant_radiant, "ValorantRadiant"},
	{Asset::WINGS_IRON, rank::iron_wings, "WingsIron"},
	{Asset::WINGS_BRONZE, rank::bronze_wings, "WingsBronze"},
	{Asset::WINGS_SILVER, rank::silver_wings, "WingsSilver"},
	{Asset::WINGS_GOLD, rank::gold_wings, "WingsGold"},
	{Asset::WINGS_PLATINUM, rank::platinum_wings, "WingsPlatinum"},
	{Asset::WINGS_EMERALD, rank::emerald_wings, "WingsEmerald"},
	{Asset::WINGS_DIAMOND, rank::diamond_wings, "WingsDiamond"},
	{Asset::WINGS_MASTER, rank::master_wings, "WingsMaster"},
	{Asset::WINGS_GRANDMASTER, rank::grandmaster_wings, "WingsGrandmaster"},
	{Asset::WINGS_CHALLENGER, rank::challenger_wings, "WingsChallenger"},
	{Asset::RING_IRON, rank::iron_ring, "RingIron"},
	{Asset::RING_BRONZE, rank::bronze_ring, "RingBronze"},
	{Asset::RING_SILVER, rank::silver_ring, "RingSilver"},
	{Asset::RING_GOLD, rank::gold_ring, "RingGold"},
	{Asset::RING_PLATINUM, rank::platinum_ring, "RingPlatinum"},
	{Asset::RING_DIAMOND, rank::diamond_ring, "RingDiamond"},
	{Asset::RING_MASTER, rank::master_ring, "RingMaster"},
	{Asset::RING_GRANDMASTER, rank::grandmaster_ring, "RingGrandmaster"},
	{Asset::RING_CHALLENGER, rank::challenger_ring, "RingChallenger"},
	{Asset::HELMET_IRON, rank::iron_helmet, "HelmetIron"},
	{Asset::HELMET_BRONZE, rank::bronze_helmet, "HelmetBronze"},
	{Asset::HELMET_GOLD, rank::gold_helmet, "HelmetGold"},
	{Asset::HELMET_PLATINUM, rank::platinum_helmet, "HelmetPlatinum"},
	{Asset::HELMET_EMERALD, rank::emerald_helmet, "HelmetEmerald"},
	{Asset::HELMET_DIAMOND, rank::diamond_helmet, "HelmetDiamond"},
	{Asset::HELMET_MASTER, rank::master_helmet, "HelmetMaster"},
	{Asset::HELMET_GRANDMASTER, rank::grandmaster_helmet, "HelmetGrandmaster"},
	{Asset::HELMET_CHALLENGER, rank::challenger_helmet, "HelmetChallenger"},
}};

static_assert(
	[] {
		for (const Asset asset : each<Asset>()) {
			if (K_ENCODED_ASSETS[asset].asset != asset) return false;
		}

		return true;
	}(),
	"K_ENCODED_ASSETS lists the assets in the order Asset declares them");

constexpr Asset K_MUTED_ASSETS[]{Asset::ICON_LEAGUE_OF_LEGENDS, Asset::ICON_VALORANT, Asset::ICON_TWO_XKO, Asset::ICON_RUNETERRA, Asset::ICON_TEAMFIGHT_TACTICS};
constexpr float K_LUMA_RED   = 0.2126f;
constexpr float K_LUMA_GREEN = 0.7152f;
constexpr float K_LUMA_BLUE  = 0.0722f;

auto mute_pixels(std::vector<u8>* t_pixels) -> void
{
	for (usize i = 0; i + 3 < t_pixels->size(); i += 4) {
		u8*         texel = t_pixels->data() + i;
		const float luma  = texel[0] * K_LUMA_RED + texel[1] * K_LUMA_GREEN + texel[2] * K_LUMA_BLUE;
		const auto  grey  = static_cast<u8>(std::min(255.0f, luma));

		texel[0] = grey;
		texel[1] = grey;
		texel[2] = grey;
	}
}
}

Assets::~Assets()
{
	if (m_decoder.joinable()) {
		m_decoder.join();
	}
}

auto Assets::encoded_bytes(Asset t_asset) -> std::span<const u8>
{
	return K_ENCODED_ASSETS[t_asset].bytes;
}

auto Assets::create_texture(Renderer* t_renderer, const u8* t_rgba_pixels, u32 t_width, u32 t_height) -> std::unique_ptr<Texture>
{
	std::unique_ptr<Texture> texture = upload(t_renderer, with_mipmaps(t_rgba_pixels, t_width, t_height));

	return texture->is_valid() ? std::move(texture) : nullptr;
}

auto Assets::decode_texture_within(Renderer* t_renderer, std::span<const u8> t_encoded, u32 t_max_width) -> std::unique_ptr<Texture>
{
	int width    = 0;
	int height   = 0;
	int channels = 0;
	u8* pixels   = stbi_load_from_memory(t_encoded.data(), static_cast<int>(t_encoded.size()), &width, &height, &channels, 4);
	if (pixels == nullptr) return nullptr;

	DecodedImage image = with_mipmaps(pixels, static_cast<u32>(width), static_cast<u32>(height));
	stbi_image_free(pixels);

	while (image.levels.size() > 1 && image.levels.front().width > t_max_width) {
		image.levels.erase(image.levels.begin());
	}

	std::unique_ptr<Texture> texture = upload(t_renderer, image);

	return texture->is_valid() ? std::move(texture) : nullptr;
}

auto Assets::decode_animation_within(std::span<const u8> t_encoded, u32 t_max_width, usize t_max_bytes) -> std::optional<Animation>
{
	int  width       = 0;
	int  height      = 0;
	int  frame_count = 0;
	int  channels    = 0;
	int* delays_ms   = nullptr;
	u8*  pixels      = stbi_load_gif_from_memory(t_encoded.data(), static_cast<int>(t_encoded.size()), &delays_ms, &width, &height, &frame_count, &channels, 4);
	if (pixels == nullptr) return std::nullopt;

	Animation animation{.width = static_cast<u32>(width), .height = static_cast<u32>(height)};

	if (frame_count > 1) {
		const usize count = static_cast<usize>(frame_count);

		animation.pixels.assign(pixels, pixels + rgba_bytes(animation.width, animation.height) * count);
		animation.frame_lengths = std::vector<std::chrono::milliseconds>(std::from_range, std::span{delays_ms, count} | std::views::transform(gif_frame_length));
	}

	stbi_image_free(pixels);
	stbi_image_free(delays_ms);

	if (animation.frame_lengths.empty()) return std::nullopt;

	while (animation.width > 1 && (animation.width > t_max_width || animation.pixels.size() > t_max_bytes)) {
		animation.pixels = halved_frames(animation);
		animation.width  = std::max(1u, animation.width / 2);
		animation.height = std::max(1u, animation.height / 2);
	}

	return animation;
}

auto Assets::levels_of(const DecodedImage& t_image) -> std::vector<TextureLevel>
{
	std::vector<TextureLevel> levels;
	levels.reserve(t_image.levels.size());

	for (const MipLevel& level : t_image.levels) {
		levels.push_back(TextureLevel{t_image.pixels.data() + level.offset, level.width, level.height});
	}

	return levels;
}

auto Assets::upload(Renderer* t_renderer, const DecodedImage& t_image) -> std::unique_ptr<Texture>
{
	return std::make_unique<Texture>(t_renderer, levels_of(t_image));
}

auto Assets::with_mipmaps(const u8* t_rgba_pixels, u32 t_width, u32 t_height) -> Assets::DecodedImage
{
	DecodedImage image;
	usize        total_bytes = 0;

	for (u32 width = t_width, height = t_height;; width = std::max(1u, width / 2), height = std::max(1u, height / 2)) {
		image.levels.push_back(MipLevel{width, height, total_bytes});
		total_bytes += static_cast<usize>(width) * height * 4;

		if (width == 1 && height == 1) break;
	}

	image.pixels.resize(total_bytes);
	std::memcpy(image.pixels.data(), t_rgba_pixels, static_cast<usize>(t_width) * t_height * 4);

	for (const usize i : std::views::iota(usize{1}, image.levels.size())) {
		const MipLevel& source = image.levels[i - 1];
		const MipLevel& target = image.levels[i];

		shrink_by_half(image.pixels.data() + source.offset, source.width, source.height, image.pixels.data() + target.offset, target.width, target.height);
	}

	return image;
}

auto Assets::begin_decode() -> void
{
	m_decoder = std::thread([this]() {
		std::atomic<u32> next_asset{0};

		const auto decode_remaining = [this, &next_asset]() {
			for (u32 index = next_asset.fetch_add(1); index < K_ENUM_COUNT<Asset>; index = next_asset.fetch_add(1)) {
				const Asset         asset  = enum_at<Asset>(index);
				const EncodedAsset& source = K_ENCODED_ASSETS[asset];

				int width    = 0;
				int height   = 0;
				int channels = 0;
				u8* pixels   = stbi_load_from_memory(source.bytes.data(), static_cast<int>(source.bytes.size()), &width, &height, &channels, 4);

				if (pixels == nullptr) {
					std::println("Failed to decode embedded asset '{}': {}", source.name, stbi_failure_reason());
					continue;
				}

				m_decoded[asset] = with_mipmaps(pixels, static_cast<u32>(width), static_cast<u32>(height));
				stbi_image_free(pixels);
			}
		};

		const usize              worker_count = std::clamp<usize>(std::thread::hardware_concurrency(), 1, K_ENUM_COUNT<Asset>);
		std::vector<std::thread> workers;
		workers.reserve(worker_count);

		for (usize i = 0; i < worker_count; i += 1) {
			workers.emplace_back(decode_remaining);
		}

		for (std::thread& worker : workers) {
			worker.join();
		}
	});
}

auto Assets::finish_upload(Renderer* t_renderer) -> bool
{
	if (m_decoder.joinable()) {
		m_decoder.join();
	}

	bool all_uploaded = true;

	for (const Asset asset : each<Asset>()) {
		const DecodedImage& image = m_decoded[asset];

		if (!image.levels.empty()) {
			m_textures[asset] = upload(t_renderer, image);
		}

		all_uploaded = all_uploaded && m_textures[asset] != nullptr && m_textures[asset]->is_valid();
	}

	upload_muted(t_renderer);
	m_decoded = {};

	return all_uploaded;
}

// After the renderer rebuilds a lost device, every image is decoded again into the texture that already holds its slot, so pointers to those textures stay good.
auto Assets::restore(Renderer* t_renderer) -> void
{
	m_profile_icons.clear();
	begin_decode();
	m_decoder.join();

	for (const Asset asset : each<Asset>()) {
		const DecodedImage& image = m_decoded[asset];
		if (image.levels.empty()) continue;

		if (m_textures[asset] != nullptr) {
			m_textures[asset]->restore(levels_of(image));
		} else {
			m_textures[asset] = upload(t_renderer, image);
		}
	}

	upload_muted(t_renderer);
	m_decoded = {};
}

auto Assets::upload_muted(Renderer* t_renderer) -> void
{
	for (const Asset asset : K_MUTED_ASSETS) {
		DecodedImage image = m_decoded[asset];
		if (image.levels.empty()) continue;

		mute_pixels(&image.pixels);

		const auto found = std::ranges::find(m_muted, asset, &MutedTexture::asset);
		if (found == m_muted.end()) {
			m_muted.push_back(MutedTexture{asset, upload(t_renderer, image)});
		} else {
			found->texture->restore(levels_of(image));
		}
	}
}

auto Assets::muted_texture(Asset t_asset) const -> const Texture*
{
	const auto found = std::ranges::find(m_muted, t_asset, &MutedTexture::asset);

	return found != m_muted.end() ? found->texture.get() : nullptr;
}

auto Assets::load_profile_icons(Renderer* t_renderer, std::span<const u32> t_icons) -> void
{
	for (const u32 icon : t_icons) {
		const bool loaded = std::ranges::contains(m_profile_icons, icon, &ProfileIcon::icon);
		if (loaded || icon == K_DEFAULT_PROFILE_ICON) continue;

		std::vector<u8> bytes;
		if (!read_whole_file(profile_icon_path(icon), &bytes)) continue;

		int width    = 0;
		int height   = 0;
		int channels = 0;
		u8* pixels   = stbi_load_from_memory(bytes.data(), static_cast<int>(bytes.size()), &width, &height, &channels, 4);
		if (pixels == nullptr) continue;

		std::unique_ptr<Texture> texture = create_texture(t_renderer, pixels, static_cast<u32>(width), static_cast<u32>(height));
		stbi_image_free(pixels);

		if (texture != nullptr) {
			m_profile_icons.push_back(ProfileIcon{icon, std::move(texture)});
		}
	}
}

auto Assets::profile_icon(u32 t_icon) const -> const Texture*
{
	const auto found = std::ranges::find(m_profile_icons, t_icon, &ProfileIcon::icon);

	return found != m_profile_icons.end() ? found->texture.get() : texture(Asset::ICON_DEFAULT_PROFILE);
}

auto rank_emblem(RankTier t_tier) -> Asset
{
	constexpr Asset EMBLEMS[]{
		Asset::RANK_UNRANKED,
		Asset::RANK_IRON,
		Asset::RANK_BRONZE,
		Asset::RANK_SILVER,
		Asset::RANK_GOLD,
		Asset::RANK_PLATINUM,
		Asset::RANK_EMERALD,
		Asset::RANK_DIAMOND,
		Asset::RANK_MASTER,
		Asset::RANK_GRANDMASTER,
		Asset::RANK_CHALLENGER,
	};

	const auto index = static_cast<usize>(t_tier);

	return index < std::size(EMBLEMS) ? EMBLEMS[index] : Asset::RANK_UNRANKED;
}

auto rank_crest(RankTier t_tier) -> Asset
{
	constexpr Asset CRESTS[]{
		Asset::CREST_UNRANKED,
		Asset::CREST_IRON,
		Asset::CREST_BRONZE,
		Asset::CREST_SILVER,
		Asset::CREST_GOLD,
		Asset::CREST_PLATINUM,
		Asset::CREST_EMERALD,
		Asset::CREST_DIAMOND,
		Asset::CREST_MASTER,
		Asset::CREST_GRANDMASTER,
		Asset::CREST_CHALLENGER,
	};

	const auto index = static_cast<usize>(t_tier);

	return index < std::size(CRESTS) ? CRESTS[index] : Asset::CREST_UNRANKED;
}

namespace {
constexpr RankTier K_FIRST_FRAMED_TIER = RankTier::IRON;
constexpr RankTier K_LAST_FRAMED_TIER  = RankTier::CHALLENGER;

auto framed_tier_index(RankTier t_tier) -> std::optional<usize>
{
	if (t_tier < K_FIRST_FRAMED_TIER || t_tier > K_LAST_FRAMED_TIER) return std::nullopt;

	return static_cast<usize>(t_tier) - static_cast<usize>(K_FIRST_FRAMED_TIER);
}
}

auto rank_wings(RankTier t_tier) -> std::optional<Asset>
{
	constexpr Asset WINGS[]{
		Asset::WINGS_IRON,
		Asset::WINGS_BRONZE,
		Asset::WINGS_SILVER,
		Asset::WINGS_GOLD,
		Asset::WINGS_PLATINUM,
		Asset::WINGS_EMERALD,
		Asset::WINGS_DIAMOND,
		Asset::WINGS_MASTER,
		Asset::WINGS_GRANDMASTER,
		Asset::WINGS_CHALLENGER,
	};

	return framed_tier_index(t_tier).transform([&](usize t_index) { return WINGS[t_index]; });
}

auto rank_ring(RankTier t_tier) -> std::optional<Asset>
{
	constexpr std::optional<Asset> RINGS[]{
		Asset::RING_IRON,
		Asset::RING_BRONZE,
		Asset::RING_SILVER,
		Asset::RING_GOLD,
		Asset::RING_PLATINUM,
		std::nullopt,
		Asset::RING_DIAMOND,
		Asset::RING_MASTER,
		Asset::RING_GRANDMASTER,
		Asset::RING_CHALLENGER,
	};

	return framed_tier_index(t_tier).and_then([&](usize t_index) { return RINGS[t_index]; });
}

auto rank_helmet(RankTier t_tier) -> std::optional<Asset>
{
	constexpr std::optional<Asset> HELMETS[]{
		Asset::HELMET_IRON,
		Asset::HELMET_BRONZE,
		std::nullopt,
		Asset::HELMET_GOLD,
		Asset::HELMET_PLATINUM,
		Asset::HELMET_EMERALD,
		Asset::HELMET_DIAMOND,
		Asset::HELMET_MASTER,
		Asset::HELMET_GRANDMASTER,
		Asset::HELMET_CHALLENGER,
	};

	return framed_tier_index(t_tier).and_then([&](usize t_index) { return HELMETS[t_index]; });
}

namespace {
struct ValorantTierImages {
	RankTier tier;
	Asset    divisions[3];
};

constexpr ValorantTierImages K_VALORANT_TIER_IMAGES[]{
	{RankTier::IRON, {Asset::VALORANT_IRON_1, Asset::VALORANT_IRON_2, Asset::VALORANT_IRON_3}},
	{RankTier::BRONZE, {Asset::VALORANT_BRONZE_1, Asset::VALORANT_BRONZE_2, Asset::VALORANT_BRONZE_3}},
	{RankTier::SILVER, {Asset::VALORANT_SILVER_1, Asset::VALORANT_SILVER_2, Asset::VALORANT_SILVER_3}},
	{RankTier::GOLD, {Asset::VALORANT_GOLD_1, Asset::VALORANT_GOLD_2, Asset::VALORANT_GOLD_3}},
	{RankTier::PLATINUM, {Asset::VALORANT_PLATINUM_1, Asset::VALORANT_PLATINUM_2, Asset::VALORANT_PLATINUM_3}},
	{RankTier::DIAMOND, {Asset::VALORANT_DIAMOND_1, Asset::VALORANT_DIAMOND_2, Asset::VALORANT_DIAMOND_3}},
	{RankTier::ASCENDANT, {Asset::VALORANT_ASCENDANT_1, Asset::VALORANT_ASCENDANT_2, Asset::VALORANT_ASCENDANT_3}},
	{RankTier::IMMORTAL, {Asset::VALORANT_IMMORTAL_1, Asset::VALORANT_IMMORTAL_2, Asset::VALORANT_IMMORTAL_3}},
};
}

auto valorant_rank_image(const QueueRank& t_rank) -> std::optional<Asset>
{
	if (t_rank.tier == RankTier::RADIANT) return Asset::VALORANT_RADIANT;

	const auto found = std::ranges::find(K_VALORANT_TIER_IMAGES, t_rank.tier, &ValorantTierImages::tier);
	if (found == std::end(K_VALORANT_TIER_IMAGES) || t_rank.division == 0 || t_rank.division > std::size(found->divisions)) return std::nullopt;

	return found->divisions[t_rank.division - 1];
}

auto rank_badge_images() -> std::vector<Asset>
{
	std::vector<Asset> badges;

	for (const RankTier tier : each<RankTier>()) {
		badges.push_back(rank_crest(tier));
	}

	for (const ValorantTierImages& images : K_VALORANT_TIER_IMAGES) {
		badges.append_range(images.divisions);
	}

	badges.push_back(Asset::VALORANT_RADIANT);
	std::ranges::sort(badges);
	const auto repeated = std::ranges::unique(badges);
	badges.erase(repeated.begin(), repeated.end());

	return badges;
}
