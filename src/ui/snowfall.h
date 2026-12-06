#pragma once

#include <memory>
#include <vector>

#include "core/types.h"

class DrawList;
class Renderer;
class Texture;

class Snowfall {
  public:
	Snowfall() = default;
	~Snowfall();

	Snowfall(const Snowfall&)                    = delete;
	auto operator=(const Snowfall&) -> Snowfall& = delete;

	auto create_texture(Renderer* t_renderer) -> void;
	auto update(float t_delta_seconds, Rect t_area, bool t_focused, float t_speed, float t_angle_degrees) -> void;
	auto clear() -> void;
	auto draw(DrawList* t_draw_list) const -> void;

  private:
	static constexpr u32 K_LAYER_COUNT = 3;

	struct Flake {
		float x;
		float y;
		float radius;
		float fall_speed;
		float sway;
		float frequency;
		float phase;
		float wobble_phase;
		float alpha;
	};

	[[nodiscard]] auto random() -> float;
	[[nodiscard]] auto spawn(u32 t_layer, Rect t_region) -> Flake;
	auto grow_field(Vec2 t_size) -> void;
	auto populate(Rect t_region) -> void;

	std::unique_ptr<Texture> m_soft_sprite;
	std::unique_ptr<Texture> m_blurred_sprite;
	std::vector<Flake>       m_flakes[K_LAYER_COUNT];
	Rect                     m_area{};
	Vec2                     m_field{};
	float                    m_time         = 0.0f;
	u32                      m_random_state = 0x9E3779B9u;
};
