#pragma once

#include <optional>
#include <span>

#include "core/enum_array.h"
#include "core/library.h"
#include "ui/commands.h"
#include "ui/library_view.h"
#include "ui/scrollable.h"
#include "ui/tooltip.h"
#include "ui/widget.h"

class Assets;
struct Fonts;
class LoginSession;
struct Settings;
class Toasts;

class LibraryScreen : public Widget {
  public:
	LibraryScreen(Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands);

	[[nodiscard]] auto selected_game() const -> u32;

	auto restore(u32 t_selected_game) -> void;
	auto set_order(std::span<const u8> t_order) -> void;

	[[nodiscard]] auto order() const -> std::span<const u8>
	{
		return {m_order, m_library->game_count};
	}

	[[nodiscard]] auto is_over_rail_menu(Vec2 t_point) const -> bool;
	[[nodiscard]] auto library_pane() const -> Rect;

	auto update(float t_delta_seconds) -> void override;
	auto draw(DrawList* t_draw_list) -> void override;

	auto on_pointer_down(Vec2 t_point) -> bool override;
	auto on_pointer_move(Vec2 t_point) -> bool override;
	auto on_pointer_up(Vec2 t_point) -> bool override;
	auto on_right_click(Vec2 t_point) -> bool override;
	auto on_scroll(Vec2 t_point, float t_wheel_delta) -> bool override;
	auto on_key_down(os::Key t_key) -> bool override;
	auto on_char(u32 t_character) -> bool override;

	[[nodiscard]] auto cursor() const -> CursorKind override;

	LibraryView m_library_view;
	Rect        m_bounds{};
	float       m_rail_top = 0.0f;
	float       m_cover    = 0.0f;

  private:
	enum class RailTool : u8 {
		SETTINGS,
		LOCK,
		COUNT,
	};

	struct Reorder {
		std::optional<u32> game;
		bool               active = false;
		bool               lifted = false;
		Vec2               grab{};
		u8                 start_order[K_MAX_GAMES]{};
	};

	struct LongPress {
		std::optional<u32> game;
		Vec2               origin{};
		float              seconds = 0.0f;
	};

	[[nodiscard]] auto rail_column() const -> Rect;
	[[nodiscard]] auto rail_mark() const -> Rect;
	[[nodiscard]] auto rail_menu_rect() const -> Rect;
	[[nodiscard]] auto rail_games_area() const -> Rect;
	[[nodiscard]] auto shows_tool(RailTool t_tool) const -> bool;
	[[nodiscard]] auto rail_tool_rect(RailTool t_tool) const -> Rect;
	[[nodiscard]] auto tool_at(Vec2 t_point) const -> std::optional<RailTool>;
	[[nodiscard]] auto is_covered() const -> bool;
	[[nodiscard]] auto rail_slot(float t_position) const -> Rect;
	[[nodiscard]] auto rail_icon(Rect t_tile) const -> Rect;
	[[nodiscard]] auto rail_marker(Rect t_tile) const -> Rect;
	[[nodiscard]] auto rail_content_height() const -> float;
	[[nodiscard]] auto rail_scroll_geometry() const -> ScrollGeometry;
	[[nodiscard]] auto shown_tile(u32 t_game) const -> Rect;
	[[nodiscard]] auto dragged_tile() const -> Rect;
	[[nodiscard]] auto game_at(Vec2 t_point) const -> std::optional<u32>;
	[[nodiscard]] auto clamp_slot(float t_slot) const -> float;

	auto select_game(u32 t_game) -> void;
	auto move_selection(i32 t_delta) -> void;

	auto drop_lost_press() -> void;
	auto begin_reorder(u32 t_game, Vec2 t_point) -> void;
	auto end_reorder(bool t_cancel) -> void;
	auto move_to_slot(u32 t_game, u32 t_slot) -> void;
	auto capture_tops(float (&t_tops)[K_MAX_GAMES]) const -> void;
	auto restore_tops(const float (&t_tops)[K_MAX_GAMES]) -> void;
	auto retarget_reorder() -> void;
	auto update_reorder(float t_delta_seconds) -> void;

	auto draw_rail(DrawList* t_draw_list) const -> void;
	auto draw_rail_menu(DrawList* t_draw_list) const -> void;
	auto draw_rail_tools(DrawList* t_draw_list) const -> void;
	auto draw_game_tile(DrawList* t_draw_list, Rect t_tile, u32 t_game) const -> void;
	auto draw_raised(DrawList* t_draw_list) const -> void;
	auto draw_reorder_hint(DrawList* t_draw_list) const -> void;

	const Library*  m_library;
	const Settings* m_settings;
	const Fonts*    m_fonts;
	const Assets*   m_assets;
	CommandQueue*   m_commands;

	float      m_selection      = 0.0f;
	float      m_selection_slot = 0.0f;
	Scrollable m_rail_scroll;
	Tooltip    m_rail_tooltip;

	float m_tile_hover[K_MAX_GAMES]{};
	float m_menu_hover   = 0.0f;
	bool  m_menu_pressed = false;

	EnumArray<RailTool, float> m_tool_hover{};
	std::optional<RailTool>    m_tool_pressed;

	u8        m_order[K_MAX_GAMES]{};
	u8        m_slot_of[K_MAX_GAMES]{};
	float     m_tile_offset[K_MAX_GAMES]{};
	float     m_tile_velocity[K_MAX_GAMES]{};
	Reorder   m_reorder;
	LongPress m_long_press;
	bool      m_release_ignored = false;
	float     m_lift            = 0.0f;
	float     m_reorder_hint    = 0.0f;
};
