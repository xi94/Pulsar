#pragma once

#include <optional>
#include <span>
#include <string_view>

#include "ui/commands.h"
#include "ui/widget.h"

class Assets;
struct Fonts;

namespace os {
class Window;
}

class AppMenu : public Widget {
  public:
	AppMenu(const os::Window* t_window, const Fonts* t_fonts, const Assets* t_assets, CommandQueue* t_commands);

	auto open(bool t_unlocked, std::string_view t_update_status, std::optional<Vec2> t_anchor) -> void;
	auto close() -> void;

	auto update(float t_delta_seconds) -> void override;
	auto draw(DrawList* t_draw_list) -> void override;

	auto on_pointer_up(Vec2 t_point) -> bool override;

	[[nodiscard]] auto is_blocking() const -> bool override
	{
		return m_open_amount > 0.01f;
	}

	[[nodiscard]] auto cursor() const -> CursorKind override;

	bool m_open = false;

  private:
	static constexpr u32 K_MAX_ITEMS = 8;

	[[nodiscard]] auto items() const -> std::span<const u32>;
	[[nodiscard]] auto menu() const -> Rect;
	[[nodiscard]] auto is_enabled(u32 t_item) const -> bool;

	const os::Window* m_window;
	const Fonts*      m_fonts;
	const Assets*     m_assets;
	CommandQueue*     m_commands;

	bool                m_unlocked = false;
	std::string_view    m_update_status;
	std::optional<Vec2> m_anchor;
	float               m_open_amount = 0.0f;
	float               m_item_hover[K_MAX_ITEMS]{};
	u32                 m_items[K_MAX_ITEMS]{};
	u32                 m_item_count = 0;
};
