#include "ui/library_screen.h"

#include <algorithm>
#include <cmath>
#include <ranges>
#include <utility>

#include "core/animation.h"
#include "core/profiler.h"
#include "core/settings.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "gfx/font.h"
#include "ui/controls.h"
#include "ui/text.h"
#include "ui/theme.h"
#include "ui/window_layout.h"

namespace {
constexpr float K_RAIL_PADDING_TOP      = 10.0f;
constexpr float K_RAIL_PADDING_BOTTOM   = 12.0f;
constexpr float K_TILE_SIZE             = 40.0f;
constexpr float K_TILE_GAP              = 4.0f;
constexpr float K_TILE_PITCH            = K_TILE_SIZE + K_TILE_GAP;
constexpr float K_TILE_RADIUS           = 6.0f;
constexpr float K_ICON_SIZE             = 24.0f;
constexpr float K_ICON_RADIUS           = 3.0f;
constexpr float K_IDLE_OPACITY          = 0.62f;
constexpr float K_HOVER_FILL_OPACITY    = 0.04f;
constexpr float K_CHOSEN_FILL_OPACITY   = 0.08f;
constexpr float K_MARKER_WIDTH          = 3.0f;
constexpr float K_MARKER_HEIGHT         = 18.0f;
constexpr float K_HOVER_RATE            = 20.0f;
constexpr float K_SELECTION_EASE_RATE   = 12.0f;
constexpr float K_SCROLLBAR_MARGIN      = 2.0f;
constexpr float K_SCROLLBAR_INSET       = 8.0f;
constexpr float K_MENU_GAP              = 6.0f;
constexpr float K_LIFT_EASE_RATE        = 16.0f;
constexpr float K_LIFT_GROWTH           = 0.06f;
constexpr float K_HINT_EASE_RATE        = 14.0f;
constexpr float K_REORDER_STIFFNESS     = 420.0f;
constexpr float K_REORDER_DAMPING_RATIO = 0.86f;
constexpr float K_REORDER_SCROLL_ZONE   = 48.0f;
constexpr float K_REORDER_SCROLL_SPEED  = 720.0f;
constexpr float K_LONG_PRESS_SECONDS    = 0.5f;
constexpr float K_LONG_PRESS_SLOP       = 6.0f;
constexpr float K_DRAG_DELAY_SECONDS    = 0.18f;
constexpr float K_PRESS_DELAY_SECONDS   = 0.08f;
constexpr float K_PRESS_LIFT            = 0.8f;
constexpr u8    K_PLACEHOLDER_ALPHA     = 34;
constexpr float K_HINT_PADDING_X        = 14.0f;
constexpr float K_HINT_PADDING_Y        = 7.0f;
constexpr float K_HINT_MARGIN           = 14.0f;
constexpr float K_HINT_RISE             = 8.0f;
constexpr float K_HINT_DOT_SIZE         = 3.0f;
constexpr float K_HINT_DOT_GAP          = 9.0f;
constexpr Color K_COLOR_IMAGE{255, 255, 255, 255};
constexpr float K_TOOL_ICON_SIZE = 18.0f;
constexpr float K_HALF_COVERED   = 0.5f;

constexpr std::string_view K_MENU_TIP     = "Menu";
constexpr std::string_view K_SETTINGS_TIP = "Settings";
constexpr std::string_view K_LOCK_TIP     = "Lock now";
constexpr std::string_view K_HINT_PLACE   = "Release to place";
constexpr std::string_view K_HINT_CANCEL  = "Esc to cancel";

auto marker_radii() -> CornerRadii
{
	return rounded(0.0f, K_MARKER_WIDTH * 0.5f, K_MARKER_WIDTH * 0.5f, 0.0f);
}

auto draw_game_icon(DrawList* t_draw_list, Rect t_icon, const Game& t_game, u8 t_alpha) -> void
{
	const Texture* art = t_game.icon != nullptr ? t_game.icon : t_game.banner;
	if (art == nullptr) return;

	const UvRect crop = cover_uv(t_icon.w / t_icon.h, art->aspect());
	t_draw_list->add_image(t_icon, art, faded(K_COLOR_IMAGE, t_alpha), rounded(K_ICON_RADIUS), crop);
}
}

LibraryScreen::LibraryScreen(Library* t_library, const Settings* t_settings, const Fonts* t_fonts, const Assets* t_assets, Toasts* t_toasts, LoginSession* t_session, CommandQueue* t_commands)
	: m_library_view(t_library, t_settings, t_fonts, t_assets, t_toasts, t_session, t_commands)
	, m_library(t_library)
	, m_settings(t_settings)
	, m_fonts(t_fonts)
	, m_assets(t_assets)
	, m_commands(t_commands)
{
	for (const u32 i : std::views::iota(0u, K_MAX_GAMES)) {
		m_order[i]   = static_cast<u8>(i);
		m_slot_of[i] = static_cast<u8>(i);
	}
}

auto LibraryScreen::restore(u32 t_selected_game) -> void
{
	const u32 game   = m_library->game_count > 0 ? std::min(t_selected_game, m_library->game_count - 1) : 0;
	m_selection_slot = clamp_slot(m_library->game_count > 0 ? static_cast<float>(m_slot_of[game]) : 0.0f);
	m_selection      = m_selection_slot;
}

auto LibraryScreen::set_order(std::span<const u8> t_order) -> void
{
	bool used[K_MAX_GAMES]{};
	u32  count = 0;

	for (const u8 game : t_order) {
		if (game >= m_library->game_count || used[game]) continue;

		used[game]     = true;
		m_order[count] = game;
		count += 1;
	}

	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		if (used[game]) continue;

		m_order[count] = static_cast<u8>(game);
		count += 1;
	}

	for (const u32 slot : std::views::iota(0u, count)) {
		m_slot_of[m_order[slot]] = static_cast<u8>(slot);
	}
}

auto LibraryScreen::selected_game() const -> u32
{
	if (m_library->game_count == 0) return 0;

	return m_order[static_cast<u32>(clamp_slot(std::round(m_selection_slot)))];
}

auto LibraryScreen::clamp_slot(float t_slot) const -> float
{
	return m_library->game_count == 0 ? 0.0f : std::clamp(t_slot, 0.0f, static_cast<float>(m_library->game_count - 1));
}

auto LibraryScreen::rail_column() const -> Rect
{
	return Rect{m_bounds.x, m_bounds.y, std::min(K_GAME_RAIL_WIDTH, m_bounds.w), m_bounds.h};
}

auto LibraryScreen::rail_mark() const -> Rect
{
	const Rect column = rail_column();

	return Rect{snapped_to_pixel(column.center().x - K_RAIL_MARK_SIZE * 0.5f), column.y + m_rail_top + K_RAIL_MARK_TOP, K_RAIL_MARK_SIZE, K_RAIL_MARK_SIZE};
}

auto LibraryScreen::rail_menu_rect() const -> Rect
{
	const Rect  column = rail_column();
	const float x      = snapped_to_pixel(column.center().x - K_TILE_SIZE * 0.5f);
	const float y      = snapped_to_pixel(rail_mark().center().y - K_TILE_SIZE * 0.5f);

	return Rect{x, y, K_TILE_SIZE, K_TILE_SIZE};
}

auto LibraryScreen::is_over_rail_menu(Vec2 t_point) const -> bool
{
	return m_visible && rail_menu_rect().contains(t_point);
}

auto LibraryScreen::rail_games_area() const -> Rect
{
	const Rect  column = rail_column();
	const float top    = m_library_view.toolbar_top(library_pane().y) - K_RAIL_PADDING_TOP;
	const float bottom = rail_tool_rect(RailTool::SETTINGS).y - K_RAIL_PADDING_BOTTOM;

	return Rect{column.x, top, column.w, std::max(0.0f, bottom - top)};
}

auto LibraryScreen::shows_tool(RailTool t_tool) const -> bool
{
	return t_tool != RailTool::LOCK || m_settings->master_password_enabled;
}

auto LibraryScreen::rail_tool_rect(RailTool t_tool) const -> Rect
{
	u32 below = 0;
	for (const RailTool tool : each<RailTool>()) {
		if (enum_index(tool) > enum_index(t_tool) && shows_tool(tool)) {
			below += 1;
		}
	}

	const Rect  column = rail_column();
	const float x      = snapped_to_pixel(column.center().x - K_TILE_SIZE * 0.5f);
	const float bottom = column.bottom() - K_RAIL_PADDING_BOTTOM - static_cast<float>(below) * K_TILE_PITCH;

	return Rect{x, bottom - K_TILE_SIZE, K_TILE_SIZE, K_TILE_SIZE};
}

auto LibraryScreen::tool_at(Vec2 t_point) const -> std::optional<RailTool>
{
	if (!m_visible) return std::nullopt;

	for (const RailTool tool : each<RailTool>()) {
		if (shows_tool(tool) && rail_tool_rect(tool).contains(t_point)) return tool;
	}

	return std::nullopt;
}

auto LibraryScreen::is_covered() const -> bool
{
	return m_cover > K_HALF_COVERED;
}

auto LibraryScreen::library_pane() const -> Rect
{
	const Rect  column = rail_column();
	const float top    = m_bounds.y + std::max(m_rail_top, K_FLOATING_BAR_HEIGHT);

	return Rect{column.right(), top, std::max(0.0f, m_bounds.right() - column.right()), std::max(0.0f, m_bounds.bottom() - top)};
}

auto LibraryScreen::rail_slot(float t_position) const -> Rect
{
	const Rect  area = rail_games_area();
	const float x    = snapped_to_pixel(area.center().x - K_TILE_SIZE * 0.5f);
	const float y    = area.y + K_RAIL_PADDING_TOP + t_position * K_TILE_PITCH - m_rail_scroll.offset();

	return Rect{x, y, K_TILE_SIZE, K_TILE_SIZE};
}

auto LibraryScreen::rail_icon(Rect t_tile) const -> Rect
{
	const Vec2 center = t_tile.center();

	return Rect{snapped_to_pixel(center.x - K_ICON_SIZE * 0.5f), snapped_to_pixel(center.y - K_ICON_SIZE * 0.5f), K_ICON_SIZE, K_ICON_SIZE};
}

auto LibraryScreen::rail_marker(Rect t_tile) const -> Rect
{
	return Rect{rail_column().x, snapped_to_pixel(t_tile.center().y - K_MARKER_HEIGHT * 0.5f), K_MARKER_WIDTH, K_MARKER_HEIGHT};
}

auto LibraryScreen::rail_content_height() const -> float
{
	if (m_library->game_count == 0) return 0.0f;

	return K_RAIL_PADDING_TOP * 2.0f + m_library->game_count * K_TILE_PITCH - K_TILE_GAP;
}

auto LibraryScreen::rail_scroll_geometry() const -> ScrollGeometry
{
	const Rect area = rail_games_area();
	const Rect track{area.right() - K_SCROLLBAR_WIDTH - K_SCROLLBAR_MARGIN, area.y + K_SCROLLBAR_INSET, K_SCROLLBAR_WIDTH, area.h - K_SCROLLBAR_INSET * 2.0f};

	return ScrollGeometry{track, rail_content_height(), area.h};
}

auto LibraryScreen::shown_tile(u32 t_game) const -> Rect
{
	if (m_reorder.active && t_game == m_reorder.game) return dragged_tile();

	return rail_slot(static_cast<float>(m_slot_of[t_game])).moved(Vec2{0.0f, m_tile_offset[t_game]});
}

auto LibraryScreen::dragged_tile() const -> Rect
{
	const Rect slot = rail_slot(static_cast<float>(m_slot_of[*m_reorder.game]));

	return Rect{m_mouse.x - m_reorder.grab.x * slot.w, m_mouse.y - m_reorder.grab.y * slot.h, slot.w, slot.h};
}

auto LibraryScreen::game_at(Vec2 t_point) const -> std::optional<u32>
{
	if (!rail_games_area().contains(t_point)) return std::nullopt;

	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		if (shown_tile(game).contains(t_point)) return game;
	}

	return std::nullopt;
}

auto LibraryScreen::select_game(u32 t_game) -> void
{
	m_selection_slot = static_cast<float>(m_slot_of[t_game]);
}

auto LibraryScreen::move_selection(i32 t_delta) -> void
{
	if (m_library->game_count == 0) return;

	const i32  last = static_cast<i32>(m_library->game_count) - 1;
	const i32  slot = std::clamp(static_cast<i32>(m_slot_of[selected_game()]) + t_delta, 0, last);
	const Rect tile = rail_slot(static_cast<float>(slot));
	const Rect area = rail_games_area();

	m_selection_slot = static_cast<float>(slot);
	m_rail_scroll.reveal(tile.y, tile.bottom(), area.y, area.bottom(), rail_scroll_geometry());
}

auto LibraryScreen::drop_lost_press() -> void
{
	m_long_press.game.reset();
	m_library_view.cancel_press();

	if (m_reorder.active) {
		end_reorder(false);
	}
}

auto LibraryScreen::begin_reorder(u32 t_game, Vec2 t_point) -> void
{
	const Rect tile = shown_tile(t_game);

	m_rail_scroll.on_pointer_up();
	m_long_press.game.reset();

	m_reorder.active = true;
	m_reorder.lifted = true;
	m_reorder.game   = t_game;
	m_reorder.grab   = Vec2{std::clamp((t_point.x - tile.x) / tile.w, 0.0f, 1.0f), std::clamp((t_point.y - tile.y) / tile.h, 0.0f, 1.0f)};
	std::copy(std::begin(m_order), std::end(m_order), std::begin(m_reorder.start_order));

	m_tile_offset[t_game]   = 0.0f;
	m_tile_velocity[t_game] = 0.0f;
}

auto LibraryScreen::end_reorder(bool t_cancel) -> void
{
	if (!m_reorder.active) return;

	const u32 game     = *m_reorder.game;
	const u32 selected = selected_game();

	float tops[K_MAX_GAMES];
	capture_tops(tops);
	m_reorder.active = false;

	if (t_cancel) {
		set_order({m_reorder.start_order, m_library->game_count});
	}

	m_selection_slot = static_cast<float>(m_slot_of[selected]);
	restore_tops(tops);
	m_tile_velocity[game] = 0.0f;

	if (!std::equal(m_order, m_order + m_library->game_count, m_reorder.start_order)) {
		m_commands->push(Command{.type = CommandType::SAVE_CHANGES});
	}
}

auto LibraryScreen::move_to_slot(u32 t_game, u32 t_slot) -> void
{
	const u32 selected = selected_game();

	float tops[K_MAX_GAMES];
	capture_tops(tops);

	u8 order[K_MAX_GAMES];
	std::copy(std::begin(m_order), std::end(m_order), std::begin(order));

	const u32 from = m_slot_of[t_game];
	if (from < t_slot) {
		std::rotate(order + from, order + from + 1, order + t_slot + 1);
	} else {
		std::rotate(order + t_slot, order + from, order + from + 1);
	}

	set_order({order, m_library->game_count});
	restore_tops(tops);

	m_selection_slot = static_cast<float>(m_slot_of[selected]);
}

auto LibraryScreen::capture_tops(float (&t_tops)[K_MAX_GAMES]) const -> void
{
	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		t_tops[game] = shown_tile(game).y;
	}
}

auto LibraryScreen::restore_tops(const float (&t_tops)[K_MAX_GAMES]) -> void
{
	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		m_tile_offset[game] = t_tops[game] - rail_slot(static_cast<float>(m_slot_of[game])).y;
	}
}

auto LibraryScreen::retarget_reorder() -> void
{
	const u32   game   = *m_reorder.game;
	const float center = dragged_tile().center().y;

	u32   best          = m_slot_of[game];
	float best_distance = -1.0f;

	for (const u32 slot : std::views::iota(0u, m_library->game_count)) {
		const float distance = std::fabs(rail_slot(static_cast<float>(slot)).center().y - center);

		if (best_distance < 0.0f || distance < best_distance) {
			best          = slot;
			best_distance = distance;
		}
	}

	if (best != m_slot_of[game]) {
		move_to_slot(game, best);
	}
}

auto LibraryScreen::update_reorder(float t_delta_seconds) -> void
{
	if (m_long_press.game || m_reorder.active) {
		animation::request_frame();
	}

	if (m_long_press.game) {
		m_long_press.seconds += t_delta_seconds;

		const float charge = std::clamp((m_long_press.seconds - K_PRESS_DELAY_SECONDS) / (K_LONG_PRESS_SECONDS - K_PRESS_DELAY_SECONDS), 0.0f, 1.0f);
		m_lift             = K_PRESS_LIFT * charge * charge;

		if (m_long_press.seconds >= K_LONG_PRESS_SECONDS) {
			begin_reorder(*m_long_press.game, m_mouse);
		}
	}

	const bool active   = m_reorder.active;
	const bool pressing = m_long_press.game.has_value();

	if (!pressing) {
		m_lift = animation::ease_toward(m_lift, active ? 1.0f : 0.0f, K_LIFT_EASE_RATE, t_delta_seconds);
	}

	m_reorder_hint = animation::ease_toward(m_reorder_hint, active ? 1.0f : 0.0f, K_HINT_EASE_RATE, t_delta_seconds);

	if (active) {
		const Rect  area  = rail_games_area();
		const float above = area.y + K_REORDER_SCROLL_ZONE - m_mouse.y;
		const float below = m_mouse.y - (area.bottom() - K_REORDER_SCROLL_ZONE);

		if (above > 0.0f) {
			m_rail_scroll.scroll_by(-K_REORDER_SCROLL_SPEED * std::min(above / K_REORDER_SCROLL_ZONE, 1.0f) * t_delta_seconds, rail_scroll_geometry());
		} else if (below > 0.0f) {
			m_rail_scroll.scroll_by(K_REORDER_SCROLL_SPEED * std::min(below / K_REORDER_SCROLL_ZONE, 1.0f) * t_delta_seconds, rail_scroll_geometry());
		}

		retarget_reorder();
	}

	bool settled = true;

	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		m_tile_offset[game] = animation::spring_toward(m_tile_offset[game], &m_tile_velocity[game], 0.0f, K_REORDER_STIFFNESS, K_REORDER_DAMPING_RATIO, t_delta_seconds, animation::K_SETTLED_PIXELS);
		settled             = settled && m_tile_offset[game] == 0.0f;
	}

	if (!active && !pressing && m_reorder.game && settled && m_lift == 0.0f) {
		m_reorder.game.reset();
		m_reorder.lifted = false;
	}
}

auto LibraryScreen::on_pointer_down(Vec2 t_point) -> bool
{
	if (m_reorder.active) return true;

	if (is_over_rail_menu(t_point)) {
		m_menu_pressed = true;
		return true;
	}

	if (const std::optional<RailTool> tool = tool_at(t_point)) {
		m_tool_pressed = tool;
		return true;
	}

	if (library_pane().contains(t_point)) {
		m_library_view.on_pointer_down(t_point);
		return true;
	}

	m_library_view.unfocus();

	if (m_rail_scroll.on_pointer_down(t_point, rail_scroll_geometry())) return true;

	const std::optional<u32> pressed = game_at(t_point);
	if (!pressed) return false;

	m_long_press     = LongPress{pressed, t_point, 0.0f};
	m_reorder.game   = pressed;
	m_reorder.lifted = false;

	return true;
}

auto LibraryScreen::on_pointer_move(Vec2 t_point) -> bool
{
	if (m_reorder.active) return true;
	if (m_library_view.on_pointer_move(t_point)) return true;

	if (m_long_press.game) {
		const float dx = t_point.x - m_long_press.origin.x;
		const float dy = t_point.y - m_long_press.origin.y;

		if (dx * dx + dy * dy > K_LONG_PRESS_SLOP * K_LONG_PRESS_SLOP) {
			if (m_long_press.seconds >= K_DRAG_DELAY_SECONDS) {
				begin_reorder(*m_long_press.game, m_long_press.origin);
				return true;
			}

			m_long_press.game.reset();
		}
	}

	m_rail_scroll.on_pointer_move(t_point.y, rail_scroll_geometry());

	return m_rail_scroll.m_dragging;
}

auto LibraryScreen::on_pointer_up(Vec2 t_point) -> bool
{
	m_long_press.game.reset();

	if (std::exchange(m_release_ignored, false)) return true;

	if (std::exchange(m_menu_pressed, false)) {
		if (is_over_rail_menu(t_point)) {
			const Rect menu = rail_menu_rect();
			m_commands->push(Command{.type = CommandType::TOGGLE_APP_MENU, .anchor = Vec2{rail_column().right() + K_MENU_GAP, menu.y}});
		}

		return true;
	}

	if (const std::optional<RailTool> pressed = std::exchange(m_tool_pressed, std::nullopt)) {
		if (tool_at(t_point) == pressed) {
			const CommandType settings = is_covered() ? CommandType::CLOSE_SETTINGS : CommandType::OPEN_SETTINGS;
			m_commands->push(Command{.type = *pressed == RailTool::SETTINGS ? settings : CommandType::LOCK_VAULT});
		}

		return true;
	}

	if (m_reorder.active) {
		end_reorder(false);
		return true;
	}

	if (m_library_view.on_pointer_up(t_point)) return true;

	if (m_rail_scroll.m_dragging) {
		m_rail_scroll.on_pointer_up();
		return true;
	}

	if (const std::optional<u32> game = game_at(t_point)) {
		select_game(*game);

		if (m_cover > 0.0f) {
			m_commands->push(Command{.type = CommandType::CLOSE_SETTINGS});
		}
	}

	return true;
}

auto LibraryScreen::on_right_click(Vec2 t_point) -> bool
{
	if (!library_pane().contains(t_point)) return false;

	m_library_view.on_right_click(t_point);

	return true;
}

auto LibraryScreen::on_char(u32 t_character) -> bool
{
	return m_library_view.on_char(t_character);
}

auto LibraryScreen::on_scroll(Vec2 t_point, float t_wheel_delta) -> bool
{
	if (m_reorder.active) return true;

	if (library_pane().contains(t_point)) {
		m_library_view.on_scroll(t_wheel_delta);
	} else {
		m_rail_scroll.on_scroll(t_wheel_delta, rail_scroll_geometry());
	}

	return true;
}

auto LibraryScreen::on_key_down(os::Key t_key) -> bool
{
	if (m_reorder.active) {
		if (t_key == os::Key::ESCAPE) {
			end_reorder(true);
			m_release_ignored = true;
		}

		return true;
	}

	if (m_library_view.on_key_down(t_key)) return true;

	if (t_key == os::Key::UP) {
		move_selection(-1);
		return true;
	}

	if (t_key == os::Key::DOWN) {
		move_selection(1);
		return true;
	}

	return false;
}

auto LibraryScreen::cursor() const -> CursorKind
{
	if (m_reorder.active) return CursorKind::MOVE;
	if (m_rail_scroll.m_dragging) return CursorKind::DRAG;
	if (is_over_rail_menu(m_mouse) || tool_at(m_mouse)) return CursorKind::HAND;
	if (library_pane().contains(m_mouse)) return m_library_view.cursor();

	if (game_at(m_mouse)) return CursorKind::HAND;

	return m_rail_scroll.is_over_track(m_mouse, rail_scroll_geometry()) ? CursorKind::HAND : CursorKind::ARROW;
}

auto LibraryScreen::update(float t_delta_seconds) -> void
{
	if (!os::is_primary_button_down()) {
		drop_lost_press();
	}

	m_selection = animation::ease_toward(m_selection, m_selection_slot, K_SELECTION_EASE_RATE, t_delta_seconds, animation::K_SETTLED_PIXELS / K_TILE_PITCH);
	m_rail_scroll.update(t_delta_seconds);

	update_reorder(t_delta_seconds);

	const bool               settled = !m_reorder.active;
	const std::optional<u32> hovered = settled ? game_at(m_mouse) : std::nullopt;
	const bool               on_menu = settled && is_over_rail_menu(m_mouse);

	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		const bool lit     = game == hovered || (m_reorder.active && game == m_reorder.game);
		m_tile_hover[game] = animation::ease_toward(m_tile_hover[game], lit ? 1.0f : 0.0f, K_HOVER_RATE, t_delta_seconds);
	}

	m_menu_hover = animation::ease_toward(m_menu_hover, on_menu ? 1.0f : 0.0f, K_HOVER_RATE, t_delta_seconds);

	const std::optional<RailTool> on_tool = settled ? tool_at(m_mouse) : std::nullopt;

	for (const RailTool tool : each<RailTool>()) {
		m_tool_hover[tool] = animation::ease_toward(m_tool_hover[tool], tool == on_tool ? 1.0f : 0.0f, K_HOVER_RATE, t_delta_seconds);
	}

	if (on_tool) {
		m_rail_tooltip.request(*on_tool == RailTool::SETTINGS ? K_SETTINGS_TIP : K_LOCK_TIP, rail_tool_rect(*on_tool), TooltipSide::RIGHT);
	}

	if (hovered) {
		m_rail_tooltip.request(m_library->games[*hovered].title, shown_tile(*hovered), TooltipSide::RIGHT);
	}

	if (on_menu) {
		m_rail_tooltip.request(K_MENU_TIP, rail_menu_rect(), TooltipSide::RIGHT);
	}

	m_rail_tooltip.update(t_delta_seconds);

	m_library_view.m_bounds     = library_pane();
	m_library_view.m_art_bounds = m_bounds;
	m_library_view.m_mouse      = settled && m_cover == 0.0f ? m_mouse : Vec2{-1.0f, -1.0f};
	m_library_view.show_game(selected_game());
	m_library_view.set_arrangement(m_settings->account_arrangement);
	m_library_view.update(t_delta_seconds);
}

auto LibraryScreen::draw_rail_menu(DrawList* t_draw_list) const -> void
{
	const float fill = K_HOVER_FILL_OPACITY * m_menu_hover;

	if (fill > 0.0f) {
		t_draw_list->add_rounded_rect(rail_menu_rect(), rounded(K_TILE_RADIUS), with_alpha(g_theme.text, to_alpha(fill)));
	}

	t_draw_list->add_image(rail_mark(), m_assets->texture(Asset::ICON_APP), m_settings->accent);
}

auto LibraryScreen::draw_rail_tools(DrawList* t_draw_list) const -> void
{
	for (const RailTool tool : each<RailTool>()) {
		if (!shows_tool(tool)) continue;

		const Rect  tile   = rail_tool_rect(tool);
		const float chosen = tool == RailTool::SETTINGS ? m_cover : 0.0f;
		const float hover  = m_tool_hover[tool] * (1.0f - chosen);
		const float fill   = K_HOVER_FILL_OPACITY * hover + K_CHOSEN_FILL_OPACITY * chosen;
		const Rect  icon   = tile.centered(K_TOOL_ICON_SIZE, K_TOOL_ICON_SIZE);
		const Asset asset  = tool == RailTool::SETTINGS ? Asset::ICON_SETTINGS : Asset::ICON_LOCK;

		if (fill > 0.0f) {
			t_draw_list->add_rounded_rect(tile, rounded(K_TILE_RADIUS), with_alpha(g_theme.text, to_alpha(fill)));
		}

		if (chosen > 0.0f) {
			t_draw_list->add_rounded_rect(rail_marker(tile), marker_radii(), faded(m_settings->accent, to_alpha(chosen)));
		}

		t_draw_list->add_image(Rect{snapped_to_pixel(icon.x), snapped_to_pixel(icon.y), icon.w, icon.h}, m_assets->texture(asset), mix(g_theme.text_dim, g_theme.text, std::max(hover, chosen)));
	}
}

auto LibraryScreen::draw_game_tile(DrawList* t_draw_list, Rect t_tile, u32 t_game) const -> void
{
	const float chosen = t_game == selected_game() ? 1.0f - m_cover : 0.0f;
	const float hover  = m_tile_hover[t_game] * (1.0f - chosen);
	const float lit    = std::max(chosen, hover);

	if (hover > 0.0f) {
		t_draw_list->add_rounded_rect(t_tile, rounded(K_TILE_RADIUS), with_alpha(g_theme.text, to_alpha(K_HOVER_FILL_OPACITY * hover)));
	}

	draw_game_icon(t_draw_list, rail_icon(t_tile), m_library->games[t_game], to_alpha(K_IDLE_OPACITY + (1.0f - K_IDLE_OPACITY) * lit));
}

auto LibraryScreen::draw_rail(DrawList* t_draw_list) const -> void
{
	const Rect column = rail_column();
	const Rect edge{column.right() - 1.0f, column.y, 1.0f, column.h};
	const Rect area = rail_games_area();

	controls::draw_glass(t_draw_list, column, CornerRadii{}, controls::GlassSurface::PANEL, 255, false);
	t_draw_list->add_rect(edge, g_theme.separator);
	draw_rail_menu(t_draw_list);
	draw_rail_tools(t_draw_list);

	if (m_library->game_count == 0) return;

	const Rect  selection = rail_slot(m_selection);
	const float chosen    = 1.0f - m_cover;

	t_draw_list->push_clip(area);

	if (chosen > 0.0f) {
		t_draw_list->add_rounded_rect(selection, rounded(K_TILE_RADIUS), with_alpha(g_theme.text, to_alpha(K_CHOSEN_FILL_OPACITY * chosen)));
		t_draw_list->add_rounded_rect(rail_marker(selection), marker_radii(), faded(m_settings->accent, to_alpha(chosen)));
	}

	for (const u32 game : std::views::iota(0u, m_library->game_count)) {
		if (game == m_reorder.game) continue;

		const Rect tile = shown_tile(game);
		if (!tile.overlaps_vertically(area)) continue;

		draw_game_tile(t_draw_list, tile, game);
	}

	if (!m_reorder.lifted) {
		draw_raised(t_draw_list);
	}

	t_draw_list->pop_clip();

	const ScrollGeometry geometry = rail_scroll_geometry();
	m_rail_scroll.draw_edge_fade(t_draw_list, area, geometry, g_theme.window);
	m_rail_scroll.draw(t_draw_list, geometry, m_mouse, 255);
}

auto LibraryScreen::draw_raised(DrawList* t_draw_list) const -> void
{
	if (!m_reorder.game) return;

	const u32 game = *m_reorder.game;

	if (m_reorder.active) {
		t_draw_list->add_rounded_rect(rail_slot(static_cast<float>(m_slot_of[game])), rounded(K_TILE_RADIUS), with_alpha(m_settings->accent, K_PLACEHOLDER_ALPHA));
	}

	const Rect lifted = shown_tile(game).scaled_from_center(1.0f + K_LIFT_GROWTH * m_lift);

	controls::draw_panel_shadow(t_draw_list, lifted, K_TILE_RADIUS, m_lift);
	t_draw_list->add_rounded_rect(lifted, rounded(K_TILE_RADIUS), faded(g_theme.popup, to_alpha(std::min(m_lift, 1.0f))));
	draw_game_tile(t_draw_list, lifted, game);
}

auto LibraryScreen::draw_reorder_hint(DrawList* t_draw_list) const -> void
{
	if (m_reorder_hint <= 0.01f) return;

	const Font& font   = m_fonts->secondary;
	const float width  = text_width(font, K_HINT_PLACE) + K_HINT_DOT_GAP * 2.0f + K_HINT_DOT_SIZE + text_width(font, K_HINT_CANCEL) + K_HINT_PADDING_X * 2.0f;
	const float height = font.line_height() + K_HINT_PADDING_Y * 2.0f;
	const float rise   = (1.0f - m_reorder_hint) * K_HINT_RISE;
	const Rect  pill{snapped_to_pixel(m_bounds.center().x - width * 0.5f), snapped_to_pixel(m_bounds.bottom() - K_HINT_MARGIN - height + rise), width, height};
	const auto  alpha    = to_alpha(m_reorder_hint);
	const float baseline = font.centered_baseline(pill);

	controls::draw_popup_shadow(t_draw_list, pill, height * 0.5f, m_reorder_hint);
	controls::draw_glass(t_draw_list, pill, rounded(height * 0.5f), controls::GlassSurface::SOFT, alpha);

	const Vec2  place_baseline{pill.x + K_HINT_PADDING_X, baseline};
	const float dot_x = place_baseline.x + text_width(font, K_HINT_PLACE) + K_HINT_DOT_GAP;
	const Rect  dot{dot_x, pill.center().y - K_HINT_DOT_SIZE * 0.5f, K_HINT_DOT_SIZE, K_HINT_DOT_SIZE};
	const Vec2  cancel_baseline{dot.right() + K_HINT_DOT_GAP, baseline};

	draw_text(t_draw_list, font, place_baseline, K_HINT_PLACE, faded(g_theme.text, alpha));
	t_draw_list->add_rounded_rect(dot, rounded(K_HINT_DOT_SIZE * 0.5f), faded(g_theme.text_faint, alpha));
	draw_text(t_draw_list, font, cancel_baseline, K_HINT_CANCEL, faded(g_theme.text_dim, alpha));
}

auto LibraryScreen::draw(DrawList* t_draw_list) -> void
{
	PULSAR_PROFILE_SCOPE("LibraryScreen.Draw");

	const float shown = 1.0f - m_cover;

	if (shown > 0.0f) {
		m_library_view.draw_backdrop(t_draw_list, to_alpha(shown));
	}

	draw_rail(t_draw_list);

	if (shown > 0.0f) {
		m_library_view.draw(t_draw_list, to_alpha(shown));
	}

	m_rail_tooltip.draw(t_draw_list, m_fonts, m_bounds, 255);

	if (m_reorder.lifted) {
		draw_raised(t_draw_list);
	}

	draw_reorder_hint(t_draw_list);
}
