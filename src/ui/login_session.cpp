#include "ui/login_session.h"

#include <algorithm>
#include <ctime>
#include <string>
#include <utility>

#include "core/animation.h"
#include "core/settings.h"
#include "core/str.h"

namespace {
constexpr float K_OUTCOME_EASE_RATE = 8.0f;

[[nodiscard]] auto stage_message(LoginStage t_stage) -> std::string_view
{
	switch (t_stage) {
		using enum LoginStage;

		case IDLE: {
			return "";
		}

		case WAITING_FOR_PROCESS: {
			return "Launching Riot Client...";
		}

		case CONNECTING: {
			return "Waiting for Riot Client...";
		}

		case AUTHENTICATING: {
			return "Logging in...";
		}

		case LAUNCHING: {
			return "Launching game...";
		}

		case SUCCESS: {
			return "Logged in!";
		}

		case FAILED: {
			return "Something went wrong.";
		}

		case CANCELLED: {
			return "Cancelled.";
		}
	}

	return "";
}
}

LoginSession::LoginSession(Library* t_library, Settings* t_settings, CommandQueue* t_commands)
	: m_library(t_library)
	, m_settings(t_settings)
	, m_commands(t_commands)
{
}

auto LoginSession::request(u32 t_game, AccountRef t_account) -> void
{
	m_shown_account    = t_account;
	m_shown_game       = t_game;
	m_seconds          = 0.0f;
	m_outcome          = 0.0f;
	m_finished_seconds = 0.0f;
	m_status[0]        = '\0';

	const PendingLogin login{t_game, t_account};

	if (m_login.m_active && !LoginAttempt::is_terminal(m_login.stage())) {
		m_login.cancel();
		m_login_account.reset();
		m_queued = login;
		return;
	}

	m_queued.reset();
	start(login);
}

auto LoginSession::start(PendingLogin t_login) -> void
{
	if (t_login.game >= m_library->game_count) return;
	if (t_login.account.game >= m_library->game_count || t_login.account.index >= m_library->games[t_login.account.game].account_count) return;

	const Account* account = m_library->account(t_login.account);
	m_login_account        = t_login.account;
	m_login_game           = t_login.game;

	const LoginOptions options{
		.launch_game    = m_settings->launch_game_after_login,
		.hide_client    = m_settings->hide_riot_client_during_login,
		.show_live_view = m_settings->show_live_view_of_hidden_client,
	};
	m_login.start(account->username, account->password, m_library->games[t_login.game].launch_product, m_settings->riot_client_path, options);
}

auto LoginSession::retry() -> void
{
	if (m_shown_account) {
		request(m_shown_game, *m_shown_account);
	}
}

auto LoginSession::cancel() -> void
{
	m_queued.reset();
	m_login_account.reset();
	m_shown_account.reset();
	m_login.cancel();
}

auto LoginSession::dismiss() -> void
{
	if (is_finished()) {
		m_shown_account.reset();
	}
}

auto LoginSession::record_result() -> void
{
	if (!m_login_account || !LoginAttempt::is_terminal(m_login.stage())) return;

	if (m_login.stage() == LoginStage::SUCCESS) {
		m_library->account(*m_login_account)->last_played[m_login_game] = std::time(nullptr);
		m_commands->push(Command{.type = CommandType::SAVE_CHANGES});
	}

	if (const std::string found = m_login.found_client_path(); !found.empty()) {
		copy_to(found, m_settings->riot_client_path);
		m_commands->push(Command{.type = CommandType::SAVE_CHANGES});
	}

	if (m_login.is_client_missing()) {
		m_commands->push(Command{.type = CommandType::LOCATE_RIOT_CLIENT, .game = m_login_game, .account = *m_login_account});
	}

	m_login_account.reset();
}

auto LoginSession::update(float t_delta_seconds) -> void
{
	m_login.update();
	record_result();

	if (m_queued && !m_login.m_active) {
		const PendingLogin login = *std::exchange(m_queued, std::nullopt);

		m_seconds = 0.0f;
		start(login);
	}

	if (!m_shown_account) return;

	m_seconds += t_delta_seconds;
	ease_status(t_delta_seconds);

	if (is_finished()) {
		m_finished_seconds += t_delta_seconds;
	} else {
		m_finished_seconds = 0.0f;
		animation::request_frame();
	}
}

auto LoginSession::ease_status(float t_delta_seconds) -> void
{
	copy_to(current_status(), m_status);
	m_outcome = animation::ease_toward(m_outcome, is_finished() ? 1.0f : 0.0f, K_OUTCOME_EASE_RATE, t_delta_seconds);
}

auto LoginSession::follow_insert(AccountRef t_inserted) -> void
{
	shift_after_insert(&m_login_account, t_inserted);
	shift_after_insert(&m_shown_account, t_inserted);

	if (m_queued) {
		std::optional<AccountRef> queued = m_queued->account;
		shift_after_insert(&queued, t_inserted);
		m_queued->account = *queued;
	}
}

auto LoginSession::follow_removal(AccountRef t_removed) -> void
{
	shift_after_removal(&m_login_account, t_removed);
	shift_after_removal(&m_shown_account, t_removed);

	if (m_queued) {
		std::optional<AccountRef> queued = m_queued->account;
		shift_after_removal(&queued, t_removed);

		if (queued) {
			m_queued->account = *queued;
		} else {
			m_queued.reset();
		}
	}
}

auto LoginSession::is_busy() const -> bool
{
	return m_queued.has_value() || m_login.m_active;
}

auto LoginSession::is_finished() const -> bool
{
	return m_shown_account.has_value() && !m_queued && LoginAttempt::is_terminal(m_login.stage());
}

auto LoginSession::shows(u32 t_game, AccountRef t_account) const -> bool
{
	return m_shown_account == t_account && m_shown_game == t_game;
}

auto LoginSession::stage() const -> LoginStage
{
	return m_queued ? LoginStage::IDLE : m_login.stage();
}

auto LoginSession::timeline() const -> LoginTimeline
{
	return m_queued ? LoginTimeline(WatchClock::now(), m_settings->launch_game_after_login) : m_login.timeline();
}

auto LoginSession::asks_for_permission() const -> bool
{
	return !m_queued && m_login.is_permission_missing();
}

auto LoginSession::current_status() const -> std::string_view
{
	if (m_queued) return "Switching account...";

	const LoginStage current = m_login.stage();
	if (LoginAttempt::is_terminal(current) && !m_login.terminal_message().empty()) return m_login.terminal_message();

	return stage_message(current);
}
