#include <ranges>

#include "gfx/draw_list.h"
#include "test.h"

namespace {
constexpr u32   K_SMALL_VERTEX_CAPACITY = 4;
constexpr u32   K_SMALL_INDEX_CAPACITY  = 6;
constexpr u32   K_MANY_RECTS            = 1000;
constexpr Color K_WHITE{255, 255, 255, 255};
}

TEST_CASE("a draw list grows to hold any number of shapes and commands")
{
	DrawList draw_list;
	draw_list.init(K_SMALL_VERTEX_CAPACITY, K_SMALL_INDEX_CAPACITY);

	for (const u32 i : std::views::iota(0u, K_MANY_RECTS)) {
		const Rect rect{static_cast<float>(i), 0.0f, 1.0f, 1.0f};

		draw_list.push_clip(rect);
		draw_list.add_rect(rect, K_WHITE);
		draw_list.pop_clip();
	}

	draw_list.finish();

	CHECK(draw_list.commands().size() == K_MANY_RECTS);
	CHECK(draw_list.vertices().size() == K_MANY_RECTS * 4);
	CHECK(draw_list.indices().size() == K_MANY_RECTS * 6);
	CHECK(draw_list.commands().back().index_offset == (K_MANY_RECTS - 1) * 6);
}

TEST_CASE("clearing a draw list starts the next frame empty")
{
	DrawList draw_list;
	draw_list.init(K_SMALL_VERTEX_CAPACITY, K_SMALL_INDEX_CAPACITY);

	draw_list.add_rect(Rect{0.0f, 0.0f, 1.0f, 1.0f}, K_WHITE);
	draw_list.finish();
	draw_list.clear();

	CHECK(draw_list.commands().empty());
	CHECK(draw_list.vertices().empty());
	CHECK(draw_list.indices().empty());
}
