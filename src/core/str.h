#pragma once

#include <algorithm>
#include <cstring>
#include <format>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

struct Utf8Codepoint {
	u32 value;
	u32 length;
};

[[nodiscard]] inline auto is_utf8_continuation(char t_byte) -> bool
{
	return (static_cast<u8>(t_byte) & 0xC0) == 0x80;
}

inline auto copy_to(std::string_view t_text, char* t_destination, usize t_capacity) -> void
{
	usize length = std::min(t_text.size(), t_capacity - 1);

	while (length > 0 && length < t_text.size() && is_utf8_continuation(t_text[length])) {
		length -= 1;
	}

	std::memcpy(t_destination, t_text.data(), length);
	t_destination[length] = '\0';
}

template <usize Capacity>
auto copy_to(std::string_view t_text, char (&t_destination)[Capacity]) -> void
{
	copy_to(t_text, t_destination, Capacity);
}

template <usize Capacity, typename... Args>
[[nodiscard]] auto format_into(char (&t_buffer)[Capacity], std::format_string<Args...> t_format, Args&&... t_args) -> std::string_view
{
	const auto written = std::format_to_n(t_buffer, Capacity - 1, t_format, std::forward<Args>(t_args)...);
	*written.out       = '\0';

	return std::string_view{t_buffer, written.out};
}

[[nodiscard]] auto decode_utf8(std::string_view t_text, usize t_index) -> Utf8Codepoint;
[[nodiscard]] auto encode_utf8(u32 t_codepoint, char* t_out) -> u32;
[[nodiscard]] auto next_codepoint(std::string_view t_text, usize t_index) -> usize;
[[nodiscard]] auto previous_codepoint(std::string_view t_text, usize t_index) -> usize;
[[nodiscard]] auto is_blocked_script(u32 t_codepoint) -> bool;

[[nodiscard]] auto find_ignoring_case(std::string_view t_text, std::string_view t_query) -> usize;
[[nodiscard]] auto trimmed(std::string_view t_text) -> std::string_view;
[[nodiscard]] auto uppercased(std::string_view t_text, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto relative_time(i64 t_then, i64 t_now, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto short_relative_time(i64 t_then, i64 t_now, char (&t_buffer)[32]) -> std::string_view;
[[nodiscard]] auto longest_relative_times() -> std::vector<std::string>;

enum class ElapsedStyle : u8 {
	WHOLE_SECONDS,
	TENTHS_OF_A_SECOND,
};

[[nodiscard]] auto elapsed_time(float t_seconds, ElapsedStyle t_style, char (&t_buffer)[16]) -> std::string_view;
