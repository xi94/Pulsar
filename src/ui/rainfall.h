#pragma once

#include <memory>
#include <vector>

#include "core/types.h"

class DrawList;
class Renderer;
class Texture;

class Rainfall {
  public:
	Rainfall() = default;
	~Rainfall();

	Rainfall(const Rainfall&)                    = delete;
	auto operator=(const Rainfall&) -> Rainfall& = delete;

	auto create_texture(Renderer* t_renderer) -> void;
	auto update(float t_delta_seconds, Rect t_area, bool t_focused, float t_speed, float t_angle_degrees) -> void;
	auto clear() -> void;
	auto draw(DrawList* t_draw_list) const -> void;

  private:
	static constexpr u32 K_LAYER_COUNT = 3;

	struct Drop {
		float x;
		float y;
		float speed;
		float length;
		float alpha;
	};

	[[nodiscard]] auto random() -> float;
	[[nodiscard]] auto spawn(u32 t_layer, Rect t_region) -> Drop;
	auto grow_field(Vec2 t_size) -> void;
	auto populate(Rect t_region) -> void;

	std::unique_ptr<Texture> m_sprite;
	std::vector<Drop>        m_drops[K_LAYER_COUNT];
	Rect                     m_area{};
	Vec2                     m_field{};
	float                    m_time         = 0.0f;
	float                    m_slant        = 0.0f;
	float                    m_speed        = 1.0f;
	u32                      m_random_state = 0x2545F491u;
};
