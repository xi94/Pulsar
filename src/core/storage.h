#pragma once

#include <span>
#include <string>
#include <string_view>
#include <vector>

#include "core/crypto.h"
#include "core/library.h"
#include "core/settings.h"

namespace storage {

enum class LoadResult : u8 {
	NO_FILE,
	FAILED,
	OK,
	LOCKED,
};

[[nodiscard]] auto data_directory() -> std::string;

auto load_settings(Settings* t_settings) -> LoadResult;
auto save_settings(const Settings* t_settings) -> bool;

auto load_accounts(Library* t_library, const MasterKey* t_master_key) -> LoadResult;
auto save_accounts(const Library* t_library, const MasterKey* t_master_key) -> bool;

[[nodiscard]] auto read_custom_banner(std::string_view t_game_id, std::vector<u8>* t_out_bytes) -> bool;
auto save_custom_banner(std::string_view t_game_id, std::span<const u8> t_bytes) -> bool;
auto remove_custom_banner(std::string_view t_game_id) -> void;

// Both files can be written again afterwards, even if they failed to load.
auto delete_all_data() -> bool;

[[nodiscard]] auto can_save_settings() -> bool;
[[nodiscard]] auto can_save_accounts() -> bool;

}
