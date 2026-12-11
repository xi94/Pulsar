#pragma once

#include <future>
#include <iterator>
#include <optional>
#include <span>
#include <string>
#include <string_view>
#include <unordered_map>
#include <vector>

#include "core/enum_array.h"
#include "core/library.h"
#include "core/settings.h"
#include "gfx/font.h"
#include "ui/color_picker.h"
#include "ui/commands.h"
#include "ui/draggable.h"
#include "ui/scrollable.h"
#include "ui/text_input.h"
#include "ui/tooltip.h"
#include "ui/widget.h"

enum class Asset : u8;
class Assets;
class LibraryView;
class Renderer;
namespace os {
class Window;
}

class SettingsPanel : public Widget {
  public:
	SettingsPanel(Settings* t_settings, const Library* t_library, const LibraryView* t_library_view, Fonts* t_fonts, Renderer* t_renderer, const os::Window* t_window, const Assets* t_assets, CommandQueue* t_commands);

	auto open() -> void;
	auto close() -> void;
	auto sync_with_settings() -> void;

	[[nodiscard]] auto is_open() const -> bool
	{
		return m_open;
	}

	[[nodiscard]] auto open_amount() const -> float
	{
		return m_open_amount;
	}

	auto update(float t_delta_seconds) -> void override;
	auto draw(DrawList* t_draw_list) -> void override;

	auto on_pointer_down(Vec2 t_point) -> bool override;
	auto on_pointer_move(Vec2 t_point) -> bool override;
	auto on_pointer_up(Vec2 t_point) -> bool override;
	auto on_right_click(Vec2 t_point) -> bool override;
	auto on_scroll(Vec2 t_point, float t_wheel_delta) -> bool override;
	auto on_key_down(os::Key t_key) -> bool override;
	auto on_char(u32 t_character) -> bool override;

	[[nodiscard]] auto cursor() const -> CursorKind override;

	Rect m_bounds{};

  private:
	struct FontSample {
		Font font;
		bool loaded = false;
		bool used   = false;
	};

	enum class SettingsSection : u8 {
		APPEARANCE,
		BACKGROUND,
		TEXT,
		EFFECTS,
		ACCOUNTS,
		RIOT_CLIENT,
		APP,
		SECURITY,
		DIAGNOSTICS,
		COUNT,
	};

	struct SectionSpec {
		std::string_view name;
		std::string_view blurb;
		Asset            icon;
	};

	enum class RowControl : u8 {
		NONE,
		TOGGLE,
		SLIDER,
		CHOICE,
		STEPPER,
		BUTTON,
	};

	enum class RowBlock : u8 {
		NONE,
		THEMES,
		ACCENTS,
		PATTERNS,
		BANNERS,
		FONTS,
		CARET,
		GLASS_DEMO,
		MOTION_DEMO,
		RANK_EMBLEMS,
		RANK_BORDERS,
		AUTO_LOCK,
		RIOT_CLIENT,
	};

	struct Layout {
		Rect page;
		Rect nav;
		Rect content;
		Rect column;
	};

	struct RowParts {
		Rect  head;
		Rect  block;
		Rect  control;
		Rect  beside;
		Rect  reset;
		float label_x;
		float label_right;
	};

	struct TileGrid {
		u32   count;
		u32   columns;
		float gap_x;
		float gap_y;
		float face_height;
		float label_height;
	};

	struct BannerPills {
		Rect replace;
		Rect restore;
	};

	static constexpr u32 K_MAX_HEADINGS          = 16;
	static constexpr u32 K_MAX_ROWS              = 48;
	static constexpr u32 K_MAX_ACCENTS           = 9;
	static constexpr u32 K_MAX_DESCRIPTION_LINES = 3;

	struct Heading {
		Rect                           rect;
		std::string_view               title;
		std::optional<SettingsSection> jump;
		u32                            first_row;
	};

	struct Rows {
		Rect    theme;
		Rect    accent;
		Rect    corner_roundness;
		Rect    background;
		Rect    background_strength;
		Rect    background_light;
		Rect    light_strength;
		Rect    background_grain;
		Rect    grain_strength;
		Rect    weather;
		Rect    snow_speed;
		Rect    snow_angle;
		Rect    rain_speed;
		Rect    rain_angle;
		Rect    banners;
		Rect    font;
		Rect    font_size;
		Rect    secondary_font_size;
		Rect    caret_style;
		Rect    caret_blink;
		Rect    caret_trail;
		Rect    trail_strength;
		Rect    glass;
		Rect    glass_blur;
		Rect    glass_tint;
		Rect    animations;
		Rect    animation_speed;
		Rect    look_up_ranks;
		Rect    rank_emblem;
		Rect    rank_border;
		Rect    ask_for_riot_id;
		Rect    riot_client;
		Rect    launch_game;
		Rect    hide_riot_client;
		Rect    start_with_system;
		Rect    close_to_tray;
		Rect    notifications;
		Rect    renderer;
		Rect    auto_lock;
		Rect    master_password;
		Rect    hide_from_capture;
		Rect    block_overlay_injection;
		Rect    live_view;
		Rect    diagnostic_log;
		Rect    about;
		Rect    header;
		Rect    hero;
		Heading headings[K_MAX_HEADINGS];
		u32     heading_count;
		float   content_height;
	};

	struct RowSpec {
		Rect Rows::*    row;
		SettingsSection section;
		const char*     group;
		const char*     title;
		const char*     description;
		const char*     keywords;
		RowControl      control;
		RowBlock        block;
		bool            sub;
		bool (*shown)(const Settings* t_settings);
	};

	enum class SliderKind : u8 {
		CORNER_ROUNDNESS,
		PATTERN_STRENGTH,
		LIGHT_STRENGTH,
		GRAIN_STRENGTH,
		SNOW_SPEED,
		SNOW_ANGLE,
		RAIN_SPEED,
		RAIN_ANGLE,
		TRAIL_STRENGTH,
		GLASS_BLUR,
		GLASS_TINT,
		ANIMATION_SPEED,
		COUNT,
	};

	struct SliderSpec {
		Rect Rows::* row;
		float Settings::* value;
		float             min;
		float             max;
	};

	enum class ChoiceKind : u8 {
		CARET_STYLE,
		STARTUP,
		CLOSE_TO_TRAY,
		RENDERER,
		WEATHER,
		AUTO_LOCK,
		RANK_EMBLEM,
		RANK_BORDER,
		COUNT,
	};

	enum class CaretSampleStep : u8 {
		TYPING,
		RESTING,
		SELECTED,
		CLEARED,
	};

	enum class TileGroup : u8 {
		THEMES,
		ACCENTS,
		PATTERNS,
		RANK_EMBLEMS,
		RANK_BORDERS,
		COUNT,
	};

	static constexpr u32 K_MAX_GROUP_TILES = 16;

	struct ChoiceSpec {
		Rect Rows::*                      row;
		std::span<const std::string_view> labels;
		u32 (*chosen)(const Settings* t_settings);
		void (*choose)(Settings* t_settings, u32 t_option);
	};

	struct Toggle {
		bool Settings::* value;
		Rect Rows::* row;
	};

	static constexpr Toggle K_TOGGLES[]{
		{&Settings::show_notifications, &Rows::notifications},
		{&Settings::animations_enabled, &Rows::animations},
		{&Settings::caret_blink, &Rows::caret_blink},
		{&Settings::caret_trail, &Rows::caret_trail},
		{&Settings::glass, &Rows::glass},
		{&Settings::hide_from_capture, &Rows::hide_from_capture},
		{&Settings::block_overlay_injection, &Rows::block_overlay_injection},
		{&Settings::background_light, &Rows::background_light},
		{&Settings::background_grain, &Rows::background_grain},
		{&Settings::launch_game_after_login, &Rows::launch_game},
		{&Settings::hide_riot_client_during_login, &Rows::hide_riot_client},
		{&Settings::look_up_ranks, &Rows::look_up_ranks},
		{&Settings::ask_for_riot_id, &Rows::ask_for_riot_id},
		{&Settings::show_live_view_of_hidden_client, &Rows::live_view},
		{&Settings::write_diagnostic_log, &Rows::diagnostic_log},
	};

	static constexpr u32 K_TOGGLE_COUNT = static_cast<u32>(std::size(K_TOGGLES));

	enum class PageButton : u8 {
		CHANGE_PASSWORD,
		OPEN_LOGS,
		BROWSE_RIOT_CLIENT,
		CHECK_FOR_UPDATES,
		COUNT,
	};

	struct ButtonSpec {
		Rect Rows::*     row;
		std::string_view label;
		Asset            icon;
		CommandType      command;
	};

	enum class ResettableSetting : u8 {
		THEME,
		ACCENT,
		CORNER_ROUNDNESS,
		BACKGROUND,
		PATTERN_STRENGTH,
		LIGHT,
		LIGHT_STRENGTH,
		GRAIN,
		GRAIN_STRENGTH,
		WEATHER,
		SNOW_SPEED,
		SNOW_ANGLE,
		RAIN_SPEED,
		RAIN_ANGLE,
		FONT,
		FONT_SIZE,
		SECONDARY_FONT_SIZE,
		CARET_STYLE,
		CARET_BLINK,
		CARET_TRAIL,
		TRAIL_STRENGTH,
		GLASS,
		GLASS_BLUR,
		GLASS_TINT,
		ANIMATIONS,
		ANIMATION_SPEED,
		LOOK_UP_RANKS,
		RANK_EMBLEM,
		RANK_BORDER,
		ASK_FOR_RIOT_ID,
		RIOT_CLIENT,
		LAUNCH_GAME,
		HIDE_RIOT_CLIENT,
		STARTUP,
		CLOSE_TO_TRAY,
		NOTIFICATIONS,
		RENDERER,
		AUTO_LOCK,
		HIDE_FROM_CAPTURE,
		BLOCK_OVERLAY_INJECTION,
		LIVE_VIEW,
		DIAGNOSTIC_LOG,
		COUNT,
	};

	struct ResetSpec {
		Rect Rows::* row;
		bool (*is_default)(const Settings* t_settings);
		void (*restore)(SettingsPanel* t_panel);
	};

	enum class Target : u8 {
		NONE,
		BACK,
		SECTION,
		UPDATE_LINK,
		SEARCH_CLEAR,
		JUMP,
		RESET,
		TOGGLE,
		SLIDER,
		SEGMENT,
		STEP_DOWN,
		STEP_UP,
		BUTTON,
		THEME,
		ACCENT,
		CUSTOM_ACCENT,
		PATTERN,
		BANNER,
		BANNER_RESET,
		FONT,
	};

	struct Hit {
		Target target = Target::NONE;
		u32    index  = 0;
		u32    option = 0;

		auto operator==(const Hit&) const -> bool = default;
	};

	static const EnumArray<SettingsSection, SectionSpec> K_SECTIONS;
	static const RowSpec                                 K_ROW_SPECS[];
	static const EnumArray<SliderKind, SliderSpec>       K_SLIDERS;
	static const EnumArray<ChoiceKind, ChoiceSpec>       K_CHOICES;
	static const EnumArray<PageButton, ButtonSpec>       K_BUTTONS;
	static const EnumArray<ResettableSetting, ResetSpec> K_RESETS;

	template <auto MEMBER>
	static auto restore_default(SettingsPanel* t_panel) -> void;

	[[nodiscard]] static auto row_count() -> u32;
	[[nodiscard]] static auto row_index(Rect Rows::* t_row) -> u32;
	[[nodiscard]] static auto spec_of(Rect Rows::* t_row) -> const RowSpec&;
	[[nodiscard]] static auto slider_on(Rect Rows::* t_row) -> std::optional<SliderKind>;
	[[nodiscard]] static auto choice_on(Rect Rows::* t_row) -> std::optional<ChoiceKind>;
	[[nodiscard]] static auto toggle_on(Rect Rows::* t_row) -> std::optional<u32>;
	[[nodiscard]] static auto reset_on(Rect Rows::* t_row) -> std::optional<ResettableSetting>;
	[[nodiscard]] static auto button_on(Rect Rows::* t_row) -> std::optional<PageButton>;

	[[nodiscard]] auto is_shown(const RowSpec& t_spec) const -> bool;
	[[nodiscard]] auto is_searching() const -> bool;
	[[nodiscard]] auto shows_hero() const -> bool;
	[[nodiscard]] auto matches_search(const RowSpec& t_spec) const -> bool;
	[[nodiscard]] auto is_listed(const RowSpec& t_spec) const -> bool;
	[[nodiscard]] auto result_count() const -> u32;
	[[nodiscard]] auto header_title(char (&t_buffer)[32]) const -> std::string_view;
	[[nodiscard]] auto header_blurb(char (&t_buffer)[160]) const -> std::string_view;
	[[nodiscard]] auto header_height(float t_width) const -> float;

	[[nodiscard]] auto description_of(const RowSpec& t_spec, char (&t_buffer)[96]) const -> std::string_view;
	[[nodiscard]] auto description_lines(const RowSpec& t_spec, float t_room, char (&t_buffer)[96], std::string_view (&t_lines)[K_MAX_DESCRIPTION_LINES]) const -> u32;
	[[nodiscard]] auto label_inset(const RowSpec& t_spec) const -> float;
	[[nodiscard]] auto readout_width() const -> float;
	[[nodiscard]] auto button_width(PageButton t_button) const -> float;
	[[nodiscard]] auto control_size(const RowSpec& t_spec, float t_width) const -> Vec2;
	[[nodiscard]] auto beside_size(const RowSpec& t_spec) const -> Vec2;
	[[nodiscard]] auto label_room(const RowSpec& t_spec, float t_width) const -> float;
	[[nodiscard]] auto head_height(const RowSpec& t_spec, float t_width) const -> float;
	[[nodiscard]] auto row_height(const RowSpec& t_spec, float t_width) const -> float;
	[[nodiscard]] auto row_parts(const RowSpec& t_spec, Rect t_row) const -> RowParts;
	[[nodiscard]] auto parts_of(const Rows& t_rows, Rect Rows::* t_row) const -> RowParts;

	[[nodiscard]] auto tile_grid(RowBlock t_kind, float t_width) const -> TileGrid;
	[[nodiscard]] auto tile_rect(Rect t_block, RowBlock t_kind, u32 t_index) const -> Rect;
	[[nodiscard]] auto tile_face(Rect t_tile, RowBlock t_kind) const -> Rect;
	[[nodiscard]] auto tile_at(Rect t_block, RowBlock t_kind, Vec2 t_point) const -> std::optional<u32>;
	[[nodiscard]] auto tiles_height(RowBlock t_kind, float t_width) const -> float;
	[[nodiscard]] auto block_height(RowBlock t_block, float t_width) const -> float;

	[[nodiscard]] auto layout() const -> Layout;
	[[nodiscard]] auto rows(const Layout& t_layout) const -> Rows;
	[[nodiscard]] auto content_scroll(const Layout& t_layout, const Rows& t_rows) const -> ScrollGeometry;
	[[nodiscard]] auto is_on_screen(const Layout& t_layout, Rect t_rect) const -> bool;

	[[nodiscard]] auto nav_inner(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto back_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto nav_title_top(const Layout& t_layout) const -> float;
	[[nodiscard]] auto search_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto nav_footer(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto footer_fits_one_line(float t_width) const -> bool;
	[[nodiscard]] auto nav_item_height(const Layout& t_layout) const -> float;
	[[nodiscard]] auto section_rect(const Layout& t_layout, SettingsSection t_section) const -> Rect;
	[[nodiscard]] auto shows_nav_footer(const Layout& t_layout) const -> bool;
	[[nodiscard]] auto update_link_rect(const Layout& t_layout) const -> Rect;
	[[nodiscard]] auto jump_label(SettingsSection t_section, char (&t_buffer)[64]) const -> std::string_view;
	[[nodiscard]] auto jump_link_rect(const Heading& t_heading) const -> Rect;

	[[nodiscard]] auto slider_rect(const Rows& t_rows, SliderKind t_slider) const -> Rect;
	[[nodiscard]] auto slider_value(SliderKind t_slider) const -> float;
	[[nodiscard]] auto slider_fraction(SliderKind t_slider) const -> float;
	[[nodiscard]] auto slider_readout(SliderKind t_slider, char (&t_buffer)[16]) const -> std::string_view;
	[[nodiscard]] auto slider_fraction_at(const Rows& t_rows, SliderKind t_slider, float t_x) const -> float;
	auto apply_slider(SliderKind t_slider, float t_fraction) -> void;

	[[nodiscard]] auto segment_width(ChoiceKind t_choice, u32 t_option) const -> float;
	[[nodiscard]] auto segmented_width(ChoiceKind t_choice) const -> float;
	[[nodiscard]] auto caret_fits(float t_width) const -> bool;
	[[nodiscard]] auto segmented_rect(const Rows& t_rows, ChoiceKind t_choice) const -> Rect;
	[[nodiscard]] auto segment_rect(Rect t_control, ChoiceKind t_choice, u32 t_option) const -> Rect;
	[[nodiscard]] auto segment_at(const Rows& t_rows, ChoiceKind t_choice, Vec2 t_point) const -> std::optional<u32>;

	[[nodiscard]] auto stepper_minus(Rect t_stepper) const -> Rect;
	[[nodiscard]] auto stepper_plus(Rect t_stepper) const -> Rect;
	[[nodiscard]] auto button_rect(const Rows& t_rows, PageButton t_button) const -> Rect;

	[[nodiscard]] auto accent_options(Color (&t_colors)[K_MAX_ACCENTS]) const -> u32;
	[[nodiscard]] auto accent_swatch(Rect t_block, u32 t_index) const -> Rect;
	[[nodiscard]] auto chosen_accent() const -> std::optional<u32>;
	[[nodiscard]] auto banner_pills(Rect t_face, bool t_custom) const -> BannerPills;
	[[nodiscard]] auto font_search_rect(Rect t_box) const -> Rect;
	[[nodiscard]] auto font_list_rect(Rect t_box) const -> Rect;
	[[nodiscard]] auto font_scroll(Rect t_box) const -> ScrollGeometry;
	[[nodiscard]] auto font_item_rect(Rect t_box, u32 t_position) const -> Rect;
	[[nodiscard]] auto font_at(Rect t_box, Vec2 t_point) const -> std::optional<u32>;
	[[nodiscard]] auto font_box(const Layout& t_layout, const Rows& t_rows) const -> std::optional<Rect>;
	[[nodiscard]] auto caret_field_rect(const Rows& t_rows) const -> Rect;
	[[nodiscard]] auto border_sample() const -> const Account&;
	[[nodiscard]] auto demo_game() const -> const Game*;

	[[nodiscard]] auto nav_hit(const Layout& t_layout, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto block_hit(const Rows& t_rows, const RowSpec& t_spec, Rect t_block, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto row_hit(const Rows& t_rows, u32 t_row, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto hit_at(const Layout& t_layout, const Rows& t_rows, Vec2 t_point) const -> Hit;
	[[nodiscard]] auto is_dragging() const -> bool;
	[[nodiscard]] auto is_pointer_live() const -> bool;
	[[nodiscard]] auto is_hovered(Hit t_hit) const -> bool;
	[[nodiscard]] auto is_tile_chosen(TileGroup t_group, u32 t_tile) const -> bool;

	auto select_section(SettingsSection t_section) -> void;
	auto jump_to_row(u32 t_row) -> void;
	auto refresh_search() -> void;
	auto clear_search() -> void;
	auto focus_search() -> void;
	auto toggle_accent_picker(const Rows& t_rows) -> void;

	[[nodiscard]] auto can_reset(ResettableSetting t_setting) const -> bool;
	auto reset_to_default(ResettableSetting t_setting) -> void;

	auto load_fonts(std::string_view t_file) -> bool;
	[[nodiscard]] auto font_sample(u32 t_item) -> const Font*;
	auto trim_font_samples() -> void;
	auto reveal_chosen_font(Rect t_box) -> void;
	auto start_font_scan() -> void;
	auto take_font_scan() -> void;
	auto refresh_font_matches() -> void;
	auto choose_font(u32 t_index) -> void;
	auto restore_font() -> void;
	auto restore_font_size(float Settings::* t_size) -> void;
	auto step_font_size(Rect Rows::* t_row, float t_step) -> void;
	auto select_theme(ThemeKind t_theme) -> void;
	auto pull_picked_color() -> void;
	auto handle_click(const Rows& t_rows, Hit t_hit) -> void;

	auto update_caret_sample(float t_delta_seconds) -> void;
	auto update_motion_demo(float t_delta_seconds) -> void;
	auto advance_caret_sample() -> void;
	[[nodiscard]] auto caret_sample_wait() const -> float;
	auto update_hover(float t_delta_seconds, const Layout& t_layout, const Rows& t_rows) -> void;

	auto draw_nav(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void;
	auto draw_search(DrawList* t_draw_list, const Layout& t_layout, u8 t_alpha) -> void;
	auto draw_header(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void;
	auto draw_hero(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void;
	auto draw_headings(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) const -> void;
	auto draw_highlighted(DrawList* t_draw_list, const Font& t_font, Vec2 t_baseline, std::string_view t_text, float t_room, Color t_color, u8 t_alpha) const -> void;
	auto draw_row_label(DrawList* t_draw_list, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void;
	auto draw_segmented(DrawList* t_draw_list, Rect t_control, ChoiceKind t_choice, u8 t_alpha) const -> void;
	auto draw_segmented_marker(DrawList* t_draw_list, Rect t_control, ChoiceKind t_choice, float t_shown, u8 t_alpha) const -> void;
	auto draw_segment_label(DrawList* t_draw_list, Rect t_segment, std::string_view t_label, bool t_lit, u8 t_alpha) const -> void;
	auto draw_stepper(DrawList* t_draw_list, Rect t_stepper, Rect Rows::* t_row, u8 t_alpha) const -> void;
	auto draw_page_button(DrawList* t_draw_list, const Rows& t_rows, PageButton t_button, u8 t_alpha) const -> void;
	auto draw_control(DrawList* t_draw_list, const Rows& t_rows, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void;
	auto draw_reset(DrawList* t_draw_list, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) const -> void;
	auto draw_theme_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_accent_swatches(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_pattern_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_banner_tiles(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_font_box(DrawList* t_draw_list, Rect t_box, u8 t_alpha) -> void;
	auto draw_caret_block(DrawList* t_draw_list, const Rows& t_rows, u8 t_alpha) -> void;
	auto draw_glass_demo(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_motion_demo(DrawList* t_draw_list, Rect t_block, u8 t_alpha) const -> void;
	auto draw_rank_tiles(DrawList* t_draw_list, Rect t_block, RowBlock t_kind, u8 t_alpha) const -> void;
	auto draw_riot_client_block(DrawList* t_draw_list, const Rows& t_rows, Rect t_block, u8 t_alpha) const -> void;
	auto draw_block(DrawList* t_draw_list, const Rows& t_rows, const RowSpec& t_spec, const RowParts& t_parts, u8 t_alpha) -> void;
	auto draw_rows(DrawList* t_draw_list, const Layout& t_layout, const Rows& t_rows, u8 t_alpha) -> void;

	Settings*          m_settings;
	const Library*     m_library;
	const LibraryView* m_library_view;
	Fonts*             m_fonts;
	Renderer*          m_renderer;
	const os::Window*  m_window;
	const Assets*      m_assets;
	CommandQueue*      m_commands;

	bool            m_open              = false;
	bool            m_pressed_inside    = false;
	float           m_open_amount       = 0.0f;
	SettingsSection m_section           = SettingsSection::APPEARANCE;
	float           m_section_indicator = 0.0f;
	Hit             m_hovered;

	InstalledFonts                      m_installed_fonts;
	std::future<InstalledFonts>         m_font_scan;
	std::unordered_map<u32, FontSample> m_font_samples;
	u32                                 m_font_sample_loads  = 0;
	bool                                m_font_list_revealed = false;
	Scrollable                          m_font_scroll;
	TextInput                           m_font_query;
	std::string                         m_applied_font_query;
	std::vector<u32>                    m_font_matches;

	ColorPicker     m_color_picker;
	Scrollable      m_rows_scroll;
	Tooltip         m_tooltip;
	TextInput       m_search;
	char            m_applied_query[K_TEXT_INPUT_CAPACITY]{};
	TextInput       m_caret_sample;
	u32             m_caret_sample_typed = 0;
	CaretSampleStep m_caret_sample_step  = CaretSampleStep::RESTING;
	float           m_caret_sample_clock = 0.0f;

	EnumArray<SliderKind, Draggable>               m_slider_drags{};
	EnumArray<SliderKind, float>                   m_slider_shown{};
	EnumArray<SliderKind, float>                   m_slider_hover{};
	EnumArray<ChoiceKind, float>                   m_choice_shown{};
	EnumArray<TileGroup, float[K_MAX_GROUP_TILES]> m_tile_lit{};
	float                                          m_toggles_shown[K_TOGGLE_COUNT]{};
	float                                          m_row_reveal[K_MAX_ROWS]{};
	float                                          m_font_size_shown           = 0.0f;
	float                                          m_secondary_font_size_shown = 0.0f;
	EnumArray<ResettableSetting, float>            m_reset_visible{};
	EnumArray<ResettableSetting, float>            m_reset_spin{};
	std::optional<u32>                             m_flash_row;
	float                                          m_flash          = 0.0f;
	u32                                            m_motion_step    = 0;
	float                                          m_motion_clock   = 0.0f;
	float                                          m_motion_segment = 0.0f;
	float                                          m_motion_switch  = 0.0f;
	float                                          m_motion_value   = 0.0f;
	Account                                        m_border_sample;
};
