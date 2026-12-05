#include "core/opgg.h"

#include <algorithm>
#include <charconv>
#include <format>
#include <cctype>
#include <optional>
#include <unordered_map>
#include <vector>

#include <nlohmann/json.hpp>

#include "core/str.h"

using nlohmann::json;

namespace {
constexpr std::string_view K_PROFILE_TOOL       = "lol_get_summoner_profile";
constexpr std::string_view K_SOLO_QUEUE         = "SOLORANKED";
constexpr std::string_view K_FLEX_QUEUE         = "FLEXRANKED";
constexpr std::string_view K_ICON_NAME_PREFIX   = "profileIcon";
constexpr std::string_view K_NOT_FOUND_MESSAGE  = "not found";
constexpr std::string_view K_CLASS_PREFIX       = "class ";
constexpr u8               K_LOWEST_DIVISION    = 4;
constexpr u32              K_MAX_LP             = 0xFFFF;
constexpr u32              K_BITS_PER_HEX_DIGIT = 4;
constexpr u8               K_LOW_HEX_DIGIT      = 0x0F;
constexpr std::string_view K_HEX_DIGITS         = "0123456789ABCDEF";

constexpr std::string_view K_LEAGUE_PAGE_URL   = "https://op.gg/lol/summoners/{}/{}-{}";
constexpr std::string_view K_TFT_PAGE_URL      = "https://op.gg/tft/summoners/{}/{}-{}";
constexpr std::string_view K_DPM_PAGE_URL      = "https://dpm.lol/{}-{}";
constexpr std::string_view K_VALORANT_PAGE_URL = "https://op.gg/valorant/profile/{}-{}";
constexpr std::string_view K_VALORANT_CARD_URL = "https://c-valorant-api.op.gg/Assets/PlayerCards/{}_small.png";
constexpr std::string_view K_PAGE_PROFILE_KEY  = R"(\"profile\":{)";
constexpr std::string_view K_TFT_RANKED_QUEUE  = "RANKED_TFT";
constexpr std::string_view K_DOUBLE_UP_QUEUE   = "RANKED_TFT_DOUBLE_UP";
constexpr std::string_view K_ROMAN_DIVISIONS[]{"I", "II", "III", "IV"};

constexpr u32      K_FIRST_RANKED_TIER_ID = 3;
constexpr u32      K_RADIANT_TIER_ID      = 27;
constexpr u32      K_VALORANT_DIVISIONS   = 3;
constexpr RankTier K_VALORANT_TIERS[]{RankTier::IRON, RankTier::BRONZE, RankTier::SILVER, RankTier::GOLD, RankTier::PLATINUM, RankTier::DIAMOND, RankTier::ASCENDANT, RankTier::IMMORTAL};

constexpr std::string_view K_REGIONS[]{"NA", "EUW", "EUNE", "KR", "JP", "BR", "LAN", "LAS", "OCE", "TR", "RU", "ME", "SG", "PH", "TH", "TW", "VN"};

constexpr std::string_view K_PROFILE_FIELDS[]{
	"data.summoner.{game_name,tagline,level,profile_image_url,puuid}",
	"data.summoner.league_stats[].{game_type,win,lose}",
	"data.summoner.league_stats[].tier_info.{tier,division,lp}",
};

class NotationReader {
  public:
	explicit NotationReader(std::string_view t_text)
		: m_text(t_text)
	{
	}

	[[nodiscard]] auto read() -> std::optional<json>
	{
		read_schema();

		std::optional<json> value = read_value();
		skip_space();

		return m_position == m_text.size() ? value : std::nullopt;
	}

  private:
	auto read_schema() -> void
	{
		while (m_text.substr(m_position).starts_with(K_CLASS_PREFIX)) {
			const usize line_end = std::min(m_text.find('\n', m_position), m_text.size());
			const auto  line     = m_text.substr(m_position + K_CLASS_PREFIX.size(), line_end - m_position - K_CLASS_PREFIX.size());
			const usize colon    = line.find(':');

			if (colon != std::string_view::npos) {
				std::vector<std::string> fields;

				for (std::string_view rest = line.substr(colon + 1); !rest.empty();) {
					const usize comma = rest.find(',');
					fields.emplace_back(trimmed(rest.substr(0, comma)));
					rest = comma == std::string_view::npos ? std::string_view{} : rest.substr(comma + 1);
				}

				m_schema[std::string{trimmed(line.substr(0, colon))}] = std::move(fields);
			}

			m_position = std::min(line_end + 1, m_text.size());
		}
	}

	auto skip_space() -> void
	{
		while (m_position < m_text.size() && std::isspace(static_cast<unsigned char>(m_text[m_position]))) {
			m_position += 1;
		}
	}

	[[nodiscard]] auto read_list(char t_close) -> std::optional<std::vector<json>>
	{
		std::vector<json> items;
		skip_space();

		if (m_position < m_text.size() && m_text[m_position] == t_close) {
			m_position += 1;
			return items;
		}

		while (m_position < m_text.size()) {
			std::optional<json> item = read_value();
			if (!item) return std::nullopt;

			items.push_back(std::move(*item));
			skip_space();

			if (m_position >= m_text.size()) return std::nullopt;

			const char next = m_text[m_position];
			m_position += 1;

			if (next == t_close) return items;
			if (next != ',') return std::nullopt;
		}

		return std::nullopt;
	}

	[[nodiscard]] auto read_string() -> std::optional<json>
	{
		usize end = m_position + 1;

		while (end < m_text.size() && m_text[end] != '"') {
			end += m_text[end] == '\\' ? 2 : 1;
		}

		if (end >= m_text.size()) return std::nullopt;

		json parsed = json::parse(m_text.substr(m_position, end + 1 - m_position), nullptr, false);
		m_position  = end + 1;

		return parsed.is_discarded() ? std::nullopt : std::optional{std::move(parsed)};
	}

	[[nodiscard]] auto read_number() -> std::optional<json>
	{
		const usize start = m_position;

		while (m_position < m_text.size() && (std::isdigit(static_cast<unsigned char>(m_text[m_position])) || std::string_view{"+-.eE"}.contains(m_text[m_position]))) {
			m_position += 1;
		}

		json parsed = json::parse(m_text.substr(start, m_position - start), nullptr, false);

		return parsed.is_discarded() ? std::nullopt : std::optional{std::move(parsed)};
	}

	[[nodiscard]] auto read_word() -> std::optional<json>
	{
		const usize start = m_position;

		while (m_position < m_text.size() && (std::isalnum(static_cast<unsigned char>(m_text[m_position])) || m_text[m_position] == '_')) {
			m_position += 1;
		}

		const std::string_view word = m_text.substr(start, m_position - start);

		if (word == "null" || word == "None") return json(nullptr);
		if (word == "true" || word == "True") return json(true);
		if (word == "false" || word == "False") return json(false);

		skip_space();
		if (m_position >= m_text.size() || m_text[m_position] != '(') return json(word);

		m_position += 1;

		const std::optional<std::vector<json>> arguments = read_list(')');
		if (!arguments) return std::nullopt;

		const auto                      known  = m_schema.find(std::string{word});
		const std::vector<std::string>* fields = known != m_schema.end() ? &known->second : nullptr;
		json                            object = json::object();

		for (usize index = 0; index < arguments->size(); index += 1) {
			const std::string key = fields != nullptr && index < fields->size() ? (*fields)[index] : "_" + std::to_string(index);
			object[key]           = (*arguments)[index];
		}

		return object;
	}

	[[nodiscard]] auto read_value() -> std::optional<json>
	{
		skip_space();
		if (m_position >= m_text.size()) return std::nullopt;

		const char first = m_text[m_position];

		if (first == '"') return read_string();
		if (first == '-' || std::isdigit(static_cast<unsigned char>(first))) return read_number();

		if (first == '[') {
			m_position += 1;
			std::optional<std::vector<json>> items = read_list(']');

			return items ? std::optional{json(std::move(*items))} : std::nullopt;
		}

		if (std::isalpha(static_cast<unsigned char>(first)) || first == '_') return read_word();

		return std::nullopt;
	}

	std::string_view                                          m_text;
	usize                                                     m_position = 0;
	std::unordered_map<std::string, std::vector<std::string>> m_schema;
};

[[nodiscard]] auto read_notation(std::string_view t_text) -> std::optional<json>
{
	if (t_text.starts_with('{') || t_text.starts_with('[')) {
		json parsed = json::parse(t_text, nullptr, false);
		if (!parsed.is_discarded()) return parsed;
	}

	return NotationReader{t_text}.read();
}

[[nodiscard]] auto number_or_zero(const json& t_value) -> u64
{
	return t_value.is_number_unsigned() || (t_value.is_number_integer() && t_value.get<i64>() > 0) ? t_value.get<u64>() : 0;
}

[[nodiscard]] auto field(const json& t_object, std::string_view t_key) -> const json&
{
	static const json missing;

	if (!t_object.is_object()) return missing;

	const auto found = t_object.find(t_key);

	return found != t_object.end() ? *found : missing;
}

[[nodiscard]] auto queue_rank(const json& t_stat) -> QueueRank
{
	const json&    tier_info = field(t_stat, "tier_info");
	const json&    tier      = field(tier_info, "tier");
	const RankTier ranked    = tier.is_string() ? tier_from_name(tier.get<std::string>()) : RankTier::UNRANKED;
	const u64      division  = number_or_zero(field(tier_info, "division"));

	if (ranked == RankTier::UNRANKED) return QueueRank{};

	return QueueRank{
		.tier     = ranked,
		.division = has_divisions(ranked) && division >= 1 && division <= K_LOWEST_DIVISION ? static_cast<u8>(division) : u8{0},
		.lp       = static_cast<u16>(std::min<u64>(number_or_zero(field(tier_info, "lp")), K_MAX_LP)),
		.wins     = static_cast<u32>(number_or_zero(field(t_stat, "win"))),
		.losses   = static_cast<u32>(number_or_zero(field(t_stat, "lose"))),
	};
}

[[nodiscard]] auto is_text(const json& t_value, std::string_view t_text) -> bool
{
	return t_value.is_string() && t_value.get_ref<const std::string&>() == t_text;
}

[[nodiscard]] auto is_not_found(std::string_view t_message) -> bool
{
	return find_ignoring_case(t_message, K_NOT_FOUND_MESSAGE) != std::string_view::npos;
}

[[nodiscard]] auto is_unreserved(char t_character) -> bool
{
	return std::isalnum(static_cast<unsigned char>(t_character)) != 0 || std::string_view{"-_.~"}.contains(t_character);
}

[[nodiscard]] auto url_encoded(std::string_view t_text) -> std::string
{
	std::string encoded;

	for (const char character : t_text) {
		if (is_unreserved(character)) {
			encoded.push_back(character);
			continue;
		}

		const auto byte = static_cast<u8>(character);
		encoded.push_back('%');
		encoded.push_back(K_HEX_DIGITS[byte >> K_BITS_PER_HEX_DIGIT]);
		encoded.push_back(K_HEX_DIGITS[byte & K_LOW_HEX_DIGIT]);
	}

	return encoded;
}

[[nodiscard]] auto lowercase(std::string_view t_text) -> std::string
{
	std::string lowered{t_text};
	std::ranges::transform(lowered, lowered.begin(), [](char t_character) { return static_cast<char>(std::tolower(static_cast<unsigned char>(t_character))); });

	return lowered;
}

[[nodiscard]] auto embedded_object(std::string_view t_page, std::string_view t_key) -> std::string
{
	const usize found = t_page.find(t_key);
	if (found == std::string_view::npos) return {};

	std::string object;
	u32         depth     = 0;
	bool        in_string = false;
	bool        escaping  = false;

	for (usize index = found + t_key.size() - 1; index < t_page.size(); index += 1) {
		char character = t_page[index];
		if (character == '"') return {};

		if (character == '\\' && index + 1 < t_page.size()) {
			index += 1;
			const char escaped = t_page[index];

			if (!std::string_view{"\"\\/"}.contains(escaped)) {
				object.push_back(character);
				object.push_back(escaped);
				continue;
			}

			character = escaped;
		}

		object.push_back(character);

		if (escaping) {
			escaping = false;
		} else if (in_string) {
			escaping  = character == '\\';
			in_string = character != '"';
		} else if (character == '"') {
			in_string = true;
		} else if (character == '{') {
			depth += 1;
		} else if (character == '}') {
			depth -= 1;
			if (depth == 0) return object;
		}
	}

	return {};
}

[[nodiscard]] auto roman_division(const json& t_value) -> u8
{
	if (!t_value.is_string()) return 0;

	const auto found = std::ranges::find(K_ROMAN_DIVISIONS, std::string_view{t_value.get_ref<const std::string&>()});

	return found != std::end(K_ROMAN_DIVISIONS) ? static_cast<u8>(std::distance(std::begin(K_ROMAN_DIVISIONS), found) + 1) : u8{0};
}

[[nodiscard]] auto tft_rank(const json& t_rank) -> QueueRank
{
	const json&    tier   = field(t_rank, "tier");
	const RankTier ranked = tier.is_string() ? tier_from_name(tier.get<std::string>()) : RankTier::UNRANKED;
	if (ranked == RankTier::UNRANKED) return QueueRank{};

	const u64 games = number_or_zero(field(t_rank, "games"));
	const u64 top4  = std::min(number_or_zero(field(t_rank, "top4Count")), games);

	return QueueRank{
		.tier     = ranked,
		.division = has_divisions(ranked) ? roman_division(field(t_rank, "division")) : u8{0},
		.lp       = static_cast<u16>(std::min<u64>(number_or_zero(field(t_rank, "points")), K_MAX_LP)),
		.wins     = static_cast<u32>(top4),
		.losses   = static_cast<u32>(games - top4),
	};
}

[[nodiscard]] auto valorant_rank(u64 t_tier_id) -> QueueRank
{
	if (t_tier_id == K_RADIANT_TIER_ID) return QueueRank{.tier = RankTier::RADIANT};
	if (t_tier_id < K_FIRST_RANKED_TIER_ID || t_tier_id > K_RADIANT_TIER_ID) return QueueRank{};

	const u64 step = t_tier_id - K_FIRST_RANKED_TIER_ID;

	return QueueRank{
		.tier     = K_VALORANT_TIERS[step / K_VALORANT_DIVISIONS],
		.division = static_cast<u8>(step % K_VALORANT_DIVISIONS + 1),
	};
}
}

namespace opgg {

auto supports_region(std::string_view t_region) -> bool
{
	return std::ranges::contains(K_REGIONS, t_region);
}

auto profile_request(RiotId t_riot_id, std::string_view t_region) -> std::string
{
	const json request{
		{"jsonrpc", "2.0"},
		{"id", 1},
		{"method", "tools/call"},
		{"params",
	     {
			 {"name", K_PROFILE_TOOL},
			 {"arguments",
	          {
				  {"game_name", t_riot_id.game_name},
				  {"tag_line", t_riot_id.tag_line},
				  {"region", t_region},
				  {"desired_output_fields", K_PROFILE_FIELDS},
			  }},
		 }},
	};

	return request.dump();
}

auto read_profile(std::string_view t_reply) -> std::expected<AccountStats, ProfileProblem>
{
	const json reply = json::parse(t_reply, nullptr, false);
	if (reply.is_discarded() || !reply.is_object()) return std::unexpected(ProfileProblem::UNREADABLE);

	if (const json& error = field(reply, "error"); !error.is_null()) {
		const json& message = field(error, "message");
		return std::unexpected(message.is_string() && is_not_found(message.get<std::string>()) ? ProfileProblem::NOT_FOUND : ProfileProblem::REFUSED);
	}

	const json& result  = field(reply, "result");
	const json& content = field(result, "content");
	if (!content.is_array()) return std::unexpected(ProfileProblem::UNREADABLE);

	const auto text = std::ranges::find_if(content, [](const json& t_part) { return is_text(field(t_part, "type"), "text") && field(t_part, "text").is_string(); });
	if (text == content.end()) return std::unexpected(ProfileProblem::UNREADABLE);

	const std::string body = (*text)["text"].get<std::string>();

	if (field(result, "isError") == true) return std::unexpected(is_not_found(body) ? ProfileProblem::NOT_FOUND : ProfileProblem::REFUSED);

	const std::optional<json> parsed = read_notation(body);
	if (!parsed) return std::unexpected(ProfileProblem::UNREADABLE);

	const json& summoner = field(field(*parsed, "data"), "summoner");
	if (!summoner.is_object()) return std::unexpected(ProfileProblem::NOT_FOUND);

	AccountStats stats{.level = static_cast<u32>(number_or_zero(field(summoner, "level")))};

	if (const json& icon = field(summoner, "profile_image_url"); icon.is_string()) {
		stats.icon_id = icon_id_from_url(icon.get<std::string>());
	}

	if (const json& puuid = field(summoner, "puuid"); puuid.is_string()) {
		copy_to(puuid.get<std::string>(), stats.puuid);
	}

	if (const json& queues = field(summoner, "league_stats"); queues.is_array()) {
		for (const json& queue : queues) {
			const json& type = field(queue, "game_type");

			if (is_text(type, K_SOLO_QUEUE)) {
				stats.ranks[RankedQueue::SOLO] = queue_rank(queue);
			} else if (is_text(type, K_FLEX_QUEUE)) {
				stats.ranks[RankedQueue::FLEX] = queue_rank(queue);
			}
		}
	}

	return stats;
}

auto tft_page_url(RiotId t_riot_id, std::string_view t_region) -> std::string
{
	return std::format(K_TFT_PAGE_URL, lowercase(t_region), url_encoded(t_riot_id.game_name), url_encoded(t_riot_id.tag_line));
}

auto league_page_url(RiotId t_riot_id, std::string_view t_region) -> std::string
{
	return std::format(K_LEAGUE_PAGE_URL, lowercase(t_region), url_encoded(t_riot_id.game_name), url_encoded(t_riot_id.tag_line));
}

auto dpm_page_url(RiotId t_riot_id) -> std::string
{
	return std::format(K_DPM_PAGE_URL, url_encoded(t_riot_id.game_name), url_encoded(t_riot_id.tag_line));
}

auto read_tft_ranks(std::string_view t_page, AccountStats* t_stats) -> bool
{
	const json  profile = json::parse(embedded_object(t_page, K_PAGE_PROFILE_KEY), nullptr, false);
	const json& ranks   = field(profile, "ranks");
	if (!ranks.is_array()) return false;

	for (const json& rank : ranks) {
		const json& queue = field(rank, "queueType");

		if (is_text(queue, K_TFT_RANKED_QUEUE)) {
			t_stats->ranks[RankedQueue::TFT] = tft_rank(rank);
		} else if (is_text(queue, K_DOUBLE_UP_QUEUE)) {
			t_stats->ranks[RankedQueue::DOUBLE_UP] = tft_rank(rank);
		}
	}

	return true;
}

auto valorant_page_url(RiotId t_riot_id) -> std::string
{
	return std::format(K_VALORANT_PAGE_URL, url_encoded(t_riot_id.game_name), url_encoded(t_riot_id.tag_line));
}

auto valorant_card_url(std::string_view t_card_id) -> std::string
{
	return std::format(K_VALORANT_CARD_URL, t_card_id);
}

auto read_valorant_profile(std::string_view t_page) -> std::optional<ValorantStats>
{
	const json profile = json::parse(embedded_object(t_page, K_PAGE_PROFILE_KEY), nullptr, false);
	if (!field(profile, "puuid").is_string()) return std::nullopt;

	ValorantStats valorant{
		.rank  = valorant_rank(number_or_zero(field(profile, "competitiveTier"))),
		.level = static_cast<u32>(number_or_zero(field(profile, "level"))),
	};

	if (const json& card = field(profile, "playerCardId"); card.is_string()) {
		copy_to(card.get<std::string>(), valorant.card_id);
	}

	return valorant;
}

auto icon_id_from_url(std::string_view t_url) -> u32
{
	const usize name = t_url.rfind(K_ICON_NAME_PREFIX);
	if (name == std::string_view::npos) return 0;

	const std::string_view digits = t_url.substr(name + K_ICON_NAME_PREFIX.size());
	u32                    icon   = 0;
	const auto [end, error]       = std::from_chars(digits.data(), digits.data() + digits.size(), icon);

	return error == std::errc{} && end != digits.data() ? icon : 0;
}

}
