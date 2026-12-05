#include "ui/glide.h"

#include "core/animation.h"

namespace {
constexpr float K_GLIDE_SECONDS = 0.3f;
}

auto Glide::aim(Vec2 t_target) -> void
{
	if (t_target == to) return;

	from     = value;
	to       = t_target;
	progress = 0.0f;
}

auto Glide::jump_to(Vec2 t_value) -> void
{
	value    = t_value;
	from     = t_value;
	progress = t_value == to ? 1.0f : 0.0f;
}

auto Glide::update(float t_delta_seconds) -> void
{
	progress = animation::step_toward(progress, 1.0f, K_GLIDE_SECONDS, t_delta_seconds);
	value    = lerp(from, to, animation::settle_curve(progress));
}

auto Glide::is_resting() const -> bool
{
	return progress >= 1.0f && to == Vec2{};
}
