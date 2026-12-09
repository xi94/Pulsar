#pragma once

#include <cstddef>
#include <memory>
#include <string>

#include <sodium.h>

template <typename T>
struct WipingAllocator {
	using value_type = T;

	WipingAllocator() = default;

	template <typename U>
	WipingAllocator(const WipingAllocator<U>&) noexcept
	{
	}

	[[nodiscard]] auto allocate(std::size_t t_count) -> T*
	{
		return std::allocator<T>{}.allocate(t_count);
	}

	auto deallocate(T* t_pointer, std::size_t t_count) noexcept -> void
	{
		sodium_memzero(t_pointer, t_count * sizeof(T));
		std::allocator<T>{}.deallocate(t_pointer, t_count);
	}

	friend auto operator==(const WipingAllocator&, const WipingAllocator&) -> bool = default;
};

using SecretString = std::basic_string<char, std::char_traits<char>, WipingAllocator<char>>;
