#pragma once

#include <algorithm>
#include <span>

#include "core/animation.h"
#include "core/types.h"

constexpr float K_HOVER_FADE_RATE = 18.0f;

// Each item eases its own highlight, so moving between items fades the old one out while the new one fades in.
template <typename Key, u32 Capacity = 8>
class HoverFades {
  public:
	auto update(Key t_hovered, float t_delta_seconds) -> void
	{
		bool tracked = t_hovered == Key{};

		for (Fade& fade : std::span{m_fades, m_count}) {
			const bool lit = fade.key == t_hovered;
			tracked        = tracked || lit;
			fade.amount    = animation::ease_toward(fade.amount, lit ? 1.0f : 0.0f, K_HOVER_FADE_RATE, t_delta_seconds);
		}

		const auto faded_out = std::ranges::remove_if(std::span{m_fades, m_count}, [&](const Fade& t_fade) { return t_fade.amount == 0.0f && t_fade.key != t_hovered; });
		m_count -= static_cast<u32>(faded_out.size());

		if (tracked) return;

		const Fade arriving{t_hovered, animation::ease_toward(0.0f, 1.0f, K_HOVER_FADE_RATE, t_delta_seconds)};

		if (m_count == Capacity) {
			*std::ranges::min_element(m_fades, {}, &Fade::amount) = arriving;
		} else {
			m_fades[m_count++] = arriving;
		}
	}

	[[nodiscard]] auto amount(Key t_key) const -> float
	{
		for (const Fade& fade : std::span{m_fades, m_count}) {
			if (fade.key == t_key) return fade.amount;
		}

		return 0.0f;
	}

	auto clear() -> void
	{
		m_count = 0;
	}

  private:
	struct Fade {
		Key   key{};
		float amount = 0.0f;
	};

	Fade m_fades[Capacity]{};
	u32  m_count = 0;
};
