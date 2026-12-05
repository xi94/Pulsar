#pragma once

#include <atomic>
#include <string>
#include <string_view>
#include <vector>

#include "core/types.h"

namespace os {

enum class HttpResult : u8 {
	OK,
	CANCELLED,
	FAILED,
};

enum class HttpMethod : u8 {
	GET,
	POST,
};

struct HttpProgress {
	const std::atomic<bool>* cancel_requested = nullptr;
	std::atomic<u64>*        bytes_downloaded = nullptr;
	std::atomic<u64>*        total_bytes      = nullptr;
	std::atomic<double>*     bytes_per_second = nullptr;
};

struct HttpRequest {
	HttpMethod       method = HttpMethod::GET;
	std::string_view url;
	std::string_view content_type;
	std::string_view accept;
	std::string_view body;
	usize            max_bytes = 0;
};

struct HttpReply {
	std::vector<u8> body;
	u32             status = 0;
	std::string     error;
};

[[nodiscard]] auto http_send(const HttpRequest& t_request, const HttpProgress& t_progress, HttpReply* t_out_reply) -> HttpResult;
[[nodiscard]] auto http_get(std::string_view t_url, usize t_max_bytes, std::vector<u8>* t_out_body, const HttpProgress& t_progress, std::string* t_out_error) -> HttpResult;

}
