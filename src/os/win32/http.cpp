#include "os/http.h"

#include <chrono>

#include <Windows.h>
#include <winhttp.h>

#include "core/app_identity.h"
#include "os/win32/win32.h"

namespace {
constexpr std::string_view K_USER_AGENT_NAME = "Pulsar/";

constexpr int K_RESOLVE_TIMEOUT_MS = 10000;
constexpr int K_CONNECT_TIMEOUT_MS = 10000;
constexpr int K_SEND_TIMEOUT_MS    = 15000;
constexpr int K_RECEIVE_TIMEOUT_MS = 15000;

class InternetHandle {
  public:
	explicit InternetHandle(HINTERNET t_handle)
		: m_handle(t_handle)
	{
	}

	~InternetHandle()
	{
		if (m_handle != nullptr) {
			WinHttpCloseHandle(m_handle);
		}
	}

	InternetHandle(const InternetHandle&)                    = delete;
	auto operator=(const InternetHandle&) -> InternetHandle& = delete;

	operator HINTERNET() const
	{
		return m_handle;
	}

  private:
	HINTERNET m_handle;
};

[[nodiscard]] auto user_agent() -> std::wstring
{
	return os::win32::to_wide(std::string{K_USER_AGENT_NAME} + K_APP_VERSION);
}

[[nodiscard]] auto open_request(HINTERNET t_connection, os::HttpMethod t_method, const std::wstring& t_path, bool t_https) -> HINTERNET
{
	const wchar_t*  verb    = t_method == os::HttpMethod::POST ? L"POST" : L"GET";
	const HINTERNET request = WinHttpOpenRequest(t_connection, verb, t_path.c_str(), nullptr, WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, t_https ? WINHTTP_FLAG_SECURE : 0);

	if (request != nullptr) {
		// The github.com to CDN redirect crosses hosts, which WinHTTP's default policy refuses.
		DWORD redirect_policy = WINHTTP_OPTION_REDIRECT_POLICY_ALWAYS;
		WinHttpSetOption(request, WINHTTP_OPTION_REDIRECT_POLICY, &redirect_policy, sizeof(redirect_policy));
	}

	return request;
}

[[nodiscard]] auto request_headers(const os::HttpRequest& t_request) -> std::wstring
{
	std::string headers;

	if (!t_request.content_type.empty()) {
		headers += "Content-Type: " + std::string{t_request.content_type} + "\r\n";
	}

	if (!t_request.accept.empty()) {
		headers += "Accept: " + std::string{t_request.accept} + "\r\n";
	}

	return os::win32::to_wide(headers);
}

auto query_number_header(HINTERNET t_request, DWORD t_header, DWORD* t_out_value) -> bool
{
	DWORD size = sizeof(DWORD);

	return WinHttpQueryHeaders(t_request, WINHTTP_QUERY_FLAG_NUMBER | t_header, WINHTTP_HEADER_NAME_BY_INDEX, t_out_value, &size, WINHTTP_NO_HEADER_INDEX) != 0;
}

[[nodiscard]] auto read_body(HINTERNET t_request, usize t_max_bytes, const os::HttpProgress& t_progress, os::HttpReply* t_out_reply) -> os::HttpResult
{
	std::vector<u8>& body = t_out_reply->body;

	DWORD content_length = 0;
	if (query_number_header(t_request, WINHTTP_QUERY_CONTENT_LENGTH, &content_length)) {
		if (content_length > t_max_bytes) {
			t_out_reply->error = "the server offered far more data than expected";
			return os::HttpResult::FAILED;
		}

		body.reserve(content_length);

		if (t_progress.total_bytes != nullptr) {
			t_progress.total_bytes->store(content_length, std::memory_order_relaxed);
		}
	}

	const auto started = std::chrono::steady_clock::now();

	for (;;) {
		if (t_progress.cancel_requested != nullptr && t_progress.cancel_requested->load(std::memory_order_relaxed)) {
			return os::HttpResult::CANCELLED;
		}

		DWORD available = 0;
		if (!WinHttpQueryDataAvailable(t_request, &available)) {
			t_out_reply->error = "the connection was interrupted while reading";
			return os::HttpResult::FAILED;
		}

		if (available == 0) return os::HttpResult::OK;

		if (body.size() + available > t_max_bytes) {
			t_out_reply->error = "the response grew far larger than expected";
			return os::HttpResult::FAILED;
		}

		const usize previous_size = body.size();
		body.resize(previous_size + available);

		DWORD read = 0;
		if (!WinHttpReadData(t_request, body.data() + previous_size, available, &read)) {
			t_out_reply->error = "the connection was interrupted while reading";
			return os::HttpResult::FAILED;
		}

		body.resize(previous_size + read);

		if (t_progress.bytes_downloaded != nullptr) {
			t_progress.bytes_downloaded->store(body.size(), std::memory_order_relaxed);
		}

		const std::chrono::duration<double> elapsed = std::chrono::steady_clock::now() - started;
		if (t_progress.bytes_per_second != nullptr && elapsed.count() > 0.0) {
			t_progress.bytes_per_second->store(static_cast<double>(body.size()) / elapsed.count(), std::memory_order_relaxed);
		}
	}
}
}

namespace os {

auto http_send(const HttpRequest& t_request, const HttpProgress& t_progress, HttpReply* t_out_reply) -> HttpResult
{
	const std::wstring url_text = win32::to_wide(t_request.url);

	wchar_t host[256]{};
	wchar_t path[2048]{};
	wchar_t query[2048]{};

	URL_COMPONENTS url{
		.dwStructSize      = sizeof(URL_COMPONENTS),
		.lpszHostName      = host,
		.dwHostNameLength  = ARRAYSIZE(host),
		.lpszUrlPath       = path,
		.dwUrlPathLength   = ARRAYSIZE(path),
		.lpszExtraInfo     = query,
		.dwExtraInfoLength = ARRAYSIZE(query),
	};

	if (!WinHttpCrackUrl(url_text.c_str(), 0, 0, &url)) {
		t_out_reply->error = "could not parse the URL";
		return HttpResult::FAILED;
	}

	const InternetHandle session{WinHttpOpen(user_agent().c_str(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0)};
	if (session == nullptr) {
		t_out_reply->error = "could not open an HTTP session";
		return HttpResult::FAILED;
	}

	WinHttpSetTimeouts(session, K_RESOLVE_TIMEOUT_MS, K_CONNECT_TIMEOUT_MS, K_SEND_TIMEOUT_MS, K_RECEIVE_TIMEOUT_MS);

	const InternetHandle connection{WinHttpConnect(session, host, url.nPort, 0)};
	if (connection == nullptr) {
		t_out_reply->error = "could not connect to " + win32::to_utf8(host);
		return HttpResult::FAILED;
	}

	const InternetHandle request{open_request(connection, t_request.method, std::wstring{path} + query, url.nScheme == INTERNET_SCHEME_HTTPS)};
	if (request == nullptr) {
		t_out_reply->error = "could not open an HTTP request";
		return HttpResult::FAILED;
	}

	const std::wstring headers   = request_headers(t_request);
	const auto         body_size = static_cast<DWORD>(t_request.body.size());
	void*              body      = body_size > 0 ? const_cast<char*>(t_request.body.data()) : WINHTTP_NO_REQUEST_DATA;

	if (!WinHttpSendRequest(request, headers.empty() ? WINHTTP_NO_ADDITIONAL_HEADERS : headers.c_str(), static_cast<DWORD>(headers.size()), body, body_size, body_size, 0)) {
		t_out_reply->error = "the request failed to send";
		return HttpResult::FAILED;
	}

	if (!WinHttpReceiveResponse(request, nullptr)) {
		t_out_reply->error = "no response was received";
		return HttpResult::FAILED;
	}

	DWORD status = 0;
	query_number_header(request, WINHTTP_QUERY_STATUS_CODE, &status);
	t_out_reply->status = status;

	if (status < 200 || status >= 300) {
		t_out_reply->error = "server returned HTTP " + std::to_string(status);
		return HttpResult::FAILED;
	}

	return read_body(request, t_request.max_bytes, t_progress, t_out_reply);
}

auto http_get(std::string_view t_url, usize t_max_bytes, std::vector<u8>* t_out_body, const HttpProgress& t_progress, std::string* t_out_error) -> HttpResult
{
	HttpReply        reply;
	const HttpResult result = http_send(HttpRequest{.url = t_url, .max_bytes = t_max_bytes}, t_progress, &reply);

	*t_out_body  = std::move(reply.body);
	*t_out_error = std::move(reply.error);

	return result;
}

}
