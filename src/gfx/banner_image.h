#pragma once

#include <memory>
#include <span>

#include "core/types.h"
#include "gfx/assets.h"

class BannerImage {
  public:
	BannerImage(std::unique_ptr<Texture> t_texture, Assets::Animation t_animation);

	[[nodiscard]] static auto decode(Renderer* t_renderer, std::span<const u8> t_encoded) -> std::unique_ptr<BannerImage>;

	[[nodiscard]] auto texture() const -> const Texture*
	{
		return m_texture.get();
	}

	auto play(float t_delta_seconds) -> void;
	auto rewind() -> void;

  private:
	[[nodiscard]] auto frame_count() const -> u32;
	auto show_frame(u32 t_frame) -> void;

	std::unique_ptr<Texture> m_texture;
	Assets::Animation        m_animation;
	u32                      m_frame   = 0;
	float                    m_elapsed = 0.0f;
};
