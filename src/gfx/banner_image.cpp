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

auto BannerImage::play(Clock::time_point t_now) -> void
{
	if (frame_count() < 2) return;

	const Clock::time_point due = m_shown_at + m_animation.frame_lengths[m_frame];

	if (t_now >= due) {
		show_frame((m_frame + 1) % frame_count());
		m_shown_at = std::max(due, t_now - m_animation.frame_lengths[m_frame]);
	}

	const Clock::time_point next_due = m_shown_at + m_animation.frame_lengths[m_frame];
	animation::request_frame_after(std::chrono::duration<float>(next_due - t_now).count());
}

auto BannerImage::rewind(Clock::time_point t_now) -> void
{
	m_shown_at = t_now;

	if (m_frame != 0) {
		show_frame(0);
	}
}

auto BannerImage::frame_count() const -> u32
{
	return static_cast<u32>(m_animation.frame_lengths.size());
}

auto BannerImage::show_frame(u32 t_frame) -> void
{
	const usize frame_bytes = static_cast<usize>(m_animation.width) * m_animation.height * 4;

	m_frame = t_frame;
	m_texture->update(0, 0, m_animation.width, m_animation.height, m_animation.pixels.data() + frame_bytes * t_frame);
}
