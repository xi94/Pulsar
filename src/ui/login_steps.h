#pragma once

#include <string_view>

#include "core/types.h"
#include "login/login_attempt.h"
#include "login/login_timeline.h"

class Assets;
class DrawList;

namespace login_steps {

[[nodiscard]] auto time_label(TimedStep t_step, char (&t_buffer)[16]) -> std::string_view;
[[nodiscard]] auto shown_step(const LoginTimeline& t_timeline, WatchClock::time_point t_now) -> LoginStep;
[[nodiscard]] auto outcome_state(LoginStage t_stage, const LoginTimeline& t_timeline, WatchClock::time_point t_now) -> StepState;
[[nodiscard]] auto state_color(StepState t_state, Color t_accent) -> Color;

auto draw_mark(DrawList* t_draw_list, const Assets* t_assets, Rect t_mark, StepState t_state, float t_seconds, Color t_accent, Color t_ink, u8 t_alpha) -> void;

}
