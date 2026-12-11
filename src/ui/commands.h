#pragma once

#include <optional>

#include "core/library.h"
#include "core/types.h"
#include "ui/text_input.h"

enum class CommandType : u8 {
	TOGGLE_APP_MENU,
	TOGGLE_UPDATE_OVERLAY,
	OPEN_UPDATE_OVERLAY,
	OPEN_SETTINGS,
	CLOSE_SETTINGS,
	OPEN_DATA_FOLDER,
	OPEN_PERMISSION_SETTINGS,
	OPEN_SETUP,
	CHECK_FOR_UPDATES,
	OPEN_GAME,
	SAVE_CHANGES,
	REQUEST_NEW_MASTER_PASSWORD,
	VAULT_UNLOCKED,
	VAULT_UNLOCK_FAILED,
	VAULT_CREATED,
	RESET_EVERYTHING,
	SHOW_ACCOUNT_MENU,
	SHOW_TEXT_MENU,
	COPY_USERNAME,
	COPY_PASSWORD,
	EDIT_TEXT,
	UNDO_DELETE,
	EDIT_ROW,
	DELETE_ROW,
	DELETE_PICKED_ROWS,
	LOCK_VAULT,
	OPEN_ACCOUNT_SEARCH,
	EDIT_ACCOUNT,
	LOGIN_ACCOUNT,
	UNDO_LIBRARY_DELETE,
	EDIT_ACCOUNT_IN_PLACE,
	DELETE_ACCOUNT_IN_PLACE,
	DELETE_PICKED_IN_PLACE,
	COPY_ACCOUNT_USERNAME,
	COPY_ACCOUNT_PASSWORD,
	OPEN_OPGG_PAGE,
	OPEN_DPM_PAGE,
	REFRESH_RANKS,
	LOCATE_RIOT_CLIENT,
	SHOW_BANNER_MENU,
	REPOSITION_BANNER,
	RESET_BANNER_POSITION,
	SAVE_BANNER_POSITION,
	CHOOSE_BANNER_IMAGE,
	REMOVE_BANNER_IMAGE,
	SET_ACCOUNT_SORT,
	SET_ACCOUNT_ARRANGEMENT,
};

struct Command {
	CommandType         type;
	std::optional<u32>  game;
	std::optional<u32>  row;
	Vec2                position{};
	TextInput*          text_input = nullptr;
	TextEdit            text_edit  = TextEdit::COPY;
	AccountRef          account{};
	std::optional<Vec2> anchor;
	// For an account menu: how many rows are picked, when the clicked row is one of them.
	u32 picked = 0;
};

class CommandQueue {
  public:
	auto push(const Command& t_command) -> void
	{
		if (m_count == K_CAPACITY) return;

		m_commands[(m_first + m_count) % K_CAPACITY] = t_command;
		m_count += 1;
	}

	[[nodiscard]] auto pop() -> std::optional<Command>
	{
		if (m_count == 0) return std::nullopt;

		const Command command = m_commands[m_first];
		m_first               = (m_first + 1) % K_CAPACITY;
		m_count -= 1;

		return command;
	}

  private:
	static constexpr u32 K_CAPACITY = 32;

	Command m_commands[K_CAPACITY]{};
	u32     m_first = 0;
	u32     m_count = 0;
};
