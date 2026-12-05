#include "ui/login_steps.h"

#include <cmath>
#include <numbers>
#include <ranges>

#include "core/enum_array.h"
#include "core/str.h"
#include "gfx/assets.h"
#include "gfx/draw_list.h"
#include "ui/controls.h"
#include "ui/theme.h"

namespace {
constexpr float K_FULL_TURN           = 2.0f * std::numbers::pi_v<float>;
constexpr float K_RING_RADIUS_SHARE   = 0.4f;
constexpr float K_RING_STROKE_SHARE   = 0.09f;
constexpr float K_RING_TRACK_OPACITY  = 0.22f;
constexpr float K_RING_ARC_TURNS      = 0.28f;
constexpr float K_RING_TURN_SECONDS   = 1.1f;
constexpr u32   K_RING_ARC_PIECES     = 16;
constexpr float K_HOLLOW_OPACITY      = 0.7f;
constexpr float K_BADGE_RADIUS_SHARE  = 0.45f;
constexpr float K_CHECK_SHARE         = 1.1f;
constexpr float K_SYMBOL_STROKE_SHARE = 0.26f;
constexpr float K_STEM_TOP            = -0.46f;
constexpr float K_STEM_BOTTOM         = 0.08f;
constexpr float K_DOT_CENTER          = 0.48f;
constexpr float K_DOT_SHARE           = 0.55f;

[[nodiscard]] auto circle_around(Vec2 t_center, float t_radius) -> Rect
{
	return Rect{t_center.x - t_radius, t_center.y - t_radius, t_radius * 2.0f, t_radius * 2.0f};
}

auto draw_ring(DrawList* t_draw_list, Rect t_mark, float t_seconds, Color t_color, u8 t_alpha) -> void
{
	const Vec2  center    = t_mark.center();
	const float radius    = t_mark.w * K_RING_RADIUS_SHARE;
	const float stroke    = t_mark.w * K_RING_STROKE_SHARE;
	const float arc_start = std::fmod(t_seconds, K_RING_TURN_SECONDS) / K_RING_TURN_SECONDS * K_FULL_TURN;
	const float piece     = K_RING_ARC_TURNS * K_FULL_TURN / K_RING_ARC_PIECES;
	const Color arc       = faded(t_color, t_alpha);
	const auto  point_at  = [&](float t_angle) { return Vec2{center.x + radius * std::cos(t_angle), center.y + radius * std::sin(t_angle)}; };

	t_draw_list->add_rounded_outline(circle_around(center, radius + stroke * 0.5f), rounded(radius + stroke * 0.5f), stroke, faded(t_color, static_cast<u8>(t_alpha * K_RING_TRACK_OPACITY)));

	for (const u32 i : std::views::iota(0u, K_RING_ARC_PIECES)) {
		const float from = arc_start + piece * static_cast<float>(i);
		t_draw_list->add_line(point_at(from), point_at(from + piece), stroke, arc);
	}
}

auto draw_badge(DrawList* t_draw_list, const Assets* t_assets, Rect t_mark, bool t_checked, Color t_fill, Color t_ink, u8 t_alpha) -> void
{
	const Vec2  center = t_mark.center();
	const float radius = t_mark.w * K_BADGE_RADIUS_SHARE;
	const float stroke = radius * K_SYMBOL_STROKE_SHARE;
	const Color ink    = faded(t_ink, t_alpha);

	t_draw_list->add_rounded_rect(circle_around(center, radius), rounded(radius), faded(t_fill, t_alpha));

	if (t_checked) {
		const float size = radius * K_CHECK_SHARE;
		controls::draw_check(t_draw_list, t_assets, Rect{center.x - size * 0.5f, center.y - size * 0.5f, size, size}, ink);
		return;
	}

	const float dot = stroke * K_DOT_SHARE;

	t_draw_list->add_line(Vec2{center.x, center.y + radius * K_STEM_TOP}, Vec2{center.x, center.y + radius * K_STEM_BOTTOM}, stroke, ink);
	t_draw_list->add_rounded_rect(circle_around(Vec2{center.x, center.y + radius * K_DOT_CENTER}, dot), rounded(dot), ink);
}
}

auto login_steps::time_label(TimedStep t_step, char (&t_buffer)[16]) -> std::string_view
{
	if (t_step.state == StepState::WAITING) return {};

	const ElapsedStyle style = t_step.state == StepState::RUNNING ? ElapsedStyle::WHOLE_SECONDS : ElapsedStyle::TENTHS_OF_A_SECOND;
	return elapsed_time(t_step.seconds, style, t_buffer);
}

auto login_steps::shown_step(const LoginTimeline& t_timeline, WatchClock::time_point t_now) -> LoginStep
{
	LoginStep shown = LoginStep::START_CLIENT;

	for (const LoginStep step : each<LoginStep>()) {
		if (enum_index(step) >= t_timeline.step_count()) break;
		if (t_timeline.step(step, t_now).state != StepState::WAITING) shown = step;
	}

	return shown;
}

auto login_steps::outcome_state(LoginStage t_stage, const LoginTimeline& t_timeline, WatchClock::time_point t_now) -> StepState
{
	if (t_stage != LoginStage::SUCCESS) return StepState::FAILED;

	for (const LoginStep step : each<LoginStep>()) {
		if (enum_index(step) >= t_timeline.step_count()) break;
		if (t_timeline.step(step, t_now).state == StepState::LEFT_TO_USER) return StepState::LEFT_TO_USER;
	}

	return StepState::DONE;
}

auto login_steps::state_color(StepState t_state, Color t_accent) -> Color
{
	switch (t_state) {
		using enum StepState;

		case DONE: {
			return g_theme.success;
		}

		case FAILED: {
			return g_theme.error;
		}

		case RUNNING:
		case LEFT_TO_USER: {
			return t_accent;
		}

		case WAITING: {
			break;
		}
	}

	return g_theme.text_faint;
}

auto login_steps::draw_mark(DrawList* t_draw_list, const Assets* t_assets, Rect t_mark, StepState t_state, float t_seconds, Color t_accent, Color t_ink, u8 t_alpha) -> void
{
	const Color color = state_color(t_state, t_accent);

	switch (t_state) {
		using enum StepState;

		case WAITING: {
			const float stroke = t_mark.w * K_RING_STROKE_SHARE;
			const float radius = t_mark.w * K_RING_RADIUS_SHARE + stroke * 0.5f;
			t_draw_list->add_rounded_outline(circle_around(t_mark.center(), radius), rounded(radius), stroke, faded(color, static_cast<u8>(t_alpha * K_HOLLOW_OPACITY)));
			break;
		}

		case RUNNING: {
			draw_ring(t_draw_list, t_mark, t_seconds, color, t_alpha);
			break;
		}

		case DONE: {
			draw_badge(t_draw_list, t_assets, t_mark, true, color, t_ink, t_alpha);
			break;
		}

		case FAILED:
		case LEFT_TO_USER: {
			draw_badge(t_draw_list, t_assets, t_mark, false, color, t_ink, t_alpha);
			break;
		}
	}
}
