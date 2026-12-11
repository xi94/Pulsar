#include "gfx/banner_image.h"

#include <algorithm>

#include "core/animation.h"

namespace {
constexpr u32   K_MAX_WIDTH           = 2560;
constexpr usize K_MAX_ANIMATION_BYTES = 128ull * 1024 * 1024;
}

BannerImage::BannerImage(std::unique_ptr<Texture> t_texture, Assets::Animation t_animation)
	: m_texture(std::move(t_texture))
	, m_animation(std::move(t_animation))
{
}

auto BannerImage::decode(Renderer* t_renderer, std::span<const u8> t_encoded) -> std::unique_ptr<BannerImage>
{
	std::optional<Assets::Animation> frames = Assets::decode_animation_within(t_encoded, K_MAX_WIDTH, K_MAX_ANIMATION_BYTES);

	if (!frames) {
		std::unique_ptr<Texture> still = Assets::decode_texture_within(t_renderer, t_encoded, K_MAX_WIDTH);

		return still != nullptr ? std::make_unique<BannerImage>(std::move(still), Assets::Animation{}) : nullptr;
	}

	const TextureLevel       first_frame{frames->pixels.data(), frames->width, frames->height};
	std::unique_ptr<Texture> texture = std::make_unique<Texture>(t_renderer, std::span{&first_frame, 1}, true);

	return texture->is_valid() ? std::make_unique<BannerImage>(std::move(texture), std::move(*frames)) : nullptr;
}

auto BannerImage::play(float t_delta_seconds) -> void
{
	if (frame_count() < 2) return;

	const float shown_for = m_animation.frame_seconds[m_frame];
	m_elapsed += t_delta_seconds;

	if (m_elapsed >= shown_for) {
		show_frame((m_frame + 1) % frame_count());
		m_elapsed = std::min(m_elapsed - shown_for, m_animation.frame_seconds[m_frame]);
	}

	animation::request_frame_after(m_animation.frame_seconds[m_frame] - m_elapsed);
}

auto BannerImage::rewind() -> void
{
	m_elapsed = 0.0f;

	if (m_frame != 0) {
		show_frame(0);
	}
}

auto BannerImage::frame_count() const -> u32
{
	return static_cast<u32>(m_animation.frame_seconds.size());
}

auto BannerImage::show_frame(u32 t_frame) -> void
{
	const usize frame_bytes = static_cast<usize>(m_animation.width) * m_animation.height * 4;

	m_frame = t_frame;
	m_texture->update(0, 0, m_animation.width, m_animation.height, m_animation.pixels.data() + frame_bytes * t_frame);
}
