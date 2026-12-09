#include <string_view>

#include "core/account_stats.h"
#include "core/opgg.h"
#include "core/regions.h"
#include "test.h"

namespace {
constexpr std::string_view K_RANKED_REPLY =
	R"reply({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: puuid,game_name,tagline,profile_image_url,level,league_stats\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner(\"XbXY-puuid\",\"Hide on bush\",\"KR1\",\"https:\/\/opgg-static.akamaized.net\/meta\/images\/profile_icons\/profileIcon6.jpg\",946,[LeagueStat(\"SOLORANKED\",TierInfo(\"DIAMOND\",1,75),448,371),LeagueStat(\"FLEXRANKED\",TierInfo(null,null,null),null,null),LeagueStat(\"ARENA\",TierInfo(null,null,null),null,null)])))"}]}})reply";

constexpr std::string_view K_APEX_REPLY =
	R"reply({"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"class LolGetSummonerProfile: data\nclass Data: summoner\nclass Summoner: puuid,game_name,tagline,profile_image_url,level,league_stats\nclass LeagueStat: game_type,tier_info,win,lose\nclass TierInfo: tier,division,lp\n\nLolGetSummonerProfile(Data(Summoner(\"p\",\"Apex\",\"EUW\",\"https:\/\/x\/profileIcon5367.jpg\",612,[LeagueStat(\"FLEXRANKED\",TierInfo(\"GRANDMASTER\",1,812),120,80)])))"}]}})reply";

constexpr std::string_view K_NOT_FOUND_REPLY = R"reply({"jsonrpc":"2.0","id":1,"error":{"code":-32600,"message":"Summoner not found"}})reply";
}

TEST_CASE("an OP.GG profile gives level, icon and both ranked queues")
{
	const auto stats = opgg::read_profile(K_RANKED_REPLY);
	REQUIRE(stats.has_value());

	const QueueRank& solo = stats->ranks[RankedQueue::SOLO];
	const QueueRank& flex = stats->ranks[RankedQueue::FLEX];

	CHECK(stats->level == 946);
	CHECK(stats->icon_id == 6);
	CHECK(std::string_view{stats->puuid} == "XbXY-puuid");
	CHECK(solo.tier == RankTier::DIAMOND);
	CHECK(solo.division == 1);
	CHECK(solo.lp == 75);
	CHECK(solo.wins == 448);
	CHECK(solo.losses == 371);
	CHECK(solo.win_rate_percent() == 55u);
	CHECK(flex.tier == RankTier::UNRANKED);
	CHECK(!flex.win_rate_percent().has_value());
}

TEST_CASE("apex tiers have no division and an unlisted queue stays unranked")
{
	const auto stats = opgg::read_profile(K_APEX_REPLY);
	REQUIRE(stats.has_value());

	CHECK(stats->ranks[RankedQueue::FLEX].tier == RankTier::GRANDMASTER);
	CHECK(stats->ranks[RankedQueue::FLEX].division == 0);
	CHECK(stats->ranks[RankedQueue::FLEX].lp == 812);
	CHECK(stats->ranks[RankedQueue::SOLO].tier == RankTier::UNRANKED);
}

TEST_CASE("OP.GG's answers that aren't a profile become problems")
{
	CHECK(opgg::read_profile(K_NOT_FOUND_REPLY).error() == opgg::ProfileProblem::NOT_FOUND);
	CHECK(opgg::read_profile(R"({"jsonrpc":"2.0","id":1,"error":{"code":-32000,"message":"Too many requests"}})").error() == opgg::ProfileProblem::REFUSED);
	CHECK(opgg::read_profile("<html>busy</html>").error() == opgg::ProfileProblem::UNREADABLE);
	CHECK(opgg::read_profile(R"({"result":{"content":[{"type":"text","text":"Summoner(\"unclosed"}]}})").error() == opgg::ProfileProblem::UNREADABLE);
}

TEST_CASE("a fetched account without an icon shows the default one")
{
	const AccountStats stats{.fetched_at = 1};

	CHECK(stats.was_fetched());
	CHECK(stats.shown_icon() == K_DEFAULT_PROFILE_ICON);
	CHECK(opgg::icon_id_from_url("https://x/profile_icons/profileIcon7094.jpg?image=q_auto") == 7094);
	CHECK(opgg::icon_id_from_url("https://x/nothing.jpg") == 0);
}

TEST_CASE("Riot IDs are read from Name#TAG")
{
	const auto plain = normalized_riot_id("  Side Note #Pijon ");
	REQUIRE(plain.has_value());
	CHECK(*plain == "Side Note#Pijon");

	const auto spaced = normalized_riot_id("fae#T \xE3\x81\xB8 T");
	REQUIRE(spaced.has_value());
	CHECK(*spaced == "fae#T \xE3\x81\xB8 T");

	CHECK(!normalized_riot_id("no tag here").has_value());
	CHECK(!normalized_riot_id("Name#").has_value());
	CHECK(!normalized_riot_id("#TAG").has_value());
	CHECK(!normalized_riot_id("Name#TOOLONG").has_value());
	CHECK(!normalized_riot_id("Seventeen chars!!#TAG").has_value());
}

TEST_CASE("the profile request names the tool, Riot ID and region")
{
	const std::string request = opgg::profile_request(RiotId{.game_name = "Side Note", .tag_line = "Pijon"}, "EUW");

	CHECK(request.contains(R"("name":"lol_get_summoner_profile")"));
	CHECK(request.contains(R"("game_name":"Side Note")"));
	CHECK(request.contains(R"("tag_line":"Pijon")"));
	CHECK(request.contains(R"("region":"EUW")"));
	CHECK(opgg::supports_region("EUW"));
	CHECK(!opgg::supports_region(""));
}

TEST_CASE("the merged Southeast Asia servers load as SEA")
{
	CHECK(opgg::supports_region("SEA"));
	CHECK(!opgg::supports_region("SG"));
	CHECK(current_region("SG") == "SEA");
	CHECK(current_region("PH") == "SEA");
	CHECK(current_region("TH") == "SEA");
	CHECK(current_region("VN") == "VN");
}

TEST_CASE("an OP.GG TFT page gives the current ranked and Double Up ranks")
{
	constexpr std::string_view page =
		R"page(<script>self.__next_f.push([1,"8c:[\"$\",\"$L91\",null,{\"data\":{\"status\":\"ready\",\"profile\":{\"region\":\"euw\",\"tagLine\":\"T へ T\",\"note\":\"a \\\"quoted\\\" {brace}\",\"ranks\":[{\"queueType\":\"RANKED_TFT\",\"tier\":\"PLATINUM\",\"division\":\"II\",\"points\":35,\"top4Count\":110,\"games\":200},{\"queueType\":\"RANKED_TFT_DOUBLE_UP\",\"tier\":\"MASTER\",\"division\":\"I\",\"points\":120,\"top4Count\":13,\"games\":17}],\"previousSeasons\":[]}}}]\n"])</script>)page";

	AccountStats stats;
	REQUIRE(opgg::read_tft_ranks(page, &stats));

	const QueueRank& ranked    = stats.ranks[RankedQueue::TFT];
	const QueueRank& double_up = stats.ranks[RankedQueue::DOUBLE_UP];

	CHECK(ranked.tier == RankTier::PLATINUM);
	CHECK(ranked.division == 2);
	CHECK(ranked.lp == 35);
	CHECK(ranked.win_rate_percent() == 55u);
	CHECK(double_up.tier == RankTier::MASTER);
	CHECK(double_up.division == 0);
	CHECK(!opgg::read_tft_ranks("<html>nothing</html>", &stats));
}

TEST_CASE("profile pages are linked with the Riot ID encoded")
{
	const RiotId riot_id{.game_name = "Side Note", .tag_line = "T \xE3\x81\xB8 T"};

	CHECK(opgg::league_page_url(riot_id, "EUW") == "https://op.gg/lol/summoners/euw/Side%20Note-T%20%E3%81%B8%20T");
	CHECK(opgg::tft_page_url(riot_id, "EUW") == "https://op.gg/tft/summoners/euw/Side%20Note-T%20%E3%81%B8%20T");
	CHECK(opgg::dpm_page_url(riot_id) == "https://dpm.lol/Side%20Note-T%20%E3%81%B8%20T");
	CHECK(opgg::valorant_page_url(riot_id) == "https://op.gg/valorant/profile/Side%20Note-T%20%E3%81%B8%20T");
}

TEST_CASE("an OP.GG Valorant page gives the competitive tier and division")
{
	const auto page_with_tier = [](std::string_view t_tier) {
		return std::string{R"page(<script>self.__next_f.push([1,"{\"profile\":{\"puuid\":\"abc\",\"gameName\":\"Side Note\",\"level\":196,\"playerCardId\":\"BDC68933-49E4-E183-7AC0-39AE82A29581\",\"competitiveTier\":)page"} + std::string{t_tier} + R"page(,\"tierHistories\":[{\"id\":1,\"tierId\":3}]}}"])</script>)page";
	};

	const std::optional<ValorantStats> gold = opgg::read_valorant_profile(page_with_tier("14"));
	REQUIRE(gold);
	CHECK(gold->rank.tier == RankTier::GOLD);
	CHECK(gold->rank.division == 3);
	CHECK(gold->level == 196);
	CHECK(std::string_view{gold->card_id} == "BDC68933-49E4-E183-7AC0-39AE82A29581");
	CHECK(opgg::valorant_card_url(gold->card_id) == "https://c-valorant-api.op.gg/Assets/PlayerCards/BDC68933-49E4-E183-7AC0-39AE82A29581_small.png");
	CHECK(valorant_card_key(gold->card_id) != K_DEFAULT_PROFILE_ICON);

	const std::optional<ValorantStats> iron = opgg::read_valorant_profile(page_with_tier("3"));
	REQUIRE(iron);
	CHECK(iron->rank.tier == RankTier::IRON);
	CHECK(iron->rank.division == 1);

	const std::optional<ValorantStats> immortal = opgg::read_valorant_profile(page_with_tier("26"));
	REQUIRE(immortal);
	CHECK(immortal->rank.tier == RankTier::IMMORTAL);
	CHECK(immortal->rank.division == 3);

	const std::optional<ValorantStats> radiant = opgg::read_valorant_profile(page_with_tier("27"));
	REQUIRE(radiant);
	CHECK(radiant->rank.tier == RankTier::RADIANT);
	CHECK(radiant->rank.division == 0);

	const std::optional<ValorantStats> unranked = opgg::read_valorant_profile(page_with_tier("0"));
	REQUIRE(unranked);
	CHECK(unranked->rank.tier == RankTier::UNRANKED);

	CHECK(!opgg::read_valorant_profile(R"page(<script>{\"rankTiers\":[]}</script>)page"));
}
