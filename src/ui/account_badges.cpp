#include "ui/account_badges.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <ranges>

#include "core/animation.h"
#include "core/opgg.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "ui/controls.h"
#include "ui/text.h"
#include "ui/theme.h"

namespace {
bool g_profiles_shown = true;

using account_badges::FrameReach;

RankBorder g_rank_border = RankBorder::WINGS;
RankEmblem g_rank_emblem = RankEmblem::CLASSIC;

struct FrameArt {
	float width_per_icon;
	float center_from_top;
};

constexpr RankTier K_FIRST_FRAMED_TIER = RankTier::IRON;
constexpr usize    K_FRAMED_TIER_COUNT = 10;

struct FrameStyle {
	FrameArt   full;
	float      span_per_icon;
	FrameReach widest;
	FrameReach reach[K_FRAMED_TIER_COUNT];
};

constexpr FrameStyle K_WINGS_STYLE{
	.full          = {2.449f, 0.6813f},
	.span_per_icon = 2.915f,
	.widest        = {0.617f, 0.282f},
	.reach         = {
		{0.189f, 0.188f},
		{0.188f, 0.207f},
		{0.188f, 0.221f},
		{0.247f, 0.249f},
		{0.229f, 0.230f},
		{0.305f, 0.222f},
		{0.326f, 0.233f},
		{0.385f, 0.272f},
		{0.500f, 0.282f},
		{0.617f, 0.268f},
	},
};

constexpr FrameArt   K_RING_ART{2.286f, 0.5f};
constexpr FrameReach K_NO_RING_REACH{};

constexpr FrameStyle K_HELMET_STYLE{
	.full          = K_RING_ART,
	.span_per_icon = K_RING_ART.width_per_icon,
	.widest        = {0.316f, 0.379f},
	.reach         = {
		{0.250f, 0.332f},
		{0.297f, 0.316f},
		{0.277f, 0.344f},
		{0.238f, 0.348f},
		{0.258f, 0.363f},
		K_NO_RING_REACH,
		{0.316f, 0.359f},
		{0.285f, 0.371f},
		{0.289f, 0.379f},
		{0.277f, 0.309f},
	},
};

[[nodiscard]] auto frame_style() -> const FrameStyle&
{
	return g_rank_border == RankBorder::WINGS ? K_WINGS_STYLE : K_HELMET_STYLE;
}

constexpr float K_EXACT_ROUNDNESS      = 1.0f;
constexpr float K_BLANK_AVATAR_OPACITY = 0.55f;
constexpr float K_LEVEL_PADDING_X      = 4.0f;
constexpr float K_LEVEL_DROP           = 5.0f;
constexpr float K_LEVEL_RADIUS         = 5.0f;
constexpr float K_CREST_SIZE           = 28.0f;
constexpr float K_CREST_GAP            = 9.0f;
constexpr float K_UNRANKED_OPACITY     = 0.55f;
constexpr float K_LINE_GAP             = 2.0f;
constexpr float K_PLACEHOLDER_RADIUS   = 4.0f;
constexpr float K_PLACEHOLDER_SHARE    = 0.08f;
constexpr float K_SHIMMER_SECONDS      = 1.3f;
constexpr float K_SHIMMER_SHARE        = 0.1f;
constexpr float K_RING_GAP             = 3.0f;
constexpr float K_RING_WIDTH           = 1.5f;
constexpr float K_RING_ALPHA           = 0.9f;
constexpr float K_SHIMMER_BAND_SHARE   = 0.6f;
constexpr float K_SHIMMER_MIN_BAND     = 24.0f;
constexpr Vec2  K_TIER_PLACEHOLDER{76.0f, 11.0f};
constexpr Vec2  K_LP_PLACEHOLDER{40.0f, 9.0f};
constexpr Vec2  K_WIN_RATE_PLACEHOLDER{30.0f, 11.0f};
constexpr Color K_COLOR_IMAGE{255, 255, 255, 255};

constexpr std::string_view K_SEPARATOR         = " \xC2\xB7 ";
constexpr usize            K_TAG_CAPACITY      = 40;
constexpr std::string_view K_NO_WIN_RATE       = "-";
constexpr std::string_view K_UNRANKED_LABEL    = "Unranked";
constexpr std::string_view K_WIN_RATE_TITLE    = "Win rate";
constexpr std::string_view K_TOP_FOUR_TITLE    = "Top 4";
constexpr std::string_view K_COMPETITIVE_LABEL = "Competitive";
constexpr std::string_view K_WIDEST_RECORD     = "999W 999L";

constexpr std::string_view K_LEAGUE_PRODUCT   = "league_of_legends";
constexpr std::string_view K_TACTICS_PRODUCT  = "teamfighttactics";
constexpr std::string_view K_VALORANT_PRODUCT = "valorant";
constexpr std::string_view K_DIVISIONS[]{"", "I", "II", "III", "IV"};

constexpr EnumArray<RankTier, Color> K_TIER_COLORS{{
	Color{0, 0, 0, 0},
	Color{122, 106, 100, 255},
	Color{176, 113, 79, 255},
	Color{152, 166, 179, 255},
	Color{217, 168, 75, 255},
	Color{79, 184, 173, 255},
	Color{63, 179, 127, 255},
	Color{115, 147, 242, 255},
	Color{180, 106, 217, 255},
	Color{222, 90, 85, 255},
	Color{232, 196, 92, 255},
	Color{69, 176, 122, 255},
	Color{201, 71, 91, 255},
	Color{241, 216, 122, 255},
}};

[[nodiscard]] auto scaled(u8 t_alpha, float t_amount) -> u8
{
	return static_cast<u8>(static_cast<float>(t_alpha) * std::clamp(t_amount, 0.0f, 1.0f));
}

[[nodiscard]] auto two_line_top(Rect t_cell, const Font& t_upper, const Font& t_lower) -> float
{
	const float block = t_upper.line_height() + K_LINE_GAP + t_lower.line_height();

	return snapped_to_pixel(t_cell.center().y - block * 0.5f);
}

auto draw_two_lines(DrawList* t_draw_list, const Font& t_upper, const Font& t_lower, Vec2 t_top_left, float t_max_width, std::string_view t_first, Color t_first_color, std::string_view t_second, Color t_second_color) -> void
{
	const Vec2 first_baseline{t_top_left.x, t_top_left.y + t_upper.ascent};
	const Vec2 second_baseline{t_top_left.x, t_top_left.y + t_upper.line_height() + K_LINE_GAP + t_lower.ascent};

	draw_text_truncated(t_draw_list, t_upper, first_baseline, t_first, t_max_width, t_first_color);

	if (!t_second.empty()) {
		draw_text_truncated(t_draw_list, t_lower, second_baseline, t_second, t_max_width, t_second_color);
	}
}
}

auto account_badges::set_profiles_shown(bool t_shown) -> void
{
	g_profiles_shown = t_shown;
}

auto account_badges::has_profile(const Game& t_game) -> bool
{
	const bool riot_game = t_game.launch_product == K_LEAGUE_PRODUCT || t_game.launch_product == K_TACTICS_PRODUCT || t_game.launch_product == K_VALORANT_PRODUCT;

	return g_profiles_shown && riot_game;
}

auto account_badges::has_ranks(const Game& t_game) -> bool
{
	return has_profile(t_game);
}

auto account_badges::ranked_game(const Game& t_game) -> RankedGame
{
	if (t_game.launch_product == K_TACTICS_PRODUCT) return RankedGame::TFT;
	if (t_game.launch_product == K_VALORANT_PRODUCT) return RankedGame::VALORANT;

	return RankedGame::LEAGUE;
}

auto account_badges::win_rate_title(const Game& t_game) -> std::string_view
{
	return ranked_game(t_game) == RankedGame::TFT ? K_TOP_FOUR_TITLE : K_WIN_RATE_TITLE;
}

auto account_badges::record_label(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view
{
	if (t_game == RankedGame::TFT) return format_into(t_buffer, "{} games", t_rank.games());

	return format_into(t_buffer, "{}W {}L", t_rank.wins, t_rank.losses);
}

auto account_badges::standing(const Account& t_account, RankedGame t_game) -> Standing
{
	const AccountStats& stats = t_account.stats;

	if (t_account.riot_id[0] == '\0') return Standing::NO_RIOT_ID;
	if (stats.is_unknown(t_game)) return Standing::NOT_FOUND;
	if (stats.covers(t_game)) return stats.main_rank(t_game).tier == RankTier::UNRANKED ? Standing::UNRANKED : Standing::RANKED;
	if (t_game == RankedGame::VALORANT) return Standing::LOOKING_UP;
	if (t_account.region[0] == '\0' || !opgg::supports_region(t_account.region)) return Standing::NO_REGION;

	return Standing::LOOKING_UP;
}

auto account_badges::tier_color(RankTier t_tier) -> std::optional<Color>
{
	if (t_tier == RankTier::UNRANKED || t_tier == RankTier::COUNT) return std::nullopt;

	return K_TIER_COLORS[t_tier];
}

auto account_badges::tier_label(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view
{
	const std::string_view name = tier_name(t_rank.tier);
	if (!has_divisions(t_rank.tier) || t_rank.division >= std::size(K_DIVISIONS)) return name;
	if (t_game == RankedGame::VALORANT) return format_into(t_buffer, "{} {}", name, t_rank.division);

	return format_into(t_buffer, "{} {}", name, K_DIVISIONS[t_rank.division]);
}

auto account_badges::rank_detail(RankedGame t_game, const QueueRank& t_rank, char (&t_buffer)[32]) -> std::string_view
{
	if (t_game == RankedGame::VALORANT) return K_COMPETITIVE_LABEL;

	return format_into(t_buffer, "{} LP", t_rank.lp);
}

auto account_badges::crest_image(RankedGame t_game, const QueueRank& t_rank) -> std::optional<Asset>
{
	if (t_game == RankedGame::VALORANT) return valorant_rank_image(t_rank);

	return rank_crest(t_rank.tier);
}

auto account_badges::emblem_image(RankedGame t_game, const QueueRank& t_rank) -> std::optional<Asset>
{
	if (t_game == RankedGame::VALORANT) return valorant_rank_image(t_rank);

	const Asset classic = rank_emblem(t_rank.tier);
	if (g_rank_emblem != RankEmblem::HELMET) return classic;

	return rank_helmet(t_rank.tier).value_or(classic);
}

auto account_badges::draw_rank_image(DrawList* t_draw_list, const Assets* t_assets, Rect t_box, std::optional<Asset> t_image, u8 t_alpha) -> void
{
	if (!t_image) return;

	const Texture* image  = t_assets->texture(*t_image);
	const float    aspect = image->aspect();
	const bool     wider  = aspect > t_box.w / t_box.h;
	const float    width  = wider ? t_box.w : t_box.h * aspect;
	const float    height = wider ? t_box.w / aspect : t_box.h;

	t_draw_list->add_image(t_box.centered(width, height), image, faded(K_COLOR_IMAGE, t_alpha));
}

auto account_badges::newest_fetch(const Library& t_library, const VisibleAccounts& t_accounts, RankedGame t_game) -> i64
{
	i64 newest = 0;

	for (const AccountRef account : t_accounts.view()) {
		newest = std::max(newest, t_library.account(account)->stats.fetched_time(t_game));
	}

	return newest;
}

auto account_badges::widest_tier_width(const Font& t_font) -> float
{
	float widest = text_width(t_font, K_UNRANKED_LABEL);

	for (const RankedGame game : {RankedGame::LEAGUE, RankedGame::VALORANT}) {
		for (const RankTier tier : each<RankTier>()) {
			for (const u8 division : std::views::iota(u8{0}, static_cast<u8>(std::size(K_DIVISIONS)))) {
				char tier_text[32];
				widest = std::max(widest, text_width(t_font, tier_label(game, QueueRank{.tier = tier, .division = division}, tier_text)));
			}
		}
	}

	return widest;
}

auto account_badges::widest_record_width(const Font& t_font) -> float
{
	return text_width(t_font, K_WIDEST_RECORD);
}

auto account_badges::rank_cell_width(const Fonts* t_fonts) -> float
{
	return std::ceil(K_CREST_SIZE + K_CREST_GAP + widest_tier_width(t_fonts->body));
}

auto account_badges::win_rate_cell_width(const Fonts* t_fonts) -> float
{
	return std::ceil(std::max(text_width(t_fonts->caption, K_WIN_RATE_TITLE), widest_record_width(t_fonts->caption)));
}

auto account_badges::add_riot_id_rect(const Font& t_font, Vec2 t_baseline) -> Rect
{
	return Rect{t_baseline.x, t_baseline.y - t_font.ascent, text_width(t_font, K_ADD_RIOT_ID_LABEL), t_font.line_height()};
}

auto account_badges::has_blank_face(const Account& t_account, RankedGame t_game) -> bool
{
	const AccountStats& stats = t_account.stats;

	return t_account.riot_id[0] == '\0' || stats.is_unknown(t_game) || !stats.covers(t_game);
}

auto account_badges::draw_face(DrawList* t_draw_list, const Assets* t_assets, Rect t_icon, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void
{
	const RoundnessScope exact{K_EXACT_ROUNDNESS};

	const bool        blank  = has_blank_face(t_account, t_game);
	const Texture*    image  = blank ? t_assets->texture(Asset::ICON_DEFAULT_PROFILE) : t_assets->profile_icon(t_account.stats.icon_in(t_game));
	const u8          shown  = blank ? scaled(t_alpha, K_BLANK_AVATAR_OPACITY) : t_alpha;
	const CornerRadii circle = rounded(t_icon.w * 0.5f);

	t_draw_list->add_image(t_icon, image, faded(K_COLOR_IMAGE, shown), circle);
	t_draw_list->add_rounded_outline(t_icon, circle, 1.0f, faded(g_theme.separator, t_alpha));
}

auto account_badges::draw_avatar(DrawList* t_draw_list, const Assets* t_assets, const Font& t_level_font, Rect t_icon, const Account& t_account, RankedGame t_game, Color t_level_fill, u8 t_alpha) -> void
{
	const RoundnessScope exact{K_EXACT_ROUNDNESS};

	const AccountStats& stats = t_account.stats;
	const u32           level = stats.level_in(t_game);

	draw_face(t_draw_list, t_assets, t_icon, t_account, t_game, t_alpha);

	if (has_blank_face(t_account, t_game) || level == 0) return;

	char                   digits[16];
	const std::string_view label  = format_into(digits, "{}", level);
	const float            width  = std::ceil(text_width(t_level_font, label) + K_LEVEL_PADDING_X * 2.0f);
	const float            height = std::ceil(t_level_font.line_height());
	const float            x      = snapped_to_pixel(t_icon.center().x - width * 0.5f);
	const float            y      = snapped_to_pixel(t_icon.bottom() + K_LEVEL_DROP - height);
	const Rect             badge{x, y, width, height};

	t_draw_list->add_bordered_rect(badge, rounded(K_LEVEL_RADIUS), faded(t_level_fill, t_alpha), faded(g_theme.separator, t_alpha), 1.0f);
	draw_text_centered(t_draw_list, t_level_font, badge, label, faded(g_theme.text_dim, t_alpha));
}

auto account_badges::set_rank_border(RankBorder t_border) -> void
{
	g_rank_border = t_border;
}

auto account_badges::set_rank_emblem(RankEmblem t_emblem) -> void
{
	g_rank_emblem = t_emblem;
}

auto account_badges::frames_ranks(RankedGame t_game) -> bool
{
	return g_rank_border != RankBorder::OFF && t_game != RankedGame::VALORANT;
}

auto account_badges::frame_image(const Account& t_account, RankedGame t_game) -> std::optional<Asset>
{
	if (!frames_ranks(t_game) || standing(t_account, t_game) != Standing::RANKED) return std::nullopt;

	const RankTier tier = t_account.stats.main_rank(t_game).tier;
	if (g_rank_border == RankBorder::HELMET) return rank_ring(tier);

	return rank_wings(tier);
}

auto account_badges::frame_reach(const Account& t_account, RankedGame t_game, float t_icon_size) -> FrameReach
{
	const FrameReach bare{t_icon_size * 0.5f, t_icon_size * 0.5f};
	if (!frame_image(t_account, t_game)) return bare;

	const FrameStyle& style = frame_style();
	const auto        index = static_cast<usize>(t_account.stats.main_rank(t_game).tier) - static_cast<usize>(K_FIRST_FRAMED_TIER);
	const FrameReach  reach = style.reach[std::min(index, K_FRAMED_TIER_COUNT - 1)];
	const float       span  = t_icon_size * style.span_per_icon;

	return FrameReach{std::max(bare.up, reach.up * span), std::max(bare.down, reach.down * span)};
}

auto account_badges::widest_frame_reach(float t_icon_size) -> FrameReach
{
	const FrameStyle& style = frame_style();
	const float       span  = t_icon_size * style.span_per_icon;

	return FrameReach{style.widest.up * span, style.widest.down * span};
}

auto account_badges::draw_framed_avatar(DrawList* t_draw_list, const Assets* t_assets, const Font& t_level_font, Rect t_icon, const Account& t_account, RankedGame t_game, Color t_level_fill, u8 t_alpha) -> void
{
	const std::optional<Asset> frame = frame_image(t_account, t_game);

	if (!frame) {
		draw_avatar(t_draw_list, t_assets, t_level_font, t_icon, t_account, t_game, t_level_fill, t_alpha);
		return;
	}

	draw_face(t_draw_list, t_assets, t_icon, t_account, t_game, t_alpha);

	const FrameArt art    = frame_style().full;
	const Texture* image  = t_assets->texture(*frame);
	const float    width  = t_icon.w * art.width_per_icon;
	const float    height = width / image->aspect();
	const Vec2     center = t_icon.center();

	t_draw_list->add_image(Rect{center.x - width * 0.5f, center.y - height * art.center_from_top, width, height}, image, faded(K_COLOR_IMAGE, t_alpha));
}

auto account_badges::draw_ringed_avatar(DrawList* t_draw_list, const Assets* t_assets, const Font& t_level_font, Rect t_icon, const Account& t_account, RankedGame t_game, Color t_level_fill, u8 t_alpha) -> void
{
	const bool                 ringed = frames_ranks(t_game) && standing(t_account, t_game) == Standing::RANKED;
	const std::optional<Color> tier   = ringed ? tier_color(t_account.stats.main_rank(t_game).tier) : std::nullopt;

	if (!tier) {
		draw_avatar(t_draw_list, t_assets, t_level_font, t_icon, t_account, t_game, t_level_fill, t_alpha);
		return;
	}

	const RoundnessScope exact{K_EXACT_ROUNDNESS};

	draw_face(t_draw_list, t_assets, t_icon, t_account, t_game, t_alpha);

	const Rect ring = t_icon.inset(-K_RING_GAP);

	t_draw_list->add_rounded_outline(ring, rounded(ring.w * 0.5f), K_RING_WIDTH, faded(with_alpha(*tier, to_alpha(K_RING_ALPHA)), t_alpha));
}

auto account_badges::name_width(const Font& t_font, const Account& t_account) -> float
{
	return name_width(t_font, t_font, t_account);
}

auto account_badges::name_width(const Font& t_name_font, const Font& t_tag_font, const Account& t_account) -> float
{
	const std::optional<RiotId> riot_id = parse_riot_id(t_account.riot_id);
	if (!riot_id) return text_width(t_name_font, t_account.username);

	char                   tag_text[K_TAG_CAPACITY];
	const std::string_view tag = format_into(tag_text, "#{}", riot_id->tag_line);

	return text_width(t_name_font, riot_id->game_name) + text_width(t_tag_font, tag);
}

auto account_badges::draw_name(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, Color t_color, u8 t_alpha) -> void
{
	draw_name(t_draw_list, t_font, t_font, t_baseline, t_max_width, t_account, t_color, t_alpha);
}

auto account_badges::draw_name(DrawList* t_draw_list, const Font& t_name_font, const Font& t_tag_font, Vec2 t_baseline, float t_max_width, const Account& t_account, Color t_color, u8 t_alpha) -> void
{
	const std::optional<RiotId> riot_id = parse_riot_id(t_account.riot_id);

	if (!riot_id) {
		draw_text_truncated(t_draw_list, t_name_font, t_baseline, t_account.username, t_max_width, faded(t_color, t_alpha));
		return;
	}

	char                   tag_text[K_TAG_CAPACITY];
	const std::string_view tag        = format_into(tag_text, "#{}", riot_id->tag_line);
	const float            name_width = std::min(text_width(t_name_font, riot_id->game_name), t_max_width);
	const float            tag_room   = t_max_width - name_width;

	draw_text_truncated(t_draw_list, t_name_font, t_baseline, riot_id->game_name, t_max_width, faded(t_color, t_alpha));

	if (tag_room <= 0.0f) return;

	const Vec2 tag_baseline{t_baseline.x + name_width, t_baseline.y};
	draw_text_truncated(t_draw_list, t_tag_font, tag_baseline, tag, tag_room, faded(g_theme.text_faint, t_alpha));
}

auto account_badges::draw_subline(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, float t_max_width, const Account& t_account, RankedGame t_game, Color t_link, u8 t_alpha) -> void
{
	const bool             has_riot_id = t_account.riot_id[0] != '\0';
	const std::string_view note        = t_account.note;
	const Color            faint       = faded(g_theme.text_faint, t_alpha);

	if (has_riot_id && t_account.stats.is_unknown(t_game)) {
		const Vec2 top_left{t_baseline.x, t_baseline.y - t_font.ascent};
		controls::draw_notice(t_draw_list, t_font, top_left, controls::NoticeKind::ALERT, K_NOT_FOUND_LABEL, faded(controls::caution_color(), t_alpha));
		return;
	}

	const bool             linked = !has_riot_id;
	const std::string_view lead   = linked ? K_ADD_RIOT_ID_LABEL : std::string_view{t_account.username};
	const Color            color  = linked ? t_link : g_theme.text_dim;
	const float            lead_w = std::min(text_width(t_font, lead), t_max_width);

	draw_text_truncated(t_draw_list, t_font, t_baseline, lead, t_max_width, faded(color, t_alpha));

	const float room = t_max_width - lead_w - text_width(t_font, K_SEPARATOR);
	if (note.empty() || room <= 0.0f) return;

	const Vec2 separator_baseline{t_baseline.x + lead_w, t_baseline.y};
	const Vec2 note_baseline{separator_baseline.x + text_width(t_font, K_SEPARATOR), t_baseline.y};

	draw_text(t_draw_list, t_font, separator_baseline, K_SEPARATOR, faint);
	draw_text_truncated(t_draw_list, t_font, note_baseline, note, room, faint);
}

auto account_badges::draw_rank_cell(DrawList* t_draw_list, const Assets* t_assets, const Fonts* t_fonts, Rect t_cell, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void
{
	const Standing state = standing(t_account, t_game);
	if (state != Standing::LOOKING_UP && state != Standing::UNRANKED && state != Standing::RANKED) return;

	const Font& body      = t_fonts->body;
	const Font& secondary = t_fonts->secondary;
	const float crest_y   = snapped_to_pixel(t_cell.center().y - K_CREST_SIZE * 0.5f);
	const Rect  crest{t_cell.x, crest_y, K_CREST_SIZE, K_CREST_SIZE};
	const float text_x = crest.right() + K_CREST_GAP;
	const float room   = std::max(0.0f, t_cell.right() - text_x);
	const float top    = two_line_top(t_cell, body, secondary);

	if (state == Standing::LOOKING_UP) {
		const Rect tier{text_x, top + body.line_height() - K_TIER_PLACEHOLDER.y, K_TIER_PLACEHOLDER.x, K_TIER_PLACEHOLDER.y};
		const Rect lp{text_x, top + body.line_height() + K_LINE_GAP, K_LP_PLACEHOLDER.x, K_LP_PLACEHOLDER.y};

		draw_placeholder(t_draw_list, crest, t_alpha);
		draw_placeholder(t_draw_list, tier, t_alpha);
		draw_placeholder(t_draw_list, lp, t_alpha);
		return;
	}

	const AccountStats& stats = t_account.stats;
	const QueueRank&    rank  = stats.main_rank(t_game);
	char                tier_text[32];
	char                second_text[32];

	if (state == Standing::UNRANKED) {
		const u32              level_number = stats.level_in(t_game);
		const std::string_view level        = level_number > 0 ? format_into(second_text, "Level {}", level_number) : std::string_view{};
		draw_rank_image(t_draw_list, t_assets, crest, crest_image(t_game, rank), scaled(t_alpha, K_UNRANKED_OPACITY));
		draw_two_lines(t_draw_list, body, secondary, Vec2{text_x, top}, room, K_UNRANKED_LABEL, faded(g_theme.text_dim, t_alpha), level, faded(g_theme.text_dim, t_alpha));
		return;
	}

	draw_rank_image(t_draw_list, t_assets, crest, crest_image(t_game, rank), t_alpha);
	draw_two_lines(t_draw_list, body, secondary, Vec2{text_x, top}, room, tier_label(t_game, rank, tier_text), faded(g_theme.text, t_alpha), rank_detail(t_game, rank, second_text), faded(g_theme.text_dim, t_alpha));
}

auto account_badges::draw_win_rate_cell(DrawList* t_draw_list, const Fonts* t_fonts, Rect t_cell, const Account& t_account, RankedGame t_game, u8 t_alpha) -> void
{
	const Font&      body    = t_fonts->body;
	const Font&      caption = t_fonts->caption;
	const Standing   state   = standing(t_account, t_game);
	const QueueRank& rank    = t_account.stats.main_rank(t_game);

	if (state == Standing::LOOKING_UP) {
		const float y = snapped_to_pixel(t_cell.center().y - K_WIN_RATE_PLACEHOLDER.y * 0.5f);
		draw_placeholder(t_draw_list, Rect{t_cell.x, y, K_WIN_RATE_PLACEHOLDER.x, K_WIN_RATE_PLACEHOLDER.y}, t_alpha);
		return;
	}

	const std::optional<u32> percent = state == Standing::RANKED ? rank.win_rate_percent() : std::nullopt;

	if (!percent) {
		const Vec2 dash_baseline{t_cell.x, t_fonts->secondary.centered_baseline(t_cell)};
		draw_text(t_draw_list, t_fonts->secondary, dash_baseline, K_NO_WIN_RATE, faded(g_theme.text_faint, t_alpha));
		return;
	}

	char                   rate_text[16];
	char                   record_text[32];
	const std::string_view rate   = format_into(rate_text, "{}%", *percent);
	const std::string_view record = record_label(t_game, rank, record_text);
	const float            top    = two_line_top(t_cell, body, caption);

	draw_two_lines(t_draw_list, body, caption, Vec2{t_cell.x, top}, t_cell.w, rate, faded(g_theme.text, t_alpha), record, faded(g_theme.text_faint, t_alpha));
}

auto account_badges::draw_placeholder(DrawList* t_draw_list, Rect t_rect, u8 t_alpha) -> void
{
	const Color shade = with_alpha(g_theme.text, static_cast<u8>(255.0f * K_PLACEHOLDER_SHARE));
	t_draw_list->add_rounded_rect(t_rect, rounded(K_PLACEHOLDER_RADIUS), faded(shade, t_alpha));

	if (!animation::is_enabled()) return;

	const double seconds = std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count();
	const auto   phase   = static_cast<float>(std::fmod(seconds, K_SHIMMER_SECONDS) / K_SHIMMER_SECONDS);
	const float  band    = std::max(t_rect.w * K_SHIMMER_BAND_SHARE, K_SHIMMER_MIN_BAND);
	const float  x       = t_rect.x - band + (t_rect.w + band) * phase;
	const Color  peak    = with_alpha(g_theme.text, scaled(t_alpha, K_SHIMMER_SHARE));
	const Color  edge    = with_alpha(g_theme.text, 0);
	const float  half    = band * 0.5f;

	t_draw_list->push_clip(t_rect);
	t_draw_list->add_gradient(Rect{x, t_rect.y, half, t_rect.h}, edge, peak, edge, peak);
	t_draw_list->add_gradient(Rect{x + half, t_rect.y, half, t_rect.h}, peak, edge, peak, edge);
	t_draw_list->pop_clip();

	animation::request_frame();
}
