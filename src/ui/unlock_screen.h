#pragma once

#include <future>
#include <memory>
#include <optional>
#include <span>
#include <string_view>

#include "core/crypto.h"
#include "core/enum_array.h"
#include "ui/commands.h"
#include "ui/hover_fades.h"
#include "ui/text_input.h"
#include "ui/widget.h"

class Assets;
struct Fonts;
struct Settings;

class UnlockScreen : public Widget {
  public:
	UnlockScreen(Settings* t_settings, MasterKey* t_master_key, const Fonts* t_fonts, const Assets* t_assets, CommandQueue* t_commands);

	auto show_unlock(bool t_animated) -> void;
	auto show_setup(bool t_animated) -> void;
	auto hide() -> void;
	auto unlock_with(std::string_view t_password) -> void;

	[[nodiscard]] auto covers_window() const -> bool
	{
		return m_backdrop >= 1.0f;
	}

	[[nodiscard]] auto cover_amount() const -> float
	{
		return m_backdrop;
	}

	auto update(float t_delta_seconds) -> void override;
	auto draw(DrawList* t_draw_list) -> void override;

	auto on_pointer_down(Vec2 t_point) -> bool override;
	auto on_pointer_move(Vec2 t_point) -> bool override;
	auto on_pointer_up(Vec2 t_point) -> bool override;
	auto on_right_click(Vec2 t_point) -> bool override;
	auto on_key_down(os::Key t_key) -> bool override;
	auto on_char(u32 t_character) -> bool override;
	auto on_scroll(Vec2 t_point, float t_wheel_delta) -> bool override;

	[[nodiscard]] auto cursor() const -> CursorKind override;

	Rect m_bounds{};

  private:
	enum class PasswordField : u8 {
		PASSWORD,
		CONFIRMATION,
		COUNT,
	};

	enum class HoverPart : u8 {
		NONE,
		SUBMIT,
		REVEAL,
		FORGOT,
		CANCEL,
		ERASE,
	};

	struct HoverKey {
		HoverPart     part  = HoverPart::NONE;
		PasswordField field = PasswordField::PASSWORD;

		auto operator==(const HoverKey&) const -> bool = default;
	};

	static constexpr PasswordField K_UNLOCK_FIELDS[]{PasswordField::PASSWORD};
	static constexpr PasswordField K_SETUP_FIELDS[]{PasswordField::PASSWORD, PasswordField::CONFIRMATION};

	struct DerivedKey {
		MasterKey       key;
		MasterKeyParams params;
		bool            succeeded = false;
	};

	struct Layout {
		float                          title_baseline;
		float                          subtitle_baseline;
		EnumArray<PasswordField, Rect> fields;
		float                          notice_top;
		float                          forgot_top;
	};

	[[nodiscard]] auto shown_fields() const -> std::span<const PasswordField>
	{
		return m_setup ? std::span<const PasswordField>{K_SETUP_FIELDS} : std::span<const PasswordField>{K_UNLOCK_FIELDS};
	}

	[[nodiscard]] auto is_deriving() const -> bool
	{
		return m_derivation.valid();
	}

	[[nodiscard]] auto offers_reset() const -> bool
	{
		return !m_setup && !m_reset;
	}

	[[nodiscard]] auto title() const -> std::string_view;
	[[nodiscard]] auto subtitle() const -> std::string_view;
	[[nodiscard]] auto owns_point(Vec2 t_point) const -> bool;
	[[nodiscard]] auto hover_key_at(Vec2 t_point) const -> HoverKey;
	[[nodiscard]] auto hover_amount(HoverPart t_part, PasswordField t_field = PasswordField::PASSWORD) const -> float;
	[[nodiscard]] auto layout() const -> Layout;
	[[nodiscard]] auto shake_offset() const -> float;
	[[nodiscard]] auto field_text_rect(const Layout& t_layout, PasswordField t_field) const -> Rect;
	[[nodiscard]] auto reveal_rect(const Layout& t_layout, PasswordField t_field) const -> Rect;
	[[nodiscard]] auto submit_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto field_at(const Layout& t_layout, Vec2 t_point) const -> std::optional<PasswordField>;
	[[nodiscard]] auto is_reveal_hit(const Layout& t_layout, Vec2 t_point) const -> bool;
	[[nodiscard]] auto error_message() const -> std::string_view;
	[[nodiscard]] auto forgot_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto cancel_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto erase_rect(const Layout& t_layout) const -> Rect;

	auto open_reset() -> void;
	auto close_reset() -> void;
	auto press_erase() -> void;

	auto reset_fields() -> void;
	auto focus_field(PasswordField t_field) -> void;
	auto submit() -> void;
	auto attempt_unlock() -> void;
	auto attempt_setup() -> void;
	auto clear_errors() -> void;
	auto start_derivation(std::string_view t_password, bool t_create) -> void;
	auto finish_derivation(std::unique_ptr<DerivedKey> t_derived) -> void;

	auto show(bool t_animated) -> void;
	auto animate_presence(float t_delta_seconds) -> void;
	auto animate_view(float t_delta_seconds) -> void;

	auto draw_field(DrawList* t_draw_list, const Layout& t_layout, PasswordField t_field, u8 t_alpha) -> void;
	auto draw_submit_button(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_notice(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_forgot(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;
	auto draw_reset_buttons(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) const -> void;

	Settings*     m_settings;
	MasterKey*    m_master_key;
	const Fonts*  m_fonts;
	const Assets* m_assets;
	CommandQueue* m_commands;

	bool  m_active           = false;
	bool  m_setup            = false;
	bool  m_wrong_password   = false;
	bool  m_passwords_differ = false;
	bool  m_setup_failed     = false;
	bool  m_reset            = false;
	bool  m_reset_wanted     = false;
	float m_view             = 1.0f;
	float m_armed_seconds    = 0.0f;
	float m_shake_seconds    = 0.0f;
	float m_backdrop         = 0.0f;
	float m_content          = 0.0f;
	float m_spin             = 0.0f;

	std::future<std::unique_ptr<DerivedKey>> m_derivation;

	EnumArray<PasswordField, TextInput> m_fields{};
	HoverFades<HoverKey>                m_hover_fades;
};
