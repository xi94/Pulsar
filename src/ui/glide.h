#pragma once

#include "core/types.h"

struct Glide {
	Vec2  value{};
	Vec2  from{};
	Vec2  to{};
	float progress = 1.0f;

	auto aim(Vec2 t_target) -> void;
	auto jump_to(Vec2 t_value) -> void;
	auto update(float t_delta_seconds) -> void;
	[[nodiscard]] auto is_resting() const -> bool;
};
