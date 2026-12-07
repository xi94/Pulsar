#include "os/tray.h"

#include <algorithm>
#include <array>
#include <chrono>
#include <cmath>
#include <cwchar>
#include <iterator>
#include <memory>
#include <numbers>
#include <optional>
#include <ranges>
#include <span>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

#include <Windows.h>
#include <d2d1.h>
#include <dwrite.h>
#include <dwrite_1.h>
#include <shellapi.h>
#include <shellscalingapi.h>
#include <timeapi.h>
#include <wrl/client.h>

#include "core/account_stats.h"
#include "core/animation.h"
#include "core/app_identity.h"
#include "core/caret.h"
#include "core/debug_log.h"
#include "core/enum_array.h"
#include "core/regions.h"
#include "core/str.h"
#include "core/text_editor.h"
#include "os/win32/win32.h"
#include "stb/stb_image.h"

using Microsoft::WRL::ComPtr;

namespace {
constexpr const char* K_LOG_CATEGORY = "tray";

constexpr UINT     K_TRAY_CALLBACK_MESSAGE      = WM_APP + 1;
constexpr UINT_PTR K_TRAY_ICON_ID               = 1;
constexpr UINT_PTR K_ADD_ICON_RETRY_TIMER       = 1;
constexpr UINT     K_ADD_ICON_RETRY_INTERVAL_MS = 1000;
constexpr u32      K_MAX_ADD_ICON_ATTEMPTS      = 10;

constexpr UINT_PTR K_ANIMATION_TIMER   = 1;
constexpr UINT_PTR K_WATCH_TIMER       = 3;
constexpr UINT_PTR K_TOAST_TIMER       = 4;
constexpr UINT_PTR K_CARET_TIMER       = 5;
constexpr UINT     K_ANIMATION_TICK_MS = 10;
constexpr UINT     K_FINE_TIMER_MS     = 1;
constexpr UINT     K_WATCH_INTERVAL_MS = 50;
constexpr UINT     K_TOAST_TICK_MS     = 10;

constexpr float K_LOCKED_ICON_OPACITY = 0.55f;

constexpr float K_REFERENCE_DPI        = 96.0f;
constexpr float K_SURFACE_RADIUS       = 6.0f;
constexpr float K_SHADOW_MARGIN        = 16.0f;
constexpr float K_SHADOW_DROP          = 3.0f;
constexpr float K_SHADOW_ALPHA         = 0.28f;
constexpr u32   K_SHADOW_LAYERS        = 12;
constexpr float K_HOVER_EASE_RATE      = 20.0f;
constexpr float K_SETTLED              = 0.005f;
constexpr float K_HAIRLINE_ALPHA       = 0.55f;
constexpr float K_LIGHT_HAIRLINE_ALPHA = 0.8f;
constexpr float K_LIGHT_BACKGROUND     = 0.5f;
constexpr float K_SHINE_ALPHA          = 0.07f;
constexpr Color K_SHINE_COLOR{255, 255, 255, 255};

constexpr float K_PANEL_PADDING         = 6.0f;
constexpr float K_ROW_HEIGHT            = 28.0f;
constexpr float K_ROW_RADIUS            = 4.0f;
constexpr float K_ROW_INSET             = 9.0f;
constexpr float K_ICON_SIZE             = 18.0f;
constexpr float K_ICON_RADIUS           = 4.0f;
constexpr float K_GLYPH_SIZE            = 15.0f;
constexpr float K_CHEVRON_SIZE          = 13.0f;
constexpr float K_ICON_GAP              = 9.0f;
constexpr float K_BUTTON_LIFT           = 0.14f;
constexpr float K_BODY_SIZE             = 13.0f;
constexpr float K_CAPTION_SIZE          = 12.0f;
constexpr float K_CAPS_SIZE             = 10.5f;
constexpr float K_HERO_TITLE_SIZE       = 15.0f;
constexpr float K_MENU_IN_SECONDS       = 0.1f;
constexpr float K_LONGEST_FRAME_SECONDS = 0.05f;
constexpr float K_MEASURE_WIDTH         = 4096.0f;
constexpr float K_MEASURE_HEIGHT        = 256.0f;

constexpr float K_RAIL_WIDTH         = 56.0f;
constexpr float K_PANEL_WIDTH        = 404.0f;
constexpr float K_BODY_WIDTH         = 348.0f;
constexpr float K_MIN_PANEL_HEIGHT   = 168.0f;
constexpr float K_MAX_PANEL_HEIGHT   = 560.0f;
constexpr float K_HEIGHT_EASE_RATE   = 16.0f;
constexpr float K_RAIL_TOP           = 12.0f;
constexpr float K_RAIL_BOTTOM        = 8.0f;
constexpr float K_TILE_SIZE          = 38.0f;
constexpr float K_RAIL_GAP           = 4.0f;
constexpr float K_RAIL_SPACER_MIN    = 40.0f;
constexpr float K_TILE_ICON_SIZE     = 22.0f;
constexpr float K_TILE_IDLE_OPACITY  = 0.62f;
constexpr float K_TILE_HOVER_ALPHA   = 0.04f;
constexpr float K_TILE_CHOSEN_ALPHA  = 0.09f;
constexpr float K_TOOL_WIDTH         = 34.0f;
constexpr float K_TOOL_HEIGHT        = 30.0f;
constexpr float K_TOOL_HOVER_ALPHA   = 0.06f;
constexpr float K_DANGER_HOVER_ALPHA = 0.1f;
constexpr float K_MARKER_WIDTH       = 3.0f;
constexpr float K_MARKER_HEIGHT      = 18.0f;
constexpr float K_MARKER_RADIUS      = 2.0f;
constexpr float K_DEGREES_PER_TURN   = 360.0f;
constexpr float K_MARKER_EASE_RATE   = 12.0f;
constexpr float K_TIP_DELAY_SECONDS  = 0.35f;
constexpr float K_TIP_EASE_RATE      = 18.0f;
constexpr float K_TIP_HEIGHT         = 24.0f;
constexpr float K_TIP_PADDING        = 8.0f;
constexpr float K_TIP_RADIUS         = 4.0f;
constexpr float K_TIP_GAP            = 8.0f;
constexpr float K_TIP_SLIDE          = 4.0f;
constexpr float K_TIP_SHADOW         = 0.6f;

constexpr float K_HERO_HEIGHT            = 92.0f;
constexpr float K_HERO_INSET             = 14.0f;
constexpr float K_HERO_TITLE_BOTTOM      = 9.0f;
constexpr float K_HERO_TITLE_HEIGHT      = 22.0f;
constexpr float K_HERO_WASH_ALPHA        = 0.15f;
constexpr float K_HERO_FADE_MIDDLE       = 0.55f;
constexpr float K_HERO_FADE_MIDDLE_ALPHA = 0.55f;
constexpr float K_HERO_SHADOW_ALPHA      = 0.6f;
constexpr float K_HERO_SHADOW_DROP       = 1.0f;
constexpr u32   K_BLUR_DIVISOR           = 8;
constexpr float K_GLASS_TINT_ALPHA       = 0.78f;
constexpr float K_ADD_BUTTON_MARGIN      = 12.0f;
constexpr float K_LIST_TOP               = 2.0f;
constexpr u32   K_MOST_SHOWN_ACCOUNTS    = 5;
constexpr float K_FORM_PADDING           = 14.0f;
constexpr float K_LOCKED_INSET           = 24.0f;
constexpr float K_OPTION_HOVER_ALPHA     = 0.16f;
constexpr float K_OPTION_CHOSEN_ALPHA    = 0.12f;
constexpr float K_CAPS_TRACKING          = 1.05f;
constexpr float K_TIER_TRACKING          = 0.84f;

constexpr float K_ACCOUNT_ROW_HEIGHT    = 52.0f;
constexpr float K_ACCOUNT_LINE_GAP      = 1.0f;
constexpr float K_ACCOUNT_TEXT_INSET    = 14.0f;
constexpr float K_NAME_LINE_HEIGHT      = 18.0f;
constexpr float K_DETAIL_LINE_HEIGHT    = 18.0f;
constexpr float K_ACCOUNT_HOVER_ALPHA   = 0.06f;
constexpr float K_ROW_BUTTON_HOVER      = 0.08f;
constexpr float K_ROW_BUTTON_GLYPH_SIZE = 14.0f;
constexpr float K_NOTE_GAP              = 6.0f;
constexpr float K_DETAIL_GAP            = 5.0f;
constexpr float K_AVATAR_SIZE           = 30.0f;
constexpr float K_AVATAR_SLOT           = 62.0f;
constexpr float K_AVATAR_SLOT_INSET     = 4.0f;
constexpr float K_AVATAR_TEXT_GAP       = 4.0f;
constexpr float K_REGION_INSET          = 12.0f;
constexpr float K_REGION_MIN_WIDTH      = 34.0f;
constexpr float K_REGION_GAP            = 8.0f;
constexpr float K_ROW_RULE_LEFT         = 66.0f;
constexpr float K_ROW_RULE_RIGHT        = 10.0f;
constexpr float K_ROW_RULE_ALPHA        = 0.7f;
constexpr float K_BLANK_AVATAR_OPACITY  = 0.55f;
constexpr float K_CREST_SIZE            = 16.0f;
constexpr float K_UNRANKED_OPACITY      = 0.5f;
constexpr float K_SKELETON_WIDTH        = 70.0f;
constexpr float K_SKELETON_HEIGHT       = 8.0f;
constexpr float K_SKELETON_ALPHA        = 0.08f;
constexpr float K_SHIMMER_ALPHA         = 0.1f;
constexpr float K_SHIMMER_WIDTH         = 0.45f;
constexpr float K_SHIMMER_SECONDS       = 1.3f;
constexpr float K_DRAG_THRESHOLD        = 4.0f;

constexpr float K_FORM_HEADER_HEIGHT    = 44.0f;
constexpr float K_FORM_BACK_SIZE        = 26.0f;
constexpr float K_FORM_LABEL_HEIGHT     = 18.0f;
constexpr float K_FORM_FIELD_HEIGHT     = 32.0f;
constexpr float K_FORM_FIELD_RADIUS     = 4.0f;
constexpr float K_FORM_FIELD_PADDING    = 10.0f;
constexpr float K_FORM_FIELD_FILL       = 0.04f;
constexpr float K_FORM_COLUMN_GAP       = 10.0f;
constexpr float K_FORM_ROW_GAP          = 10.0f;
constexpr float K_FORM_REVEAL_SIZE      = 24.0f;
constexpr float K_FORM_HASH_WIDTH       = 18.0f;
constexpr float K_FORM_TAG_WIDTH        = 66.0f;
constexpr float K_FORM_NAME_MAX_WIDTH   = 200.0f;
constexpr float K_FORM_SEGMENT_INSET    = 3.0f;
constexpr float K_FORM_SEGMENT_RADIUS   = 3.0f;
constexpr float K_FORM_SEGMENT_WASH     = 0.08f;
constexpr float K_FORM_HASH_TINT        = 0.6f;
constexpr float K_FORM_TILE_HEIGHT      = 38.0f;
constexpr float K_FORM_TILE_PADDING     = 10.0f;
constexpr float K_FORM_TILE_ICON_GAP    = 8.0f;
constexpr float K_FORM_TILE_GAP         = 6.0f;
constexpr float K_FORM_TILE_TINT        = 0.12f;
constexpr float K_FORM_TILE_FADED_ICON  = 0.5f;
constexpr float K_FORM_TILE_BORDER_TINT = 0.7f;
constexpr float K_FORM_GHOST_ALPHA      = 0.08f;
constexpr float K_FORM_GHOST_HOVER      = 0.07f;
constexpr float K_FORM_BUTTON_HEIGHT    = 30.0f;
constexpr float K_FORM_BUTTON_PADDING   = 14.0f;
constexpr float K_FORM_BUTTON_GAP       = 8.0f;
constexpr float K_FORM_BUTTON_RADIUS    = 4.0f;
constexpr float K_REGION_ROW_HEIGHT     = 26.0f;
constexpr usize K_REGION_ROWS_SHOWN     = 7;
constexpr float K_REGION_LIST_WIDTH     = 220.0f;
constexpr float K_REGION_LIST_GAP       = 4.0f;

constexpr float             K_TEXT_LINE_HEIGHT         = 18.0f;
constexpr float             K_TEXT_CLIP_BLEED          = 2.0f;
constexpr float             K_SELECTION_ALPHA          = 0.27f;
constexpr float             K_UNDERLINE_CARET_HEIGHT   = 2.0f;
constexpr std::wstring_view K_END_OF_TEXT_CELL         = L"0";
constexpr float             K_KEYCAP_PADDING           = 5.0f;
constexpr float             K_KEYCAP_RADIUS            = 3.0f;
constexpr float             K_KEYCAP_LIP               = 1.0f;
constexpr float             K_KEYCAP_GAP               = 3.0f;
constexpr float             K_KEYCAP_HEIGHT            = 19.0f;
constexpr float             K_KEYCAP_INK_MIX           = 0.5f;
constexpr float             K_KEYCAP_TEXT_SIZE         = 11.0f;
constexpr float             K_DISABLED_KEYCAP_ALPHA    = 0.5f;
constexpr float             K_POPUP_MIN_WIDTH          = 180.0f;
constexpr float             K_POPUP_PADDING            = 4.0f;
constexpr float             K_POPUP_RADIUS             = 6.0f;
constexpr float             K_POPUP_ITEM_HEIGHT        = 28.0f;
constexpr float             K_POPUP_ITEM_RADIUS        = 4.0f;
constexpr float             K_POPUP_LABEL_INSET        = 10.0f;
constexpr float             K_POPUP_SHORTCUT_GAP       = 24.0f;
constexpr float             K_POPUP_HOVER_ALPHA        = 0.08f;
constexpr float             K_POPUP_ICON_SIZE          = 16.0f;
constexpr float             K_POPUP_ICON_GAP           = 10.0f;
constexpr float             K_POPUP_SEPARATOR_SPACE    = 9.0f;
constexpr float             K_POPUP_DANGER_ALPHA       = 0.13f;
constexpr float             K_CONFIRM_SECONDS          = 3.0f;
constexpr float             K_CONFIRM_BAR_DROP         = 8.0f;
constexpr float             K_CONFIRM_BAR_HEIGHT       = 1.5f;
constexpr float             K_ADD_BUTTON_HEIGHT        = 26.0f;
constexpr float             K_ADD_BUTTON_PADDING_LEFT  = 8.0f;
constexpr float             K_ADD_BUTTON_PADDING_RIGHT = 10.0f;
constexpr float             K_ADD_BUTTON_GLYPH_SIZE    = 13.0f;
constexpr float             K_ADD_BUTTON_GAP           = 5.0f;
constexpr float             K_ADD_BUTTON_HOVER_ALPHA   = 0.07f;
constexpr float             K_ROW_SHIFT_EASE_RATE      = 18.0f;
constexpr float             K_ROW_LIFT_EASE_RATE       = 16.0f;

constexpr float K_SPIN_SECONDS = 0.9f;

constexpr float K_FIELD_HEIGHT        = 34.0f;
constexpr float K_FIELD_RADIUS        = 4.0f;
constexpr float K_FIELD_PADDING       = 11.0f;
constexpr float K_FIELD_FILL_ALPHA    = 0.04f;
constexpr float K_FIELD_GLOW_WIDTH    = 3.0f;
constexpr float K_FIELD_GLOW_ALPHA    = 0.16f;
constexpr float K_FIELD_SUBMIT_SIZE   = 26.0f;
constexpr float K_FIELD_SUBMIT_RADIUS = 3.0f;
constexpr float K_FIELD_IDLE_SUBMIT   = 0.09f;
constexpr float K_FIELD_HINT_GAP      = 8.0f;
constexpr float K_FIELD_HINT_HEIGHT   = 16.0f;
constexpr float K_PASSWORD_ROW_HEIGHT = K_FIELD_HEIGHT + K_FIELD_HINT_GAP + K_FIELD_HINT_HEIGHT;
constexpr float K_HEADING_TITLE       = 22.0f;
constexpr float K_HEADING_CAPTION     = 18.0f;
constexpr float K_HEADING_GAP         = 12.0f;
constexpr float K_HEADING_ROW_HEIGHT  = K_HEADING_TITLE + K_HEADING_CAPTION + K_HEADING_GAP;
constexpr float K_LOCK_MARK_ALPHA     = 0.06f;
constexpr float K_CARET_WIDTH         = 1.5f;
constexpr float K_CARET_BLINK_SECONDS = 0.53f;
constexpr float K_SHAKE_SECONDS       = 0.4f;
constexpr float K_SHAKE_DISTANCE      = 6.0f;
constexpr float K_SHAKE_TURNS         = 3.0f;
constexpr usize K_UTF8_MAX_BYTES      = 4;

constexpr float K_CHEVRON_LEFT_DEGREES = 180.0f;
constexpr float K_CHEVRON_DOWN_DEGREES = 90.0f;
constexpr float K_CHEVRON_UP_DEGREES   = 270.0f;

constexpr float K_SCROLL_GUTTER         = 6.0f;
constexpr float K_SCROLLBAR_INSET       = 2.0f;
constexpr float K_SCROLLBAR_THIN        = 2.0f;
constexpr float K_SCROLLBAR_WIDE        = 6.0f;
constexpr float K_MIN_THUMB_HEIGHT      = 24.0f;
constexpr float K_THUMB_HOVER_STRENGTH  = 0.3f;
constexpr float K_PIXELS_PER_NOTCH      = 48.0f;
constexpr float K_SCROLL_EASE_RATE      = 16.0f;
constexpr float K_SCROLL_SETTLED        = 0.25f;
constexpr float K_SCROLLBAR_GROW_RATE   = 18.0f;
constexpr float K_SCROLLBAR_SHRINK_RATE = 9.0f;
constexpr float K_SCROLL_AWAKE_SECONDS  = 0.9f;
constexpr float K_RELEASE_LINGER        = 0.35f;
constexpr float K_EDGE_SHADOW_HEIGHT    = 14.0f;
constexpr float K_EDGE_SHADOW_ALPHA     = 0.35f;
constexpr float K_EDGE_SHADOW_TRAVEL    = 24.0f;

constexpr float K_TOAST_MARGIN             = 12.0f;
constexpr float K_TOAST_WIDTH              = 300.0f;
constexpr float K_TOAST_PADDING            = 14.0f;
constexpr float K_TOAST_ART_HEIGHT         = 66.0f;
constexpr float K_TOAST_BAR_GAP            = 4.0f;
constexpr float K_TOAST_SUMMARY_HEIGHT     = K_TOAST_ART_HEIGHT + K_TOAST_BAR_GAP;
constexpr float K_TOAST_NAME_HEIGHT        = 20.0f;
constexpr float K_TOAST_LINE_GAP           = 1.0f;
constexpr float K_TOAST_STEP_HEIGHT        = 18.0f;
constexpr float K_TOAST_RADIUS             = 6.0f;
constexpr float K_TOAST_AVATAR_SIZE        = 40.0f;
constexpr float K_TOAST_GAME_AVATAR_RADIUS = 4.0f;
constexpr float K_TOAST_RING_GAP           = 3.0f;
constexpr float K_TOAST_RING_WIDTH         = 1.5f;
constexpr float K_TOAST_RING_ALPHA         = 0.9f;
constexpr float K_TOAST_AVATAR_GAP         = 12.0f;
constexpr float K_TOAST_TEXT_INSET         = K_TOAST_PADDING + K_TOAST_AVATAR_SIZE + K_TOAST_RING_GAP * 2.0f + K_TOAST_AVATAR_GAP;
constexpr float K_TOAST_TAG_GAP            = 2.0f;
constexpr float K_TOAST_STATUS_GLYPH_SIZE  = 12.0f;
constexpr float K_TOAST_STATUS_GAP         = 5.0f;
constexpr float K_TOAST_ART_SOLID          = 0.34f;
constexpr float K_TOAST_ART_MIDDLE         = 0.72f;
constexpr float K_TOAST_ART_MIDDLE_ALPHA   = 0.55f;
constexpr float K_TOAST_ART_EDGE_ALPHA     = 0.15f;
constexpr float K_TOAST_ART_FLOOR          = 0.6f;
constexpr float K_TOAST_BAR_HEIGHT         = 2.0f;
constexpr float K_TOAST_BAR_TRACK_ALPHA    = 0.09f;
constexpr float K_TOAST_GLOW_BLUR          = 6.0f;
constexpr u32   K_TOAST_GLOW_LAYERS        = 6;
constexpr float K_TOAST_GLOW_ALPHA         = 0.24f;
constexpr float K_TOAST_SHEEN_SHARE        = 0.35f;
constexpr float K_TOAST_SHEEN_ALPHA        = 0.55f;
constexpr float K_TOAST_SHEEN_SECONDS      = 1.6f;
constexpr float K_TOAST_STEP_REACH         = 0.85f;
constexpr float K_TOAST_STEP_SECONDS       = 2.5f;
constexpr float K_TOAST_FILL_EASE_RATE     = 8.0f;
constexpr float K_TOAST_DETAILS_PADDING    = 14.0f;
constexpr float K_TOAST_MESSAGE_MAX        = 48.0f;
constexpr float K_TOAST_BUTTON_GAP         = 10.0f;
constexpr float K_TOAST_BUTTON_HEIGHT      = 24.0f;
constexpr float K_TOAST_BUTTON_PADDING     = 11.0f;
constexpr float K_TOAST_BUTTON_SPACING     = 6.0f;
constexpr float K_TOAST_BUTTON_RADIUS      = 4.0f;
constexpr float K_TOAST_NAME_SIZE          = 14.0f;
constexpr float K_TOAST_TEXT_SIZE          = 12.0f;
constexpr float K_TOAST_MESSAGE_SIZE       = 12.0f;
constexpr float K_TOAST_GHOST_ALPHA        = 0.08f;
constexpr float K_TOAST_GHOST_HOVER        = 0.07f;
constexpr float K_TOAST_SLIDE              = 14.0f;
constexpr float K_TOAST_IN_SECONDS         = 0.22f;
constexpr float K_TOAST_GROW_SECONDS       = 0.22f;
constexpr float K_TOAST_DONE_SECONDS       = 0.25f;
constexpr float K_TOAST_RAISE_SECONDS      = 0.5f;
constexpr float K_TOAST_SUCCESS_SECONDS    = 2.0f;
constexpr float K_TOAST_ERROR_SECONDS      = 5.0f;

enum class ToastHit : u8 {
	RETRY,
	OPEN,
	BODY,
	COUNT,
};

constexpr const wchar_t* K_FONT_FAMILIES[]{L"Segoe UI Variable Text", L"Segoe UI"};
constexpr const wchar_t* K_RETRY_LABEL    = L"Try again";
constexpr const wchar_t* K_UPDATE_LABEL   = L"Update available";
constexpr const wchar_t* K_UPDATING_LABEL = L"Updating";

constexpr std::wstring_view K_NEW_ACCOUNT_TITLE = L"New account";
constexpr std::wstring_view K_ESCAPE_HINT       = L"Esc to cancel";
constexpr std::wstring_view K_REGION_LABEL      = L"Region";
constexpr std::wstring_view K_SHOW_IN_LABEL     = L"Show in";
constexpr std::wstring_view K_SAVE_LABEL        = L"Save";
constexpr std::wstring_view K_CANCEL_LABEL      = L"Cancel";
constexpr std::wstring_view K_ADD_LABEL         = L"Add";
constexpr std::wstring_view K_NO_ACCOUNTS_LABEL = L"No accounts yet";

constexpr std::wstring_view K_PASSWORD_PLACEHOLDER = L"Master password";
constexpr std::wstring_view K_LOCKED_TITLE         = L"Vault locked";
constexpr std::wstring_view K_LOCKED_CAPTION       = L"Enter your master password to see your accounts.";
constexpr std::wstring_view K_UNLOCK_HINT          = L"Enter to unlock";
constexpr std::wstring_view K_WRONG_PASSWORD_HINT  = L"That password didn't unlock the vault";

enum class RowKind : u8 {
	GAME,
	ACCOUNT,
	ACTION,
	OPTION,
	NOTE,
	HEADING,
	PASSWORD,
};

enum class Glyph : u8 {
	NONE,
	OPEN,
	LOCK,
	POWER,
	CHEVRON,
	CHECK_CIRCLE,
	ALERT_CIRCLE,
	REFRESH,
	DOWNLOAD,
	ADD,
	EDIT,
	EYE,
	EYE_OFF,
	TRASH,
	COPY,
	KEY,
	ARROW,
};

struct Row {
	RowKind              kind = RowKind::NOTE;
	std::wstring         label;
	std::wstring         detail;
	std::wstring         note;
	Glyph                glyph = Glyph::NONE;
	std::optional<u32>   item;
	std::optional<u32>   icon;
	os::TrayEventType    action       = os::TrayEventType::NONE;
	bool                 destructive  = false;
	bool                 blank_avatar = false;
	bool                 looking_up   = false;
	std::optional<u32>   avatar;
	std::optional<u32>   crest;
	bool                 unranked = false;
	std::wstring         tier;
	std::wstring         points;
	std::optional<Color> tier_color;
	std::optional<u32>   frame;
	float                frame_width_per_icon  = 0.0f;
	float                frame_center_from_top = 0.0f;
	float                tier_width            = 0.0f;
	float                chosen                = 0.0f;
	u64                  id                    = 0;
	float                offset                = 0.0f;
	float                detail_width          = 0.0f;
	float                top                   = 0.0f;
	float                height                = 0.0f;
	float                hover                 = 0.0f;
};

struct TextFormats {
	ComPtr<IDWriteTextFormat> body;
	ComPtr<IDWriteTextFormat> strong;
	ComPtr<IDWriteTextFormat> caption;
	ComPtr<IDWriteTextFormat> count;
	ComPtr<IDWriteTextFormat> caps;
	ComPtr<IDWriteTextFormat> hero_title;
	ComPtr<IDWriteTextFormat> button;
	ComPtr<IDWriteTextFormat> message;
	ComPtr<IDWriteTextFormat> toast_text;
	ComPtr<IDWriteTextFormat> toast_title;
	ComPtr<IDWriteTextFormat> keycap;
};

struct Canvas {
	HDC                         dc       = nullptr;
	HBITMAP                     pixels   = nullptr;
	HGDIOBJ                     replaced = nullptr;
	SIZE                        size{};
	ComPtr<ID2D1DCRenderTarget> target;
};

struct Scroll {
	float                offset    = 0.0f;
	float                target    = 0.0f;
	float                thickness = 0.0f;
	float                awake     = 0.0f;
	std::optional<float> grab;
	bool                 over_bar   = false;
	bool                 over_thumb = false;
	bool                 was_held   = false;
};

struct Panel {
	std::vector<Row>   rows;
	D2D1_RECT_F        frame{};
	float              height         = 0.0f;
	float              content_height = 0.0f;
	float              gutter         = 0.0f;
	Scroll             scroll;
	std::optional<u32> hot;
	std::optional<u32> selected;
};

[[nodiscard]] auto max_scroll(const Panel& t_panel) -> float
{
	return t_panel.content_height - t_panel.height;
}

auto fit_rows(Panel* t_panel, float t_height) -> void
{
	const float most = std::max(0.0f, t_panel->content_height - t_height);

	t_panel->height        = t_height;
	t_panel->gutter        = most > 0.0f ? K_SCROLL_GUTTER : 0.0f;
	t_panel->scroll.target = std::clamp(t_panel->scroll.target, 0.0f, most);
	t_panel->scroll.offset = std::clamp(t_panel->scroll.offset, 0.0f, most);
}

struct ShownRow {
	u64   id;
	float top;
	float hover;
};

[[nodiscard]] auto shown_rows(const Panel& t_panel) -> std::vector<ShownRow>
{
	std::vector<ShownRow> shown;

	for (const Row& row : t_panel.rows) {
		if (row.kind == RowKind::ACCOUNT) {
			shown.push_back(ShownRow{.id = row.id, .top = row.top + row.offset, .hover = row.hover});
		}
	}

	return shown;
}

auto slide_from(Panel* t_panel, std::span<const ShownRow> t_before) -> void
{
	for (Row& row : t_panel->rows) {
		const auto was = std::ranges::find(t_before, row.id, &ShownRow::id);
		if (row.kind != RowKind::ACCOUNT || was == t_before.end()) continue;

		row.offset = was->top - row.top;
		row.hover  = was->hover;
	}
}

[[nodiscard]] auto track_rect(const Panel& t_panel) -> D2D1_RECT_F
{
	const float right = t_panel.frame.right - t_panel.frame.left - K_SCROLLBAR_INSET;

	return D2D1::RectF(right - K_SCROLLBAR_WIDE, K_PANEL_PADDING, right, t_panel.height - K_PANEL_PADDING);
}

[[nodiscard]] auto thumb_rect(const Panel& t_panel) -> D2D1_RECT_F
{
	const D2D1_RECT_F track  = track_rect(t_panel);
	const float       length = track.bottom - track.top;
	const float       size   = std::max(length * t_panel.height / t_panel.content_height, K_MIN_THUMB_HEIGHT);
	const float       top    = track.top + (length - size) * t_panel.scroll.offset / max_scroll(t_panel);

	return D2D1::RectF(track.left, top, track.right, top + size);
}

auto step_scroll(Scroll* t_scroll, float t_seconds) -> bool
{
	t_scroll->offset += (t_scroll->target - t_scroll->offset) * (1.0f - std::exp(-K_SCROLL_EASE_RATE * t_seconds));

	if (std::abs(t_scroll->target - t_scroll->offset) < K_SCROLL_SETTLED) {
		t_scroll->offset = t_scroll->target;
	}

	const bool held = t_scroll->over_bar || t_scroll->grab;
	if (t_scroll->was_held && !held) {
		t_scroll->awake = std::max(t_scroll->awake, K_RELEASE_LINGER);
	}

	t_scroll->was_held = held;
	t_scroll->awake    = std::max(0.0f, t_scroll->awake - t_seconds);

	const bool  active = held || t_scroll->awake > 0.0f;
	const float wide   = active ? 1.0f : 0.0f;
	const float rate   = active ? K_SCROLLBAR_GROW_RATE : K_SCROLLBAR_SHRINK_RATE;
	t_scroll->thickness += (wide - t_scroll->thickness) * (1.0f - std::exp(-rate * t_seconds));

	if (std::abs(wide - t_scroll->thickness) < K_SETTLED) {
		t_scroll->thickness = wide;
	}

	return t_scroll->offset != t_scroll->target || t_scroll->thickness != wide || t_scroll->awake > 0.0f;
}

struct MenuImages {
	ComPtr<ID2D1Bitmap>                          game_icons[os::K_TRAY_MAX_GAMES];
	ComPtr<ID2D1Bitmap>                          rail_icons[os::K_TRAY_MAX_GAMES];
	ComPtr<ID2D1Bitmap>                          banners[os::K_TRAY_MAX_GAMES];
	ComPtr<ID2D1Bitmap>                          blurred_banners[os::K_TRAY_MAX_GAMES];
	float                                        banner_focus[os::K_TRAY_MAX_GAMES]{};
	std::unordered_map<u32, ComPtr<ID2D1Bitmap>> frames;
	std::unordered_map<u32, ComPtr<ID2D1Bitmap>> avatars;
	std::unordered_map<u32, ComPtr<ID2D1Bitmap>> crests;
};

enum class BodyView : u8 {
	ACCOUNTS,
	FORM,
};

enum class FormField : u8 {
	RIOT_NAME,
	RIOT_TAG,
	USERNAME,
	PASSWORD,
	NOTE,
	COUNT,
};

constexpr usize                                   K_RIOT_ID_CAPACITY = sizeof(os::TrayAccountForm::riot_id);
constexpr EnumArray<FormField, std::wstring_view> K_FORM_LABELS{{L"Riot ID", L"Tag", L"Username", L"Password", L"Note"}};
constexpr EnumArray<FormField, std::wstring_view> K_FORM_PLACEHOLDERS{{L"Name", L"Tag", L"Riot username", L"", L""}};
constexpr EnumArray<FormField, usize>             K_FORM_CAPACITIES{{K_RIOT_ID_CAPACITY, K_RIOT_ID_CAPACITY, sizeof(os::TrayAccountForm::username), sizeof(os::TrayAccountForm::password), sizeof(os::TrayAccountForm::note)}};
constexpr FormField                               K_PLAIN_FIELDS[]{FormField::USERNAME, FormField::PASSWORD, FormField::NOTE};
constexpr std::wstring_view                       K_OPTIONAL_SUFFIX  = L" (optional)";
constexpr std::wstring_view                       K_HASH             = L"#";
constexpr std::wstring_view                       K_STATUS_SEPARATOR = L" \u00B7 ";
constexpr wchar_t                                 K_TAG_SEPARATOR    = L'#';

enum class MenuAction : u8 {
	CUT,
	COPY,
	PASTE,
	SELECT_ALL,
	EDIT_ACCOUNT,
	DELETE_ACCOUNT,
	COPY_USERNAME,
	COPY_PASSWORD,
	OPEN_OPGG_PAGE,
	OPEN_DPM_PAGE,
};

struct MenuItem {
	std::wstring_view label;
	MenuAction        action;
	Glyph             glyph = Glyph::NONE;
	std::wstring_view key;
	bool              separated   = false;
	bool              destructive = false;
};

constexpr MenuItem K_TEXT_MENU_ITEMS[]{
	{.label = L"Cut", .action = MenuAction::CUT, .key = L"X"},
	{.label = L"Copy", .action = MenuAction::COPY, .key = L"C"},
	{.label = L"Paste", .action = MenuAction::PASTE, .key = L"V"},
	{.label = L"Select all", .action = MenuAction::SELECT_ALL, .key = L"A"},
};

constexpr MenuItem K_ACCOUNT_MENU_ITEMS[]{
	{.label = L"Edit", .action = MenuAction::EDIT_ACCOUNT, .glyph = Glyph::EDIT},
	{.label = L"Delete", .action = MenuAction::DELETE_ACCOUNT, .glyph = Glyph::TRASH, .destructive = true},
	{.label = L"Copy username", .action = MenuAction::COPY_USERNAME, .glyph = Glyph::COPY, .separated = true},
	{.label = L"Copy password", .action = MenuAction::COPY_PASSWORD, .glyph = Glyph::KEY},
};

constexpr MenuItem K_PROFILE_ACCOUNT_MENU_ITEMS[]{
	K_ACCOUNT_MENU_ITEMS[0],
	K_ACCOUNT_MENU_ITEMS[1],
	K_ACCOUNT_MENU_ITEMS[2],
	K_ACCOUNT_MENU_ITEMS[3],
	{.label = L"Open on OP.GG", .action = MenuAction::OPEN_OPGG_PAGE, .glyph = Glyph::OPEN, .separated = true},
	{.label = L"Open on DPM.LOL", .action = MenuAction::OPEN_DPM_PAGE, .glyph = Glyph::OPEN},
};

constexpr usize             K_MAX_MENU_ITEMS = std::size(K_PROFILE_ACCOUNT_MENU_ITEMS);
constexpr std::wstring_view K_SHORTCUT_KEY   = L"Ctrl";
constexpr std::wstring_view K_CONFIRM_LABEL  = L"Confirm";

[[nodiscard]] auto text_edit_for(MenuAction t_action) -> std::optional<TextEdit>
{
	switch (t_action) {
		using enum MenuAction;

		case CUT: {
			return TextEdit::CUT;
		}

		case COPY: {
			return TextEdit::COPY;
		}

		case PASTE: {
			return TextEdit::PASTE;
		}

		case SELECT_ALL: {
			return TextEdit::SELECT_ALL;
		}

		default: {
			return std::nullopt;
		}
	}
}

struct PopupMenu {
	std::span<const MenuItem>          items;
	std::array<bool, K_MAX_MENU_ITEMS> enabled{};
	D2D1_RECT_F                        box{};
	std::optional<usize>               hot;
	std::optional<usize>               armed;
	float                              armed_seconds = 0.0f;
	std::optional<u32>                 account_row;
};

struct FocusedText {
	TextEditor*   editor;
	D2D1_RECT_F   box;
	float*        scroll;
	D2D1_POINT_2F origin;
};

struct TimerResolution {
	bool fine = false;

	auto refine() -> void
	{
		if (fine) return;

		timeBeginPeriod(K_FINE_TIMER_MS);
		fine = true;
	}

	auto restore() -> void
	{
		if (!fine) return;

		timeEndPeriod(K_FINE_TIMER_MS);
		fine = false;
	}
};

struct AccountFormState {
	bool                             editing = false;
	u32                              game    = 0;
	u32                              row     = 0;
	EnumArray<FormField, TextEditor> fields;
	EnumArray<FormField, float>      scroll{};
	FormField                        focus         = FormField::USERNAME;
	usize                            region        = 0;
	u16                              visible_games = 0;
	bool                             riot_id_shown = true;
	bool                             show_required = false;
	bool                             regions_open  = false;
	Panel                            regions;
};

[[nodiscard]] auto is_riot_id_field(FormField t_field) -> bool
{
	return t_field == FormField::RIOT_NAME || t_field == FormField::RIOT_TAG;
}

[[nodiscard]] auto is_optional_field(FormField t_field) -> bool
{
	return is_riot_id_field(t_field) || t_field == FormField::NOTE;
}

[[nodiscard]] auto first_form_field(const AccountFormState& t_state) -> FormField
{
	return t_state.riot_id_shown ? FormField::RIOT_NAME : FormField::USERNAME;
}

[[nodiscard]] auto next_form_field(const AccountFormState& t_state, i32 t_step) -> FormField
{
	FormField field = stepped(t_state.focus, t_step);

	while (!t_state.riot_id_shown && is_riot_id_field(field)) {
		field = stepped(field, t_step);
	}

	return field;
}

[[nodiscard]] auto joined_riot_id(const AccountFormState& t_state) -> std::string
{
	const std::string_view name = trimmed(t_state.fields[FormField::RIOT_NAME].value());
	const std::string_view tag  = trimmed(t_state.fields[FormField::RIOT_TAG].value());
	if (name.empty() && tag.empty()) return {};

	return std::string{name} + "#" + std::string{tag};
}

[[nodiscard]] auto has_riot_id_problem(const AccountFormState& t_state) -> bool
{
	const std::string riot_id = joined_riot_id(t_state);

	return t_state.show_required && !riot_id.empty() && !normalized_riot_id(riot_id);
}

[[nodiscard]] auto has_field_problem(const AccountFormState& t_state, FormField t_field) -> bool
{
	return t_state.show_required && !is_optional_field(t_field) && t_state.fields[t_field].value().empty();
}

[[nodiscard]] auto lacks_region(const AccountFormState& t_state) -> bool
{
	if (!t_state.show_required || t_state.region != 0) return false;

	return normalized_riot_id(joined_riot_id(t_state)).has_value();
}

enum class FormTarget : u8 {
	BACK,
	FIELD,
	REVEAL,
	REGION,
	REGION_OPTION,
	GAME,
	CANCEL,
	SAVE,
};

struct FormHit {
	FormTarget target;
	FormField  field = FormField::USERNAME;
	usize      index = 0;

	auto operator==(const FormHit&) const -> bool = default;
};

struct FormLayout {
	D2D1_RECT_F                       back{};
	D2D1_RECT_F                       header{};
	EnumArray<FormField, D2D1_RECT_F> labels{};
	EnumArray<FormField, D2D1_RECT_F> fields{};
	D2D1_RECT_F                       reveal{};
	D2D1_RECT_F                       riot_id_box{};
	D2D1_RECT_F                       hash{};
	D2D1_RECT_F                       region{};
	D2D1_RECT_F                       regions{};
	D2D1_RECT_F                       games_label{};
	std::vector<D2D1_RECT_F>          games;
	D2D1_RECT_F                       cancel{};
	D2D1_RECT_F                       save{};
	float                             needed_height = 0.0f;
};

struct RowDrag {
	std::optional<u32> pressed;
	float              press_y    = 0.0f;
	float              grab       = 0.0f;
	float              lifted_top = 0.0f;
	bool               lifted     = false;
	u32                insert     = 0;
};

struct RaisedRow {
	u64   id;
	float top;
	float lift;
};

struct ToastMeasures {
	float name           = 0.0f;
	float message_height = 0.0f;
	float retry          = 0.0f;
	float open           = 0.0f;
};

struct LoginToast {
	HWND                                  window = nullptr;
	Canvas                                canvas;
	ComPtr<ID2D1Bitmap>                   banner;
	ComPtr<ID2D1Bitmap>                   game_avatar;
	ComPtr<ID2D1Bitmap>                   avatar;
	os::TrayLogin                         login{};
	std::wstring                          name;
	std::wstring                          tag;
	std::wstring                          status;
	std::wstring                          message;
	ToastMeasures                         measures;
	RECT                                  work{};
	float                                 scale          = 1.0f;
	bool                                  active         = false;
	bool                                  leaving        = false;
	bool                                  hovered        = false;
	bool                                  tracking_leave = false;
	std::optional<ToastHit>               hot;
	float                                 appear               = 0.0f;
	float                                 details              = 0.0f;
	float                                 finished             = 0.0f;
	float                                 filled               = 0.0f;
	float                                 sheen                = 0.0f;
	float                                 linger               = 0.0f;
	float                                 seconds_since_update = 0.0f;
	float                                 seconds_since_raised = 0.0f;
	EnumArray<ToastHit, float>            hover{};
	std::chrono::steady_clock::time_point updated_at;
	std::chrono::steady_clock::time_point last_tick;
};

struct ToastButtons {
	D2D1_RECT_F retry;
	D2D1_RECT_F open;
};

struct PasswordField {
	const TextEditor*  editor    = nullptr;
	const CaretMotion* caret     = nullptr;
	float              scroll    = 0.0f;
	bool               blinked   = false;
	bool               unlocking = false;
	bool               wrong     = false;
	float              shift     = 0.0f;
	float              spin      = 0.0f;
};

struct Painter {
	ID2D1Factory*      factory;
	IDWriteFactory*    writer;
	const TextFormats* formats;
	ID2D1StrokeStyle*  stroke;
	os::TrayColors     colors;
	float              scale;
	float              update_spin;
	PasswordField      password;
	const MenuImages*  images  = nullptr;
	float              shimmer = 0.0f;
};

[[nodiscard]] auto taskbar_created_message() -> UINT
{
	static const UINT MESSAGE = RegisterWindowMessageW(L"TaskbarCreated");

	return MESSAGE;
}

[[nodiscard]] auto to_d2d(Color t_color, float t_opacity = 1.0f) -> D2D1_COLOR_F
{
	return D2D1::ColorF(t_color.r / 255.0f, t_color.g / 255.0f, t_color.b / 255.0f, t_color.a / 255.0f * std::clamp(t_opacity, 0.0f, 1.0f));
}

[[nodiscard]] auto snapped(float t_dips, float t_scale) -> float
{
	return std::round(t_dips * t_scale) / t_scale;
}

[[nodiscard]] auto eased_out(float t_amount) -> float
{
	const float rest = 1.0f - std::clamp(t_amount, 0.0f, 1.0f);

	return 1.0f - rest * rest * rest;
}

[[nodiscard]] auto smoothed(float t_amount) -> float
{
	const float amount = std::clamp(t_amount, 0.0f, 1.0f);

	return amount * amount * (3.0f - 2.0f * amount);
}

[[nodiscard]] auto approached(float t_value, float t_target, float t_step) -> float
{
	return t_value < t_target ? std::min(t_value + t_step, t_target) : std::max(t_value - t_step, t_target);
}

[[nodiscard]] auto contains(const D2D1_RECT_F& t_rect, float t_x, float t_y) -> bool
{
	return t_x >= t_rect.left && t_x < t_rect.right && t_y >= t_rect.top && t_y < t_rect.bottom;
}

[[nodiscard]] auto monitor_scale(HMONITOR t_monitor) -> float
{
	UINT dpi_x = 96;
	UINT dpi_y = 96;
	GetDpiForMonitor(t_monitor, MDT_EFFECTIVE_DPI, &dpi_x, &dpi_y);

	return static_cast<float>(dpi_x) / K_REFERENCE_DPI;
}

[[nodiscard]] auto elapsed_label(float t_seconds, bool t_still_counting) -> std::wstring
{
	char buffer[16];

	return os::win32::to_wide(elapsed_time(t_seconds, t_still_counting ? ElapsedStyle::WHOLE_SECONDS : ElapsedStyle::TENTHS_OF_A_SECOND, buffer));
}

[[nodiscard]] auto shown_step(const os::TrayLogin& t_login) -> const os::TrayLoginStep&
{
	for (const os::TrayLoginStep& step : std::span{t_login.steps}.first(t_login.step_count) | std::views::reverse) {
		if (step.state != os::TrayStepState::WAITING) return step;
	}

	return t_login.steps[0];
}

[[nodiscard]] auto is_running(const LoginToast& t_toast) -> bool
{
	return t_toast.login.state == os::TrayLoginState::RUNNING;
}

[[nodiscard]] auto offers_retry(const LoginToast& t_toast) -> bool
{
	return t_toast.login.state == os::TrayLoginState::FAILED;
}

[[nodiscard]] auto is_underway(os::TrayStepState t_state) -> bool
{
	return t_state == os::TrayStepState::RUNNING || t_state == os::TrayStepState::LEFT_TO_USER;
}

[[nodiscard]] auto fill_target(const LoginToast& t_toast) -> float
{
	const os::TrayLogin& login = t_toast.login;

	if (login.state == os::TrayLoginState::SUCCEEDED) return 1.0f;
	if (login.step_count == 0) return t_toast.filled;

	const auto steps = std::span{login.steps}.first(login.step_count);
	const auto count = static_cast<float>(login.step_count);
	const auto done  = static_cast<float>(std::ranges::count(steps, os::TrayStepState::DONE, &os::TrayLoginStep::state));

	if (login.state == os::TrayLoginState::FAILED) return std::max(t_toast.filled, done / count);

	const os::TrayLoginStep& current  = shown_step(login);
	const float              seconds  = current.seconds + t_toast.seconds_since_update;
	const float              underway = is_underway(current.state) ? K_TOAST_STEP_REACH * (1.0f - std::exp(-seconds / K_TOAST_STEP_SECONDS)) : 0.0f;

	return std::min((done + underway) / count, 1.0f);
}

[[nodiscard]] auto login_status(const os::TrayLogin& t_login) -> std::wstring
{
	std::wstring status = os::win32::to_wide(shown_step(t_login).label);
	if (t_login.state != os::TrayLoginState::SUCCEEDED) return status;

	return status + std::wstring{K_STATUS_SEPARATOR} + elapsed_label(t_login.total_seconds, false);
}

[[nodiscard]] auto toast_details_height(const LoginToast& t_toast) -> float
{
	if (t_toast.message.empty()) return 0.0f;

	const float buttons = offers_retry(t_toast) ? K_TOAST_BUTTON_GAP + K_TOAST_BUTTON_HEIGHT : 0.0f;

	return t_toast.measures.message_height + buttons + K_TOAST_DETAILS_PADDING;
}

[[nodiscard]] auto toast_shape(const LoginToast& t_toast, float t_window_width, float t_window_height) -> D2D1_RECT_F
{
	const float height = K_TOAST_SUMMARY_HEIGHT + toast_details_height(t_toast) * smoothed(t_toast.details);
	const float right  = t_window_width - K_SHADOW_MARGIN;
	const float bottom = t_window_height - K_SHADOW_MARGIN;

	return D2D1::RectF(right - K_TOAST_WIDTH, bottom - height, right, bottom);
}

[[nodiscard]] auto toast_message_top(const D2D1_RECT_F& t_shape) -> float
{
	return t_shape.top + K_TOAST_SUMMARY_HEIGHT;
}

[[nodiscard]] auto toast_message_room() -> float
{
	return K_TOAST_WIDTH - K_TOAST_TEXT_INSET - K_TOAST_PADDING;
}

[[nodiscard]] auto toast_buttons(const LoginToast& t_toast, const D2D1_RECT_F& t_shape) -> ToastButtons
{
	const ToastMeasures& measures  = t_toast.measures;
	const float          left      = t_shape.left + K_TOAST_TEXT_INSET;
	const float          top       = toast_message_top(t_shape) + measures.message_height + K_TOAST_BUTTON_GAP;
	const float          open_left = left + measures.retry + K_TOAST_BUTTON_SPACING;

	return ToastButtons{
		.retry = D2D1::RectF(left, top, left + measures.retry, top + K_TOAST_BUTTON_HEIGHT),
		.open  = D2D1::RectF(open_left, top, open_left + measures.open, top + K_TOAST_BUTTON_HEIGHT),
	};
}

[[nodiscard]] auto is_selectable(const Row& t_row) -> bool
{
	return t_row.kind == RowKind::GAME || t_row.kind == RowKind::ACCOUNT || t_row.kind == RowKind::ACTION || t_row.kind == RowKind::OPTION;
}

struct WideText {
	explicit WideText(std::string_view t_utf8)
		: length(MultiByteToWideChar(CP_UTF8, 0, t_utf8.data(), static_cast<int>(t_utf8.size()), text, static_cast<int>(std::size(text))))
	{
	}

	WideText(const WideText&)                    = delete;
	auto operator=(const WideText&) -> WideText& = delete;

	~WideText()
	{
		SecureZeroMemory(text, sizeof(text));
	}

	[[nodiscard]] auto view() const -> std::wstring_view
	{
		return std::wstring_view{text, static_cast<usize>(std::max(length, 0))};
	}

	wchar_t text[K_TEXT_INPUT_CAPACITY]{};
	int     length = 0;
};

[[nodiscard]] auto greyscale_icon(HICON t_icon) -> HICON
{
	ICONINFO info{};
	if (!GetIconInfo(t_icon, &info)) return nullptr;

	HICON  result = nullptr;
	BITMAP source{};

	if (info.hbmColor != nullptr && GetObjectW(info.hbmColor, sizeof(source), &source) != 0) {
		BITMAPINFO format{};
		format.bmiHeader.biSize        = sizeof(format.bmiHeader);
		format.bmiHeader.biWidth       = source.bmWidth;
		format.bmiHeader.biHeight      = -source.bmHeight;
		format.bmiHeader.biPlanes      = 1;
		format.bmiHeader.biBitCount    = 32;
		format.bmiHeader.biCompression = BI_RGB;

		std::vector<u8> pixels(static_cast<usize>(source.bmWidth) * source.bmHeight * 4);
		const HDC       screen = GetDC(nullptr);
		const bool      read   = GetDIBits(screen, info.hbmColor, 0, static_cast<UINT>(source.bmHeight), pixels.data(), &format, DIB_RGB_COLORS) != 0;

		void*         bits = nullptr;
		const HBITMAP grey = read ? CreateDIBSection(screen, &format, DIB_RGB_COLORS, &bits, nullptr, 0) : nullptr;
		ReleaseDC(nullptr, screen);

		if (grey != nullptr && bits != nullptr) {
			for (usize i = 0; i < pixels.size(); i += 4) {
				const auto luma = static_cast<u8>((pixels[i] * 29 + pixels[i + 1] * 150 + pixels[i + 2] * 77) >> 8);
				pixels[i]       = luma;
				pixels[i + 1]   = luma;
				pixels[i + 2]   = luma;
				pixels[i + 3]   = static_cast<u8>(pixels[i + 3] * K_LOCKED_ICON_OPACITY);
			}

			std::copy(pixels.begin(), pixels.end(), static_cast<u8*>(bits));

			ICONINFO grey_info{.fIcon = TRUE, .hbmMask = info.hbmMask, .hbmColor = grey};
			result = CreateIconIndirect(&grey_info);
		}

		if (grey != nullptr) {
			DeleteObject(grey);
		}
	}

	if (info.hbmColor != nullptr) {
		DeleteObject(info.hbmColor);
	}

	if (info.hbmMask != nullptr) {
		DeleteObject(info.hbmMask);
	}

	return result;
}

struct DecodedImage {
	std::unique_ptr<u8, decltype(&stbi_image_free)> pixels{nullptr, &stbi_image_free};
	int                                             width  = 0;
	int                                             height = 0;
};

struct SourceArea {
	int x;
	int y;
	int width;
	int height;
};

struct BannerBitmaps {
	ComPtr<ID2D1Bitmap> sharp;
	ComPtr<ID2D1Bitmap> blurred;
};

[[nodiscard]] auto decode_image(std::span<const u8> t_encoded) -> DecodedImage
{
	DecodedImage image;
	int          channels = 0;

	if (!t_encoded.empty()) {
		image.pixels.reset(stbi_load_from_memory(t_encoded.data(), static_cast<int>(t_encoded.size()), &image.width, &image.height, &channels, 4));
	}

	return image;
}

[[nodiscard]] auto resampled(const DecodedImage& t_image, SourceArea t_area, int t_width, int t_height, float t_radius) -> std::vector<u8>
{
	const auto corner = [&](int t_x, int t_y) {
		const float x  = static_cast<float>(t_x) + 0.5f;
		const float y  = static_cast<float>(t_y) + 0.5f;
		const float dx = std::max({t_radius - x, x - (static_cast<float>(t_width) - t_radius), 0.0f});
		const float dy = std::max({t_radius - y, y - (static_cast<float>(t_height) - t_radius), 0.0f});
		if (dx <= 0.0f || dy <= 0.0f) return 1.0f;

		return std::clamp(t_radius + 0.5f - std::sqrt(dx * dx + dy * dy), 0.0f, 1.0f);
	};

	const u8*       source = t_image.pixels.get();
	std::vector<u8> pixels(static_cast<usize>(t_width) * t_height * 4);

	for (const int y : std::views::iota(0, t_height)) {
		const int source_y0 = t_area.y + y * t_area.height / t_height;
		const int source_y1 = std::max(t_area.y + (y + 1) * t_area.height / t_height, source_y0 + 1);

		for (const int x : std::views::iota(0, t_width)) {
			const int source_x0 = t_area.x + x * t_area.width / t_width;
			const int source_x1 = std::max(t_area.x + (x + 1) * t_area.width / t_width, source_x0 + 1);

			float sum[4]{};
			float samples = 0.0f;

			for (const int sy : std::views::iota(source_y0, std::min(source_y1, t_image.height))) {
				for (const int sx : std::views::iota(source_x0, std::min(source_x1, t_image.width))) {
					const u8*   texel = source + (static_cast<usize>(sy) * t_image.width + sx) * 4;
					const float alpha = texel[3] / 255.0f;

					sum[0] += texel[0] * alpha;
					sum[1] += texel[1] * alpha;
					sum[2] += texel[2] * alpha;
					sum[3] += alpha;
					samples += 1.0f;
				}
			}

			const float coverage = samples > 0.0f ? corner(x, y) / samples : 0.0f;
			u8*         out      = pixels.data() + (static_cast<usize>(y) * t_width + x) * 4;

			out[0] = static_cast<u8>(std::lround(sum[2] * coverage));
			out[1] = static_cast<u8>(std::lround(sum[1] * coverage));
			out[2] = static_cast<u8>(std::lround(sum[0] * coverage));
			out[3] = static_cast<u8>(std::lround(sum[3] * coverage * 255.0f));
		}
	}

	return pixels;
}

[[nodiscard]] auto bitmap_from(ID2D1RenderTarget* t_target, std::span<const u8> t_pixels, int t_width, int t_height, float t_scale) -> ComPtr<ID2D1Bitmap>
{
	const float                  dpi        = K_REFERENCE_DPI * t_scale;
	const D2D1_BITMAP_PROPERTIES properties = D2D1::BitmapProperties(D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED), dpi, dpi);
	ComPtr<ID2D1Bitmap>          bitmap;

	t_target->CreateBitmap(D2D1::SizeU(static_cast<UINT32>(t_width), static_cast<UINT32>(t_height)), t_pixels.data(), static_cast<UINT32>(t_width) * 4, properties, &bitmap);

	return bitmap;
}

[[nodiscard]] auto make_bitmap(ID2D1RenderTarget* t_target, std::span<const u8> t_png, float t_size, float t_radius, float t_scale) -> ComPtr<ID2D1Bitmap>
{
	const DecodedImage image = decode_image(t_png);
	if (!image.pixels) return nullptr;

	const int pixels = std::max(1, static_cast<int>(std::lround(t_size * t_scale)));

	return bitmap_from(t_target, resampled(image, SourceArea{0, 0, image.width, image.height}, pixels, pixels, t_radius * t_scale), pixels, pixels, t_scale);
}

[[nodiscard]] auto make_wide_bitmap(ID2D1RenderTarget* t_target, std::span<const u8> t_png, float t_width, float t_scale) -> ComPtr<ID2D1Bitmap>
{
	const DecodedImage image = decode_image(t_png);
	if (!image.pixels) return nullptr;

	const int width  = std::max(1, static_cast<int>(std::lround(t_width * t_scale)));
	const int height = std::max(1, width * image.height / image.width);

	return bitmap_from(t_target, resampled(image, SourceArea{0, 0, image.width, image.height}, width, height, 0.0f), width, height, t_scale);
}

[[nodiscard]] auto make_banner_bitmaps(ID2D1RenderTarget* t_target, std::span<const u8> t_encoded, D2D1_SIZE_F t_size, float t_focus_y, float t_scale) -> BannerBitmaps
{
	const DecodedImage image = decode_image(t_encoded);
	if (!image.pixels || t_size.width <= 0.0f || t_size.height <= 0.0f) return {};

	const float wanted_aspect = t_size.width / t_size.height;
	const float image_aspect  = static_cast<float>(image.width) / static_cast<float>(image.height);
	SourceArea  area{0, 0, image.width, image.height};

	if (image_aspect > wanted_aspect) {
		area.width = std::max(1, static_cast<int>(std::lround(static_cast<float>(image.height) * wanted_aspect)));
		area.x     = (image.width - area.width) / 2;
	} else {
		area.height = std::max(1, static_cast<int>(std::lround(static_cast<float>(image.width) / wanted_aspect)));
		area.y      = static_cast<int>(std::lround(static_cast<float>(image.height - area.height) * std::clamp(t_focus_y, 0.0f, 1.0f)));
	}

	const int   width        = std::max(1, static_cast<int>(std::lround(t_size.width * t_scale)));
	const int   height       = std::max(1, static_cast<int>(std::lround(t_size.height * t_scale)));
	const int   small_width  = std::max(1, width / static_cast<int>(K_BLUR_DIVISOR));
	const int   small_height = std::max(1, height / static_cast<int>(K_BLUR_DIVISOR));
	const float small_scale  = t_scale * static_cast<float>(small_width) / static_cast<float>(width);

	return BannerBitmaps{
		.sharp   = bitmap_from(t_target, resampled(image, area, width, height, 0.0f), width, height, t_scale),
		.blurred = bitmap_from(t_target, resampled(image, area, small_width, small_height, 0.0f), small_width, small_height, small_scale),
	};
}

[[nodiscard]] auto prepare_canvas(Canvas* t_canvas, ID2D1Factory* t_factory, SIZE t_size, float t_scale) -> bool
{
	if (t_canvas->dc == nullptr) {
		t_canvas->dc = CreateCompatibleDC(nullptr);
		if (t_canvas->dc == nullptr) return false;
	}

	if (!t_canvas->target) {
		const D2D1_RENDER_TARGET_PROPERTIES properties = D2D1::RenderTargetProperties(D2D1_RENDER_TARGET_TYPE_DEFAULT, D2D1::PixelFormat(DXGI_FORMAT_B8G8R8A8_UNORM, D2D1_ALPHA_MODE_PREMULTIPLIED));
		if (FAILED(t_factory->CreateDCRenderTarget(&properties, &t_canvas->target))) return false;

		t_canvas->target->SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
	}

	if (t_canvas->pixels == nullptr || t_size.cx != t_canvas->size.cx || t_size.cy != t_canvas->size.cy) {
		if (t_canvas->pixels != nullptr) {
			SelectObject(t_canvas->dc, t_canvas->replaced);
			DeleteObject(t_canvas->pixels);
			t_canvas->pixels = nullptr;
		}

		BITMAPINFO format{};
		format.bmiHeader = BITMAPINFOHEADER{
			.biSize        = sizeof(BITMAPINFOHEADER),
			.biWidth       = t_size.cx,
			.biHeight      = -t_size.cy,
			.biPlanes      = 1,
			.biBitCount    = 32,
			.biCompression = BI_RGB,
		};

		void* bits       = nullptr;
		t_canvas->pixels = CreateDIBSection(t_canvas->dc, &format, DIB_RGB_COLORS, &bits, nullptr, 0);
		if (t_canvas->pixels == nullptr) return false;

		t_canvas->replaced = SelectObject(t_canvas->dc, t_canvas->pixels);
		t_canvas->size     = t_size;
	}

	const RECT  bounds{0, 0, t_size.cx, t_size.cy};
	const float dpi = K_REFERENCE_DPI * t_scale;
	if (FAILED(t_canvas->target->BindDC(t_canvas->dc, &bounds))) return false;

	t_canvas->target->SetDpi(dpi, dpi);

	return true;
}

auto present_canvas(const Canvas& t_canvas, HWND t_window, POINT t_position, float t_opacity) -> void
{
	POINT         position = t_position;
	POINT         origin{0, 0};
	SIZE          extent = t_canvas.size;
	BLENDFUNCTION blend{AC_SRC_OVER, 0, static_cast<BYTE>(std::lround(std::clamp(t_opacity, 0.0f, 1.0f) * 255.0f)), AC_SRC_ALPHA};

	UpdateLayeredWindow(t_window, nullptr, &position, &extent, t_canvas.dc, &origin, 0, &blend, ULW_ALPHA);
}

auto release_canvas(Canvas* t_canvas) -> void
{
	t_canvas->target.Reset();

	if (t_canvas->pixels != nullptr) {
		SelectObject(t_canvas->dc, t_canvas->replaced);
		DeleteObject(t_canvas->pixels);
	}

	if (t_canvas->dc != nullptr) {
		DeleteDC(t_canvas->dc);
	}

	*t_canvas = Canvas{};
}

[[nodiscard]] auto menu_font_family(IDWriteFactory* t_writer) -> const wchar_t*
{
	ComPtr<IDWriteFontCollection> fonts;

	if (SUCCEEDED(t_writer->GetSystemFontCollection(&fonts))) {
		for (const wchar_t* family : K_FONT_FAMILIES) {
			UINT32 index  = 0;
			BOOL   exists = FALSE;
			if (SUCCEEDED(fonts->FindFamilyName(family, &index, &exists)) && exists) return family;
		}
	}

	return K_FONT_FAMILIES[std::size(K_FONT_FAMILIES) - 1];
}

[[nodiscard]] auto make_format(IDWriteFactory* t_writer, const wchar_t* t_family, float t_size, DWRITE_FONT_WEIGHT t_weight, DWRITE_TEXT_ALIGNMENT t_alignment) -> ComPtr<IDWriteTextFormat>
{
	ComPtr<IDWriteTextFormat> format;
	const HRESULT             created = t_writer->CreateTextFormat(t_family, nullptr, t_weight, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, t_size, L"", &format);
	if (FAILED(created)) return nullptr;

	format->SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
	format->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
	format->SetTextAlignment(t_alignment);

	ComPtr<IDWriteInlineObject> ellipsis;
	if (SUCCEEDED(t_writer->CreateEllipsisTrimmingSign(format.Get(), &ellipsis))) {
		const DWRITE_TRIMMING trimming{DWRITE_TRIMMING_GRANULARITY_CHARACTER, 0, 0};
		format->SetTrimming(&trimming, ellipsis.Get());
	}

	return format;
}

[[nodiscard]] auto text_width(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::wstring_view t_text) -> float
{
	ComPtr<IDWriteTextLayout> layout;
	if (t_format == nullptr || FAILED(t_writer->CreateTextLayout(t_text.data(), static_cast<UINT32>(t_text.size()), t_format, K_MEASURE_WIDTH, K_MEASURE_HEIGHT, &layout))) {
		return 0.0f;
	}

	DWRITE_TEXT_METRICS metrics{};
	layout->GetMetrics(&metrics);

	return std::ceil(metrics.widthIncludingTrailingWhitespace);
}

[[nodiscard]] auto utf8_width(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::string_view t_text) -> float
{
	const WideText wide{t_text};

	return text_width(t_writer, t_format, wide.view());
}

[[nodiscard]] auto text_height(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::wstring_view t_text, float t_width) -> float
{
	ComPtr<IDWriteTextLayout> layout;
	if (t_format == nullptr || FAILED(t_writer->CreateTextLayout(t_text.data(), static_cast<UINT32>(t_text.size()), t_format, t_width, 1024.0f, &layout))) {
		return 0.0f;
	}

	DWRITE_TEXT_METRICS metrics{};
	layout->GetMetrics(&metrics);

	return std::ceil(metrics.height);
}

auto draw_label(ID2D1RenderTarget* t_target, IDWriteTextFormat* t_format, std::wstring_view t_text, float t_left, float t_right, const D2D1_RECT_F& t_row, ID2D1Brush* t_brush) -> void
{
	if (t_format == nullptr || t_text.empty() || t_right <= t_left) return;

	t_target->DrawText(t_text.data(), static_cast<UINT32>(t_text.size()), t_format, D2D1::RectF(t_left, t_row.top, t_right, t_row.bottom), t_brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
}

[[nodiscard]] auto uppercased(std::wstring_view t_text) -> std::wstring
{
	std::wstring upper{t_text};
	if (upper.empty()) return upper;

	LCMapStringEx(LOCALE_NAME_USER_DEFAULT, LCMAP_UPPERCASE, t_text.data(), static_cast<int>(t_text.size()), upper.data(), static_cast<int>(upper.size()), nullptr, nullptr, 0);

	return upper;
}

[[nodiscard]] auto tracked_layout(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::wstring_view t_text, float t_tracking, float t_width, float t_height) -> ComPtr<IDWriteTextLayout>
{
	ComPtr<IDWriteTextLayout> layout;
	if (t_format == nullptr || FAILED(t_writer->CreateTextLayout(t_text.data(), static_cast<UINT32>(t_text.size()), t_format, t_width, t_height, &layout))) return nullptr;

	ComPtr<IDWriteTextLayout1> spaced;
	if (SUCCEEDED(layout.As(&spaced))) {
		spaced->SetCharacterSpacing(0.0f, t_tracking, 0.0f, DWRITE_TEXT_RANGE{0, static_cast<UINT32>(t_text.size())});
	}

	return layout;
}

[[nodiscard]] auto tracked_width(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::wstring_view t_text, float t_tracking) -> float
{
	const ComPtr<IDWriteTextLayout> layout = tracked_layout(t_writer, t_format, t_text, t_tracking, K_MEASURE_WIDTH, K_MEASURE_HEIGHT);
	if (!layout) return 0.0f;

	DWRITE_TEXT_METRICS metrics{};
	layout->GetMetrics(&metrics);

	return std::ceil(metrics.widthIncludingTrailingWhitespace);
}

auto draw_tracked(ID2D1RenderTarget* t_target, IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::wstring_view t_text, float t_tracking, float t_left, float t_right, const D2D1_RECT_F& t_row, ID2D1Brush* t_brush) -> void
{
	if (t_text.empty() || t_right <= t_left) return;

	const ComPtr<IDWriteTextLayout> layout = tracked_layout(t_writer, t_format, t_text, t_tracking, t_right - t_left, t_row.bottom - t_row.top);
	if (!layout) return;

	t_target->DrawTextLayout(D2D1::Point2F(t_left, t_row.top), layout.Get(), t_brush, D2D1_DRAW_TEXT_OPTIONS_CLIP);
}

// Tabler's outline icons, drawn from their 24 unit outlines so they stay sharp at any scale.
auto draw_glyph(ID2D1RenderTarget* t_target, const Painter& t_painter, Glyph t_glyph, const D2D1_RECT_F& t_box, ID2D1Brush* t_brush) -> void
{
	const float unit   = (t_box.right - t_box.left) / 24.0f;
	const float stroke = 2.0f * unit;
	const auto  at     = [&](float t_x, float t_y) { return D2D1::Point2F(t_box.left + t_x * unit, t_box.top + t_y * unit); };

	const auto trace = [&](auto&& t_build) {
		ComPtr<ID2D1PathGeometry> path;
		ComPtr<ID2D1GeometrySink> sink;
		if (FAILED(t_painter.factory->CreatePathGeometry(&path)) || FAILED(path->Open(&sink))) return;

		t_build(sink.Get());
		if (SUCCEEDED(sink->Close())) {
			t_target->DrawGeometry(path.Get(), t_brush, stroke, t_painter.stroke);
		}
	};

	const auto frame = [&](float t_left, float t_top, float t_right, float t_bottom) {
		const D2D1_ROUNDED_RECT shape{D2D1::RectF(at(t_left, t_top).x, at(t_left, t_top).y, at(t_right, t_bottom).x, at(t_right, t_bottom).y), 2.0f * unit, 2.0f * unit};
		t_target->DrawRoundedRectangle(shape, t_brush, stroke, t_painter.stroke);
	};

	const auto dot = [&](float t_x, float t_y, float t_radius) { t_target->FillEllipse(D2D1::Ellipse(at(t_x, t_y), t_radius, t_radius), t_brush); };

	const auto corner = [&](float t_x, float t_y, D2D1_SWEEP_DIRECTION t_direction) { return D2D1::ArcSegment(at(t_x, t_y), D2D1::SizeF(2.0f * unit, 2.0f * unit), 0.0f, t_direction, D2D1_ARC_SIZE_SMALL); };

	switch (t_glyph) {
		using enum Glyph;

		case OPEN: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(12.0f, 6.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(6.0f, 6.0f));
				t_sink->AddArc(corner(4.0f, 8.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(4.0f, 18.0f));
				t_sink->AddArc(corner(6.0f, 20.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(16.0f, 20.0f));
				t_sink->AddArc(corner(18.0f, 18.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(18.0f, 12.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(11.0f, 13.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(20.0f, 4.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(15.0f, 4.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(20.0f, 4.0f));
				t_sink->AddLine(at(20.0f, 9.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case LOCK: {
			frame(5.0f, 11.0f, 19.0f, 21.0f);
			dot(12.0f, 16.0f, unit + stroke * 0.5f);
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(8.0f, 11.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(8.0f, 7.0f));
				t_sink->AddArc(D2D1::ArcSegment(at(16.0f, 7.0f), D2D1::SizeF(4.0f * unit, 4.0f * unit), 0.0f, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
				t_sink->AddLine(at(16.0f, 11.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case POWER: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(7.0f, 6.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddArc(D2D1::ArcSegment(at(17.0f, 6.0f), D2D1::SizeF(7.75f * unit, 7.75f * unit), 0.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_LARGE));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(12.0f, 4.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(12.0f, 12.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case CHEVRON: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(9.0f, 6.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(15.0f, 12.0f));
				t_sink->AddLine(at(9.0f, 18.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case CHECK_CIRCLE: {
			t_target->DrawEllipse(D2D1::Ellipse(at(12.0f, 12.0f), 9.0f * unit, 9.0f * unit), t_brush, stroke, t_painter.stroke);
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(9.0f, 12.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(11.0f, 14.0f));
				t_sink->AddLine(at(15.0f, 10.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case ALERT_CIRCLE: {
			t_target->DrawEllipse(D2D1::Ellipse(at(12.0f, 12.0f), 9.0f * unit, 9.0f * unit), t_brush, stroke, t_painter.stroke);
			t_target->DrawLine(at(12.0f, 8.0f), at(12.0f, 12.0f), t_brush, stroke, t_painter.stroke);
			dot(12.0f, 16.0f, stroke * 0.5f);
			break;
		}

		case REFRESH: {
			const D2D1_SIZE_F radius = D2D1::SizeF(8.1f * unit, 8.1f * unit);

			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(20.0f, 11.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddArc(D2D1::ArcSegment(at(4.5f, 9.0f), radius, 0.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(4.0f, 5.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(4.0f, 9.0f));
				t_sink->AddLine(at(8.0f, 9.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(4.0f, 13.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddArc(D2D1::ArcSegment(at(19.5f, 15.0f), radius, 0.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(20.0f, 19.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(20.0f, 15.0f));
				t_sink->AddLine(at(16.0f, 15.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case DOWNLOAD: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(4.0f, 17.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(4.0f, 19.0f));
				t_sink->AddArc(corner(6.0f, 21.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(18.0f, 21.0f));
				t_sink->AddArc(corner(20.0f, 19.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(20.0f, 17.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(7.0f, 11.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(12.0f, 16.0f));
				t_sink->AddLine(at(17.0f, 11.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(12.0f, 4.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(12.0f, 16.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case ADD: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(12.0f, 5.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(12.0f, 19.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(5.0f, 12.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(19.0f, 12.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case EDIT: {
			const D2D1_SIZE_F tip = D2D1::SizeF(2.828f * unit, 2.828f * unit);

			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(4.0f, 20.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(8.0f, 20.0f));
				t_sink->AddLine(at(18.5f, 9.5f));
				t_sink->AddArc(D2D1::ArcSegment(at(14.5f, 5.5f), tip, 0.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE, D2D1_ARC_SIZE_LARGE));
				t_sink->AddLine(at(4.0f, 16.0f));
				t_sink->AddLine(at(4.0f, 20.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(13.5f, 6.5f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(17.5f, 10.5f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case EYE:
		case EYE_OFF: {
			const D2D1_SIZE_F lid = D2D1::SizeF(10.6f * unit, 10.6f * unit);

			t_target->DrawEllipse(D2D1::Ellipse(at(12.0f, 12.0f), 2.0f * unit, 2.0f * unit), t_brush, stroke, t_painter.stroke);
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(3.0f, 12.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddArc(D2D1::ArcSegment(at(21.0f, 12.0f), lid, 0.0f, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
				t_sink->AddArc(D2D1::ArcSegment(at(3.0f, 12.0f), lid, 0.0f, D2D1_SWEEP_DIRECTION_CLOCKWISE, D2D1_ARC_SIZE_SMALL));
				t_sink->EndFigure(D2D1_FIGURE_END_CLOSED);
			});

			if (t_glyph == EYE_OFF) {
				t_target->DrawLine(at(3.0f, 3.0f), at(21.0f, 21.0f), t_brush, stroke, t_painter.stroke);
			}

			break;
		}

		case TRASH: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(4.0f, 7.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(20.0f, 7.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(10.0f, 11.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(10.0f, 17.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(14.0f, 11.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(14.0f, 17.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(5.0f, 7.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(6.0f, 19.0f));
				t_sink->AddArc(corner(8.0f, 21.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(16.0f, 21.0f));
				t_sink->AddArc(corner(18.0f, 19.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(19.0f, 7.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(9.0f, 7.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(9.0f, 4.0f));
				t_sink->AddLine(at(15.0f, 4.0f));
				t_sink->AddLine(at(15.0f, 7.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case COPY: {
			frame(8.0f, 8.0f, 20.0f, 20.0f);
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(16.0f, 8.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(16.0f, 6.0f));
				t_sink->AddArc(corner(14.0f, 4.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(6.0f, 4.0f));
				t_sink->AddArc(corner(4.0f, 6.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(4.0f, 14.0f));
				t_sink->AddArc(corner(6.0f, 16.0f, D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE));
				t_sink->AddLine(at(8.0f, 16.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case KEY: {
			t_target->DrawEllipse(D2D1::Ellipse(at(15.0f, 9.0f), 5.0f * unit, 5.0f * unit), t_brush, stroke, t_painter.stroke);
			dot(15.0f, 9.0f, unit);
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(11.5f, 12.5f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(4.0f, 20.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(6.5f, 17.5f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(8.5f, 19.5f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(8.5f, 15.5f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(10.5f, 17.5f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case ARROW: {
			trace([&](ID2D1GeometrySink* t_sink) {
				t_sink->BeginFigure(at(5.0f, 12.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(19.0f, 12.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
				t_sink->BeginFigure(at(13.0f, 6.0f), D2D1_FIGURE_BEGIN_HOLLOW);
				t_sink->AddLine(at(19.0f, 12.0f));
				t_sink->AddLine(at(13.0f, 18.0f));
				t_sink->EndFigure(D2D1_FIGURE_END_OPEN);
			});
			break;
		}

		case NONE: {
			break;
		}
	}
}

auto draw_turned_glyph(ID2D1RenderTarget* t_target, const Painter& t_painter, Glyph t_glyph, const D2D1_RECT_F& t_box, float t_degrees, ID2D1Brush* t_brush) -> void
{
	const D2D1_POINT_2F center = D2D1::Point2F((t_box.left + t_box.right) * 0.5f, (t_box.top + t_box.bottom) * 0.5f);

	D2D1::Matrix3x2F upright;
	t_target->GetTransform(&upright);

	t_target->SetTransform(D2D1::Matrix3x2F::Rotation(t_degrees, center) * upright);
	draw_glyph(t_target, t_painter, t_glyph, t_box, t_brush);
	t_target->SetTransform(upright);
}

[[nodiscard]] auto centered_box(float t_left, float t_middle, float t_size, float t_scale) -> D2D1_RECT_F
{
	const float left = snapped(t_left, t_scale);
	const float top  = snapped(t_middle - t_size * 0.5f, t_scale);

	return D2D1::RectF(left, top, left + t_size, top + t_size);
}

auto set_hand_cursor(bool t_hand) -> void
{
	const LPCWSTR shape = t_hand ? IDC_HAND : IDC_ARROW;
	SetCursor(LoadCursorW(nullptr, shape));
}

auto draw_bitmap(ID2D1RenderTarget* t_target, ID2D1Bitmap* t_bitmap, float t_left, float t_middle, float t_scale, float t_opacity = 1.0f) -> void
{
	const D2D1_SIZE_F size        = t_bitmap->GetSize();
	const float       left        = snapped(t_left, t_scale);
	const float       top         = snapped(t_middle - size.height * 0.5f, t_scale);
	const D2D1_RECT_F destination = D2D1::RectF(left, top, left + size.width, top + size.height);

	t_target->DrawBitmap(t_bitmap, destination, t_opacity, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
}

auto draw_soft_shadow(ID2D1RenderTarget* t_target, ID2D1SolidColorBrush* t_brush, const D2D1_RECT_F& t_shape, float t_radius, float t_strength = 1.0f) -> void
{
	const float step        = (K_SHADOW_MARGIN - K_SHADOW_DROP) / static_cast<float>(K_SHADOW_LAYERS);
	const float layer_alpha = K_SHADOW_ALPHA * t_strength / static_cast<float>(K_SHADOW_LAYERS);
	t_brush->SetColor(D2D1::ColorF(0.0f, 0.0f, 0.0f, layer_alpha));

	for (u32 layer = K_SHADOW_LAYERS; layer > 0; layer -= 1) {
		const float             spread = static_cast<float>(layer) * step;
		const float             radius = t_radius + spread;
		const D2D1_RECT_F       area   = D2D1::RectF(t_shape.left - spread, t_shape.top - spread + K_SHADOW_DROP, t_shape.right + spread, t_shape.bottom + spread + K_SHADOW_DROP);
		const D2D1_ROUNDED_RECT shadow{area, radius, radius};

		t_target->FillRoundedRectangle(shadow, t_brush);
	}
}

auto paint_body(ID2D1RenderTarget* t_target, ID2D1SolidColorBrush* t_brush, const os::TrayColors& t_colors, const D2D1_RECT_F& t_shape, float t_radius, Color t_edge, float t_scale) -> void
{
	const float             half = 0.5f / t_scale;
	const D2D1_ROUNDED_RECT body{t_shape, t_radius, t_radius};
	const D2D1_ROUNDED_RECT edge{D2D1::RectF(t_shape.left + half, t_shape.top + half, t_shape.right - half, t_shape.bottom - half), t_radius, t_radius};

	t_brush->SetColor(to_d2d(t_colors.background));
	t_target->FillRoundedRectangle(body, t_brush);
	t_brush->SetColor(to_d2d(t_edge));
	t_target->DrawRoundedRectangle(edge, t_brush, 1.0f / t_scale);
}

auto fill_gradient(ID2D1RenderTarget* t_target, const D2D1_RECT_F& t_area, D2D1_POINT_2F t_from, D2D1_POINT_2F t_to, std::span<const D2D1_GRADIENT_STOP> t_stops) -> void
{
	ComPtr<ID2D1GradientStopCollection> collection;
	ComPtr<ID2D1LinearGradientBrush>    brush;
	if (FAILED(t_target->CreateGradientStopCollection(t_stops.data(), static_cast<UINT32>(t_stops.size()), &collection))) return;
	if (FAILED(t_target->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties(t_from, t_to), collection.Get(), &brush))) return;

	t_target->FillRectangle(t_area, brush.Get());
}

auto paint_edge_shadows(ID2D1RenderTarget* t_target, const Painter& t_painter, const Panel& t_panel) -> void
{
	const float inset = 1.0f / t_painter.scale;
	const float width = t_panel.frame.right - t_panel.frame.left;

	const auto shade = [&](float t_hidden, float t_edge, float t_fade_to) {
		const float strength = std::min(t_hidden / K_EDGE_SHADOW_TRAVEL, 1.0f);
		if (strength <= 0.0f) return;

		const D2D1_GRADIENT_STOP stops[] = {
			{0.0f, to_d2d(t_painter.colors.shadow, K_EDGE_SHADOW_ALPHA * strength)},
			{1.0f, to_d2d(t_painter.colors.shadow, 0.0f)},
		};
		const D2D1_RECT_F band = D2D1::RectF(inset, std::min(t_edge, t_fade_to), width - inset, std::max(t_edge, t_fade_to));

		fill_gradient(t_target, band, D2D1::Point2F(0.0f, t_edge), D2D1::Point2F(0.0f, t_fade_to), stops);
	};

	const float hidden_above = t_panel.scroll.offset;
	const float hidden_below = max_scroll(t_panel) - t_panel.scroll.offset;
	const float top_edge     = inset;
	const float bottom_edge  = t_panel.height - inset;

	shade(hidden_above, top_edge, top_edge + K_EDGE_SHADOW_HEIGHT);
	shade(hidden_below, bottom_edge, bottom_edge - K_EDGE_SHADOW_HEIGHT);
}

auto paint_scrollbar(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const Panel& t_panel) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	const Scroll&         scroll = t_panel.scroll;
	const float           width  = K_SCROLLBAR_THIN + (K_SCROLLBAR_WIDE - K_SCROLLBAR_THIN) * scroll.thickness;
	const float           inset  = (K_SCROLLBAR_WIDE - width) * 0.5f;
	const float           round  = width * 0.5f;
	const D2D1_RECT_F     track  = track_rect(t_panel);
	const D2D1_RECT_F     thumb  = thumb_rect(t_panel);

	const D2D1_ROUNDED_RECT shown_track{D2D1::RectF(track.left + inset, track.top, track.right - inset, track.bottom), round, round};
	const D2D1_ROUNDED_RECT shown_thumb{D2D1::RectF(thumb.left + inset, thumb.top, thumb.right - inset, thumb.bottom), round, round};

	Color lit = mix(colors.scroll_thumb, colors.text, K_THUMB_HOVER_STRENGTH);
	lit.a     = colors.scroll_thumb.a;

	const bool  thumb_lit   = scroll.grab || scroll.over_thumb;
	const Color thumb_color = thumb_lit ? lit : colors.scroll_thumb;

	if (scroll.thickness > 0.001f) {
		t_brush->SetColor(to_d2d(colors.separator, scroll.thickness));
		t_target->FillRoundedRectangle(shown_track, t_brush);
	}

	t_brush->SetColor(to_d2d(thumb_color));
	t_target->FillRoundedRectangle(shown_thumb, t_brush);
}

[[nodiscard]] auto caret_size(IDWriteFactory* t_writer, IDWriteTextFormat* t_format, std::string_view t_shown, u32 t_cursor) -> Vec2
{
	if (caret_style() == CaretStyle::BAR) return Vec2{K_CARET_WIDTH, K_TEXT_LINE_HEIGHT};

	const usize next  = next_codepoint(t_shown, t_cursor);
	const float under = next > t_cursor ? utf8_width(t_writer, t_format, t_shown.substr(t_cursor, next - t_cursor)) : text_width(t_writer, t_format, K_END_OF_TEXT_CELL);
	const float width = std::max(under, K_CARET_WIDTH);

	return Vec2{width, caret_style() == CaretStyle::BLOCK ? K_TEXT_LINE_HEIGHT : K_UNDERLINE_CARET_HEIGHT};
}

struct TextFieldLook {
	const TextEditor& editor;
	D2D1_RECT_F       text;
	float             scroll;
	bool              focused;
	std::wstring_view placeholder;
	Color             placeholder_color;
};

struct CaretLook {
	const TextEditor*  editor = nullptr;
	const CaretMotion* motion = nullptr;
	D2D1_RECT_F        text{};
	float              scroll  = 0.0f;
	bool               blinked = false;
};

auto paint_typed_text(ID2D1RenderTarget* t_target, const Painter& t_painter, const TextEditor& t_editor, const D2D1_RECT_F& t_text, float t_scroll, Color t_color, const auto& t_paint) -> void
{
	IDWriteTextFormat* body = t_painter.formats->body.Get();
	char               mask[K_TEXT_INPUT_CAPACITY];
	const WideText     wide{t_editor.shown_text(mask)};
	const float        origin = t_text.left - t_scroll;
	const float        width  = text_width(t_painter.writer, body, wide.view());

	draw_label(t_target, body, wide.view(), origin, origin + width + K_FORM_FIELD_PADDING, t_text, t_paint(t_color));
}

auto paint_text_field(ID2D1RenderTarget* t_target, const Painter& t_painter, const TextFieldLook& t_look, const auto& t_paint) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	IDWriteTextFormat*    body   = t_painter.formats->body.Get();
	const D2D1_RECT_F     text   = t_look.text;

	t_target->PushAxisAlignedClip(D2D1::RectF(text.left, text.top - K_TEXT_CLIP_BLEED, text.right, text.bottom + K_TEXT_CLIP_BLEED), D2D1_ANTIALIAS_MODE_ALIASED);

	if (t_look.focused && t_look.editor.has_selection()) {
		char                   mask[K_TEXT_INPUT_CAPACITY];
		const std::string_view shown  = t_look.editor.shown_text(mask);
		const TextRange        range  = t_look.editor.selection();
		const float            origin = text.left - t_look.scroll;
		const float            start  = origin + utf8_width(t_painter.writer, body, shown.substr(0, range.start));
		const float            end    = origin + utf8_width(t_painter.writer, body, shown.substr(0, range.end));

		t_target->FillRectangle(D2D1::RectF(start, text.top, end, text.bottom), t_paint(colors.accent, K_SELECTION_ALPHA));
	}

	if (t_look.editor.value().empty()) {
		draw_label(t_target, body, t_look.placeholder, text.left, text.right, text, t_paint(t_look.placeholder_color));
	} else {
		paint_typed_text(t_target, t_painter, t_look.editor, text, t_look.scroll, colors.text, t_paint);
	}

	t_target->PopAxisAlignedClip();
}

auto fill_caret_trail(ID2D1RenderTarget* t_target, const Painter& t_painter, const CaretTrail& t_trail, const CaretMotion& t_caret, Vec2 t_size) -> void
{
	ComPtr<ID2D1PathGeometry> outline;
	ComPtr<ID2D1GeometrySink> sink;
	if (FAILED(t_painter.factory->CreatePathGeometry(&outline)) || FAILED(outline->Open(&sink))) return;

	sink->BeginFigure(D2D1::Point2F(t_trail.points[0].x, t_trail.points[0].y), D2D1_FIGURE_BEGIN_FILLED);

	for (const Vec2 point : std::span{t_trail.points}.subspan(1, t_trail.count - 1)) {
		sink->AddLine(D2D1::Point2F(point.x, point.y));
	}

	sink->EndFigure(D2D1_FIGURE_END_CLOSED);
	sink->Close();

	const std::span<const Color> colors{t_trail.colors, t_trail.count};
	const Color                  head  = *std::ranges::max_element(colors, {}, &Color::a);
	const Color                  faint = *std::ranges::min_element(colors, {}, &Color::a);
	const D2D1_GRADIENT_STOP     stops[]{{0.0f, to_d2d(head)}, {1.0f, to_d2d(faint)}};
	const D2D1_POINT_2F          from = D2D1::Point2F(t_caret.head().x + t_size.x * 0.5f, t_caret.head().y + t_size.y * 0.5f);
	const D2D1_POINT_2F          to   = D2D1::Point2F(t_caret.tail().x + t_size.x * 0.5f, t_caret.tail().y + t_size.y * 0.5f);

	ComPtr<ID2D1GradientStopCollection> gradient;
	ComPtr<ID2D1LinearGradientBrush>    brush;
	if (FAILED(t_target->CreateGradientStopCollection(stops, static_cast<UINT32>(std::size(stops)), &gradient))) return;
	if (FAILED(t_target->CreateLinearGradientBrush(D2D1::LinearGradientBrushProperties(from, to), gradient.Get(), &brush))) return;

	t_target->FillGeometry(outline.Get(), brush.Get());
}

auto paint_caret(ID2D1RenderTarget* t_target, const Painter& t_painter, const CaretLook& t_look, const auto& t_paint) -> void
{
	if (!t_look.blinked || t_look.editor == nullptr || t_look.motion == nullptr) return;

	const CaretMotion&     motion = *t_look.motion;
	const Color            color  = t_painter.colors.accent;
	char                   mask[K_TEXT_INPUT_CAPACITY];
	const std::string_view shown = t_look.editor->shown_text(mask);
	const Vec2             size  = caret_size(t_painter.writer, t_painter.formats->body.Get(), shown, t_look.editor->cursor());
	const CaretTrail       trail = motion.trail(Vec2{}, size, color);
	const D2D1_RECT_F      head  = D2D1::RectF(motion.head().x, motion.head().y, motion.head().x + size.x, motion.head().y + size.y);

	if (trail.count > 0) {
		fill_caret_trail(t_target, t_painter, trail, motion, size);
	}

	t_target->FillRectangle(head, t_paint(color));

	if (caret_style() == CaretStyle::BLOCK) {
		t_target->PushAxisAlignedClip(head, D2D1_ANTIALIAS_MODE_ALIASED);
		paint_typed_text(t_target, t_painter, *t_look.editor, t_look.text, t_look.scroll, t_painter.colors.accent_ink, t_paint);
		t_target->PopAxisAlignedClip();
	}
}

[[nodiscard]] auto password_submit_rect(const D2D1_RECT_F& t_field) -> D2D1_RECT_F
{
	const float middle = (t_field.top + t_field.bottom) * 0.5f;
	const float inset  = (t_field.bottom - t_field.top - K_FIELD_SUBMIT_SIZE) * 0.5f;

	return D2D1::RectF(t_field.right - inset - K_FIELD_SUBMIT_SIZE, middle - K_FIELD_SUBMIT_SIZE * 0.5f, t_field.right - inset, middle + K_FIELD_SUBMIT_SIZE * 0.5f);
}

[[nodiscard]] auto password_field_rect(const D2D1_RECT_F& t_row) -> D2D1_RECT_F
{
	return D2D1::RectF(t_row.left, t_row.top, t_row.right, t_row.top + K_FIELD_HEIGHT);
}

[[nodiscard]] auto password_text_box(const D2D1_RECT_F& t_row, float t_shift) -> D2D1_RECT_F
{
	const D2D1_RECT_F frame  = password_field_rect(D2D1::RectF(t_row.left + t_shift, t_row.top, t_row.right + t_shift, t_row.bottom));
	const D2D1_RECT_F submit = password_submit_rect(frame);
	const float       middle = (frame.top + frame.bottom) * 0.5f;

	return D2D1::RectF(frame.left + K_FIELD_PADDING, middle - K_TEXT_LINE_HEIGHT * 0.5f, submit.left - K_ICON_GAP, middle + K_TEXT_LINE_HEIGHT * 0.5f);
}

auto paint_password_field(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const D2D1_RECT_F& t_row) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	const PasswordField&  field  = t_painter.password;
	const float           scale  = t_painter.scale;

	const auto paint = [&](Color t_color, float t_opacity = 1.0f) {
		t_brush->SetColor(to_d2d(t_color, t_opacity));
		return t_brush;
	};

	if (field.editor == nullptr) return;

	const D2D1_RECT_F       frame  = password_field_rect(D2D1::RectF(t_row.left + field.shift, t_row.top, t_row.right + field.shift, t_row.bottom));
	const D2D1_ROUNDED_RECT shape  = {frame, K_FIELD_RADIUS, K_FIELD_RADIUS};
	const float             middle = (frame.top + frame.bottom) * 0.5f;
	const D2D1_RECT_F       submit = password_submit_rect(frame);
	const D2D1_RECT_F       text   = password_text_box(t_row, field.shift);
	const D2D1_RECT_F       hint   = D2D1::RectF(t_row.left, frame.bottom + K_FIELD_HINT_GAP, t_row.right, frame.bottom + K_FIELD_HINT_GAP + K_FIELD_HINT_HEIGHT);
	const Color             edge   = field.wrong ? colors.error : colors.accent;
	const bool              typed  = !field.editor->value().empty();
	const float             glow   = K_FIELD_GLOW_WIDTH * 0.5f;

	const TextFieldLook look{
		.editor            = *field.editor,
		.text              = text,
		.scroll            = field.scroll,
		.focused           = true,
		.placeholder       = K_PASSWORD_PLACEHOLDER,
		.placeholder_color = colors.text_disabled,
	};

	const D2D1_ROUNDED_RECT halo{D2D1::RectF(frame.left - glow, frame.top - glow, frame.right + glow, frame.bottom + glow), K_FIELD_RADIUS + glow, K_FIELD_RADIUS + glow};

	t_target->DrawRoundedRectangle(halo, paint(edge, K_FIELD_GLOW_ALPHA), K_FIELD_GLOW_WIDTH);
	t_target->FillRoundedRectangle(shape, paint(colors.text, K_FIELD_FILL_ALPHA));
	t_target->DrawRoundedRectangle(shape, paint(edge), 1.0f / scale);
	paint_text_field(t_target, t_painter, look, paint);
	draw_label(t_target, t_painter.formats->caption.Get(), field.wrong ? K_WRONG_PASSWORD_HINT : K_UNLOCK_HINT, hint.left, hint.right, hint, paint(field.wrong ? colors.error : colors.text_disabled));

	const D2D1_POINT_2F center = D2D1::Point2F((submit.left + submit.right) * 0.5f, middle);
	const D2D1_RECT_F   glyph  = centered_box(center.x - K_CHEVRON_SIZE * 0.5f, middle, K_CHEVRON_SIZE, scale);

	if (field.unlocking) {
		D2D1::Matrix3x2F upright;
		t_target->GetTransform(&upright);

		t_target->SetTransform(D2D1::Matrix3x2F::Rotation(field.spin * 360.0f, center) * upright);
		draw_glyph(t_target, t_painter, Glyph::REFRESH, centered_box(center.x - K_GLYPH_SIZE * 0.5f, middle, K_GLYPH_SIZE, scale), paint(colors.accent));
		t_target->SetTransform(upright);
		return;
	}

	const CaretLook caret{.editor = field.editor, .motion = field.caret, .text = text, .scroll = field.scroll, .blinked = field.blinked};
	paint_caret(t_target, t_painter, caret, paint);

	const D2D1_ROUNDED_RECT button{submit, K_FIELD_SUBMIT_RADIUS, K_FIELD_SUBMIT_RADIUS};

	if (typed) {
		t_target->FillRoundedRectangle(button, paint(colors.accent));
		draw_glyph(t_target, t_painter, Glyph::ARROW, glyph, paint(colors.accent_ink));
	} else {
		t_target->FillRoundedRectangle(button, paint(colors.text, K_FIELD_IDLE_SUBMIT));
		draw_glyph(t_target, t_painter, Glyph::ARROW, glyph, paint(colors.text_dim));
	}
}

[[nodiscard]] auto row_box(const Panel& t_panel, const Row& t_row) -> D2D1_RECT_F
{
	const float width = t_panel.frame.right - t_panel.frame.left;
	const float top   = t_row.top + t_row.offset;

	return D2D1::RectF(K_PANEL_PADDING, top, width - K_PANEL_PADDING - t_panel.gutter, top + t_row.height);
}

[[nodiscard]] auto rows_height(const Panel& t_panel) -> float
{
	float height = 0.0f;
	for (const Row& row : t_panel.rows) {
		height += row.height;
	}

	return height;
}

[[nodiscard]] auto is_tile(const Row& t_row) -> bool
{
	return t_row.kind == RowKind::GAME || t_row.kind == RowKind::NOTE;
}

[[nodiscard]] auto rail_box(const Row& t_row) -> D2D1_RECT_F
{
	const float width = is_tile(t_row) ? K_TILE_SIZE : K_TOOL_WIDTH;
	const float left  = (K_RAIL_WIDTH - width) * 0.5f;

	return D2D1::RectF(left, t_row.top, left + width, t_row.top + t_row.height);
}

[[nodiscard]] auto hairline_alpha(const os::TrayColors& t_colors) -> float
{
	return luminance(t_colors.background) > K_LIGHT_BACKGROUND ? K_LIGHT_HAIRLINE_ALPHA : K_HAIRLINE_ALPHA;
}

[[nodiscard]] auto push_rounded_clip(ID2D1RenderTarget* t_target, ID2D1Factory* t_factory, const D2D1_ROUNDED_RECT& t_shape) -> bool
{
	ComPtr<ID2D1RoundedRectangleGeometry> clip;
	if (FAILED(t_factory->CreateRoundedRectangleGeometry(t_shape, &clip))) return false;

	t_target->PushLayer(D2D1::LayerParameters(D2D1::InfiniteRect(), clip.Get()), nullptr);

	return true;
}

auto paint_shine(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_shape, float t_radius, const auto& t_paint) -> void
{
	const float hair = 1.0f / t_painter.scale;

	t_target->FillRectangle(D2D1::RectF(t_shape.left + t_radius, t_shape.top + hair, t_shape.right - t_radius, t_shape.top + hair * 2.0f), t_paint(K_SHINE_COLOR, K_SHINE_ALPHA));
}

auto paint_hairline(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_shape, float t_radius, Color t_color, const auto& t_paint, float t_opacity = 1.0f) -> void
{
	const float             hair = 1.0f / t_painter.scale;
	const float             half = hair * 0.5f;
	const D2D1_ROUNDED_RECT edge{D2D1::RectF(t_shape.left + half, t_shape.top + half, t_shape.right - half, t_shape.bottom - half), t_radius, t_radius};

	t_target->DrawRoundedRectangle(edge, t_paint(t_color, hairline_alpha(t_painter.colors) * t_opacity), hair);
}

auto paint_row_button(ID2D1RenderTarget* t_target, const D2D1_RECT_F& t_box, bool t_lit, float t_hover, const auto& t_paint, const os::TrayColors& t_colors) -> void
{
	if (!t_lit) return;

	const D2D1_POINT_2F center = D2D1::Point2F((t_box.left + t_box.right) * 0.5f, (t_box.top + t_box.bottom) * 0.5f);
	const float         radius = (t_box.right - t_box.left) * 0.5f;

	t_target->FillEllipse(D2D1::Ellipse(center, radius, radius), t_paint(t_colors.text, K_ROW_BUTTON_HOVER * t_hover));
}

auto paint_skeleton(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_bar, const auto& t_paint) -> void
{
	const float             radius = (t_bar.bottom - t_bar.top) * 0.5f;
	const D2D1_ROUNDED_RECT bar{t_bar, radius, radius};
	const float             width  = t_bar.right - t_bar.left;
	const float             reach  = width * K_SHIMMER_WIDTH;
	const float             center = t_bar.left - reach + (width + reach * 2.0f) * t_painter.shimmer;

	t_target->FillRoundedRectangle(bar, t_paint(t_painter.colors.text, K_SKELETON_ALPHA));

	const D2D1_GRADIENT_STOP stops[]{
		{0.0f, to_d2d(t_painter.colors.text, 0.0f)},
		{0.5f, to_d2d(t_painter.colors.text, K_SHIMMER_ALPHA)},
		{1.0f, to_d2d(t_painter.colors.text, 0.0f)},
	};

	ComPtr<ID2D1GradientStopCollection> collection;
	ComPtr<ID2D1LinearGradientBrush>    gleam;
	if (FAILED(t_target->CreateGradientStopCollection(stops, static_cast<UINT32>(std::size(stops)), &collection))) return;

	const D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES line = D2D1::LinearGradientBrushProperties(D2D1::Point2F(center - reach, t_bar.top), D2D1::Point2F(center + reach, t_bar.top));
	if (FAILED(t_target->CreateLinearGradientBrush(line, collection.Get(), &gleam))) return;

	t_target->FillRoundedRectangle(bar, gleam.Get());
}

auto paint_account_name(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, const D2D1_RECT_F& t_line, const auto& t_paint) -> void
{
	IDWriteTextFormat* strong     = t_painter.formats->strong.Get();
	const float        name_width = std::min(text_width(t_painter.writer, strong, t_row.label), t_line.right - t_line.left);
	const float        note_left  = t_line.left + name_width + K_NOTE_GAP;

	draw_label(t_target, strong, t_row.label, t_line.left, t_line.left + name_width, t_line, t_paint(t_painter.colors.text));

	if (!t_row.note.empty() && note_left < t_line.right) {
		draw_label(t_target, t_painter.formats->caption.Get(), t_row.note, note_left, t_line.right, t_line, t_paint(t_painter.colors.text_disabled));
	}
}

[[nodiscard]] auto tier_ink(const os::TrayColors& t_colors, bool t_unranked, std::optional<Color> t_tier_color) -> Color
{
	return t_unranked || !t_tier_color ? t_colors.text_disabled : *t_tier_color;
}

auto paint_account_standing(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, const D2D1_RECT_F& t_line, const auto& t_paint) -> void
{
	const os::TrayColors& colors  = t_painter.colors;
	const TextFormats&    formats = *t_painter.formats;
	const float           middle  = (t_line.top + t_line.bottom) * 0.5f;

	if (t_row.looking_up) {
		const float right = std::min(t_line.left + K_SKELETON_WIDTH, t_line.right);
		paint_skeleton(t_target, t_painter, D2D1::RectF(t_line.left, middle - K_SKELETON_HEIGHT * 0.5f, right, middle + K_SKELETON_HEIGHT * 0.5f), t_paint);
		return;
	}

	const auto& crests = t_painter.images->crests;
	const auto  found  = t_row.crest ? crests.find(*t_row.crest) : crests.end();
	float       left   = t_line.left;

	if (found != crests.end() && found->second) {
		draw_bitmap(t_target, found->second.Get(), left, middle, t_painter.scale, t_row.unranked ? K_UNRANKED_OPACITY : 1.0f);
		left += K_CREST_SIZE + K_DETAIL_GAP;
	}

	if (!t_row.tier.empty()) {
		draw_tracked(t_target, t_painter.writer, formats.caps.Get(), t_row.tier, K_TIER_TRACKING, left, t_line.right, t_line, t_paint(tier_ink(colors, t_row.unranked, t_row.tier_color)));
		left += t_row.tier_width + K_DETAIL_GAP;
	}

	draw_label(t_target, formats.caption.Get(), t_row.points, left, t_line.right, t_line, t_paint(colors.text_dim));
}

auto draw_frame(ID2D1RenderTarget* t_target, ID2D1Bitmap* t_frame, D2D1_POINT_2F t_center, float t_center_from_top, float t_scale) -> void
{
	const D2D1_SIZE_F size = t_frame->GetSize();
	const float       left = snapped(t_center.x - size.width * 0.5f, t_scale);
	const float       top  = snapped(t_center.y - size.height * t_center_from_top, t_scale);

	t_target->DrawBitmap(t_frame, D2D1::RectF(left, top, left + size.width, top + size.height), 1.0f, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
}

auto paint_avatar(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, D2D1_POINT_2F t_center) -> void
{
	const MenuImages& images = *t_painter.images;
	auto              face   = images.avatars.find(*t_row.avatar);

	if (face == images.avatars.end() || !face->second) {
		face = images.avatars.find(K_DEFAULT_PROFILE_ICON);
	}

	if (face != images.avatars.end() && face->second) {
		draw_bitmap(t_target, face->second.Get(), t_center.x - K_AVATAR_SIZE * 0.5f, t_center.y, t_painter.scale, t_row.blank_avatar ? K_BLANK_AVATAR_OPACITY : 1.0f);
	}

	const auto frame = t_row.frame ? images.frames.find(*t_row.frame) : images.frames.end();

	if (frame != images.frames.end() && frame->second) {
		draw_frame(t_target, frame->second.Get(), t_center, t_row.frame_center_from_top, t_painter.scale);
	}
}

auto paint_account_row(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, const D2D1_RECT_F& t_box, const auto& t_paint) -> void
{
	const os::TrayColors& colors       = t_painter.colors;
	const float           middle       = (t_box.top + t_box.bottom) * 0.5f;
	const float           region_right = t_box.right - K_REGION_INSET;
	const float           region_room  = std::max(K_REGION_MIN_WIDTH, t_row.detail_width);
	const float           text_left    = t_row.avatar ? t_box.left + K_AVATAR_SLOT_INSET + K_AVATAR_SLOT + K_AVATAR_TEXT_GAP : t_box.left + K_ACCOUNT_TEXT_INSET;
	const float           text_right   = t_row.detail.empty() ? region_right : region_right - region_room - K_REGION_GAP;
	const bool            has_details  = t_row.looking_up || t_row.crest || !t_row.tier.empty() || !t_row.points.empty();
	const float           block        = has_details ? K_NAME_LINE_HEIGHT + K_ACCOUNT_LINE_GAP + K_DETAIL_LINE_HEIGHT : K_NAME_LINE_HEIGHT;
	const float           name_top     = middle - block * 0.5f;
	const D2D1_RECT_F     name_line    = D2D1::RectF(text_left, name_top, text_right, name_top + K_NAME_LINE_HEIGHT);
	const float           detail_top   = name_line.bottom + K_ACCOUNT_LINE_GAP;
	const D2D1_RECT_F     detail_line  = D2D1::RectF(text_left, detail_top, text_right, detail_top + K_DETAIL_LINE_HEIGHT);

	if (t_row.hover > 0.0f) {
		t_target->FillRoundedRectangle(D2D1_ROUNDED_RECT{t_box, K_ROW_RADIUS, K_ROW_RADIUS}, t_paint(colors.text, K_ACCOUNT_HOVER_ALPHA * t_row.hover));
	}

	if (t_row.avatar) {
		paint_avatar(t_target, t_painter, t_row, D2D1::Point2F(t_box.left + K_AVATAR_SLOT_INSET + K_AVATAR_SLOT * 0.5f, middle));
	}

	paint_account_name(t_target, t_painter, t_row, name_line, t_paint);

	if (has_details) {
		paint_account_standing(t_target, t_painter, t_row, detail_line, t_paint);
	}

	if (!t_row.detail.empty()) {
		draw_tracked(t_target, t_painter.writer, t_painter.formats->caps.Get(), t_row.detail, K_CAPS_TRACKING, region_right - t_row.detail_width, region_right, t_box, t_paint(colors.text_disabled));
	}
}

auto paint_note(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, const D2D1_RECT_F& t_box, const auto& t_paint) -> void
{
	IDWriteTextFormat* body   = t_painter.formats->body.Get();
	const float        label  = text_width(t_painter.writer, body, t_row.label);
	const float        glyph  = t_row.glyph == Glyph::NONE ? 0.0f : K_GLYPH_SIZE + K_ICON_GAP;
	const float        left   = std::max(t_box.left, snapped((t_box.left + t_box.right - glyph - label) * 0.5f, t_painter.scale));
	const float        middle = (t_box.top + t_box.bottom) * 0.5f;
	ID2D1Brush*        ink    = t_paint(t_painter.colors.text_disabled);

	if (t_row.glyph != Glyph::NONE) {
		draw_glyph(t_target, t_painter, t_row.glyph, centered_box(left, middle, K_GLYPH_SIZE, t_painter.scale), ink);
	}

	draw_label(t_target, body, t_row.label, left + glyph, t_box.right, t_box, ink);
}

auto paint_heading(ID2D1RenderTarget* t_target, const Painter& t_painter, const Row& t_row, const D2D1_RECT_F& t_box, const auto& t_paint) -> void
{
	const D2D1_RECT_F title   = D2D1::RectF(t_box.left, t_box.top, t_box.right, t_box.top + K_HEADING_TITLE);
	const D2D1_RECT_F caption = D2D1::RectF(t_box.left, title.bottom, t_box.right, title.bottom + K_HEADING_CAPTION);

	draw_label(t_target, t_painter.formats->hero_title.Get(), t_row.label, title.left, title.right, title, t_paint(t_painter.colors.text));
	draw_label(t_target, t_painter.formats->caption.Get(), t_row.detail, caption.left, caption.right, caption, t_paint(t_painter.colors.text_dim));
}

[[nodiscard]] auto is_raised(const Row& t_row, std::optional<RaisedRow> t_raised) -> bool
{
	return t_raised && t_row.kind == RowKind::ACCOUNT && t_row.id == t_raised->id;
}

auto paint_raised_row(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const Panel& t_panel, RaisedRow t_raised, const auto& t_paint) -> void
{
	const auto row = std::ranges::find_if(t_panel.rows, [t_raised](const Row& t_row) { return is_raised(t_row, t_raised); });
	if (row == t_panel.rows.end()) return;

	Row shown    = *row;
	shown.top    = t_raised.top;
	shown.offset = 0.0f;
	shown.hover  = 0.0f;

	const D2D1_RECT_F box = row_box(t_panel, shown);

	if (t_raised.lift > 0.0f) {
		draw_soft_shadow(t_target, t_brush, box, K_ROW_RADIUS, t_raised.lift);
		t_target->FillRoundedRectangle(D2D1_ROUNDED_RECT{box, K_ROW_RADIUS, K_ROW_RADIUS}, t_paint(t_painter.colors.background, t_raised.lift));
		paint_hairline(t_target, t_painter, box, K_ROW_RADIUS, t_painter.colors.border, t_paint, t_raised.lift);
	}

	paint_account_row(t_target, t_painter, shown, box, t_paint);
}

auto paint_row_rule(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_box, float t_hidden, const auto& t_paint) -> void
{
	const float hair = 1.0f / t_painter.scale;
	const float y    = snapped(t_box.top, t_painter.scale);

	t_target->FillRectangle(D2D1::RectF(t_box.left + K_ROW_RULE_LEFT, y, t_box.right - K_ROW_RULE_RIGHT, y + hair), t_paint(t_painter.colors.separator, K_ROW_RULE_ALPHA * (1.0f - t_hidden)));
}

auto paint_panel(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const Panel& t_panel, std::optional<RaisedRow> t_raised, const D2D1::Matrix3x2F& t_base) -> void
{
	const os::TrayColors& colors = t_painter.colors;

	const auto paint = [&](Color t_color, float t_opacity = 1.0f) {
		t_brush->SetColor(to_d2d(t_color, t_opacity));
		return t_brush;
	};

	const bool        scrolls = t_panel.gutter > 0.0f;
	const D2D1_RECT_F rows_window{t_panel.frame.left, t_panel.frame.top + K_LIST_TOP, t_panel.frame.right, t_panel.frame.bottom - K_PANEL_PADDING};

	t_target->SetTransform(t_base);
	t_target->PushAxisAlignedClip(scrolls ? rows_window : t_panel.frame, D2D1_ANTIALIAS_MODE_ALIASED);

	const D2D1::Matrix3x2F rows_origin = D2D1::Matrix3x2F::Translation(t_panel.frame.left, t_panel.frame.top - t_panel.scroll.offset);
	t_target->SetTransform(rows_origin * t_base);

	for (const usize index : std::views::iota(usize{0}, t_panel.rows.size())) {
		const Row& row = t_panel.rows[index];
		if (is_raised(row, t_raised)) continue;

		const D2D1_RECT_F box = row_box(t_panel, row);

		switch (row.kind) {
			using enum RowKind;

			case ACCOUNT: {
				const Row* above = index > 0 ? &t_panel.rows[index - 1] : nullptr;

				if (above != nullptr && above->kind == ACCOUNT) {
					paint_row_rule(t_target, t_painter, box, std::max(row.hover, above->hover), paint);
				}

				paint_account_row(t_target, t_painter, row, box, paint);
				break;
			}

			case OPTION: {
				const bool  chosen = t_panel.selected == index;
				const float fill   = std::max(K_OPTION_HOVER_ALPHA * row.hover, chosen ? K_OPTION_CHOSEN_ALPHA : 0.0f);

				if (fill > 0.0f) {
					t_target->FillRoundedRectangle(D2D1_ROUNDED_RECT{box, K_ROW_RADIUS, K_ROW_RADIUS}, paint(colors.accent, fill));
				}

				draw_label(t_target, t_painter.formats->body.Get(), row.label, box.left + K_ROW_INSET, box.right - K_ROW_INSET, box, paint(colors.text));
				break;
			}

			case NOTE: {
				paint_note(t_target, t_painter, row, box, paint);
				break;
			}

			case HEADING: {
				paint_heading(t_target, t_painter, row, box, paint);
				break;
			}

			case PASSWORD: {
				paint_password_field(t_target, t_painter, t_brush, box);
				break;
			}

			case GAME:
			case ACTION: {
				break;
			}
		}
	}

	if (t_raised) {
		paint_raised_row(t_target, t_painter, t_brush, t_panel, *t_raised, paint);
	}

	t_target->SetTransform(t_base);
	t_target->PopAxisAlignedClip();

	if (scrolls) {
		t_target->SetTransform(D2D1::Matrix3x2F::Translation(t_panel.frame.left, t_panel.frame.top) * t_base);
		paint_edge_shadows(t_target, t_painter, t_panel);
		paint_scrollbar(t_target, t_painter, t_brush, t_panel);
	}

	t_target->SetTransform(t_base);
}

auto paint_rail(ID2D1RenderTarget* t_target, const Painter& t_painter, const Panel& t_rail, std::optional<float> t_marker, const auto& t_paint) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	const MenuImages&     images = *t_painter.images;
	const float           scale  = t_painter.scale;

	D2D1::Matrix3x2F base;
	t_target->GetTransform(&base);
	t_target->SetTransform(D2D1::Matrix3x2F::Translation(t_rail.frame.left, t_rail.frame.top) * base);

	for (const Row& row : t_rail.rows) {
		const D2D1_RECT_F       box = rail_box(row);
		const D2D1_ROUNDED_RECT shape{box, K_ROW_RADIUS, K_ROW_RADIUS};
		const float             center = (box.left + box.right) * 0.5f;
		const float             middle = (box.top + box.bottom) * 0.5f;

		if (row.kind == RowKind::GAME) {
			const float  fill    = std::max(K_TILE_HOVER_ALPHA * row.hover, K_TILE_CHOSEN_ALPHA * row.chosen);
			const float  opacity = lerp(K_TILE_IDLE_OPACITY, 1.0f, std::max(row.hover, row.chosen));
			const float  left    = center - K_TILE_ICON_SIZE * 0.5f;
			ID2D1Bitmap* icon    = row.icon && *row.icon < os::K_TRAY_MAX_GAMES ? images.rail_icons[*row.icon].Get() : nullptr;

			t_target->FillRoundedRectangle(shape, t_paint(colors.text, fill));

			if (icon != nullptr) {
				draw_bitmap(t_target, icon, left, middle, scale, opacity);
			} else {
				t_target->FillRoundedRectangle(D2D1_ROUNDED_RECT{centered_box(left, middle, K_TILE_ICON_SIZE, scale), K_ICON_RADIUS, K_ICON_RADIUS}, t_paint(colors.text_disabled, opacity));
			}

			continue;
		}

		if (row.kind == RowKind::NOTE) {
			t_target->FillRoundedRectangle(shape, t_paint(colors.text, K_LOCK_MARK_ALPHA));
			paint_shine(t_target, t_painter, box, K_ROW_RADIUS, t_paint);
			paint_hairline(t_target, t_painter, box, K_ROW_RADIUS, colors.border, t_paint);
			draw_glyph(t_target, t_painter, row.glyph, centered_box(center - K_GLYPH_SIZE * 0.5f, middle, K_GLYPH_SIZE, scale), t_paint(colors.text_dim));
			continue;
		}

		if (row.kind != RowKind::ACTION) continue;

		const bool        updates = row.action == os::TrayEventType::SHOW_UPDATES;
		const Color       lit     = row.destructive ? colors.error : (updates ? colors.accent : colors.text);
		const Color       ink     = updates ? colors.accent : mix(colors.text_dim, lit, row.hover);
		const float       fill    = (row.destructive ? K_DANGER_HOVER_ALPHA : K_TOOL_HOVER_ALPHA) * row.hover;
		const float       turn    = row.glyph == Glyph::REFRESH ? t_painter.update_spin * K_DEGREES_PER_TURN : 0.0f;
		const D2D1_RECT_F glyph   = centered_box(center - K_GLYPH_SIZE * 0.5f, middle, K_GLYPH_SIZE, scale);

		t_target->FillRoundedRectangle(shape, t_paint(lit, fill));
		draw_turned_glyph(t_target, t_painter, row.glyph, glyph, turn, t_paint(ink));
	}

	if (t_marker) {
		const float             top = snapped(*t_marker - K_MARKER_HEIGHT * 0.5f, scale);
		const D2D1_ROUNDED_RECT marker{D2D1::RectF(-K_MARKER_WIDTH, top, K_MARKER_WIDTH, top + K_MARKER_HEIGHT), K_MARKER_RADIUS, K_MARKER_RADIUS};

		t_target->FillRoundedRectangle(marker, t_paint(colors.text));
	}

	t_target->SetTransform(base);
}

struct Hero {
	D2D1_RECT_F       box;
	ID2D1Bitmap*      banner;
	ID2D1Bitmap*      blurred;
	std::wstring_view title;
	D2D1_RECT_F       add;
	float             add_hover;
};

[[nodiscard]] auto add_button_rect(const D2D1_RECT_F& t_hero, float t_label_width, float t_scale) -> D2D1_RECT_F
{
	const float width = K_ADD_BUTTON_PADDING_LEFT + K_ADD_BUTTON_GLYPH_SIZE + K_ADD_BUTTON_GAP + t_label_width + K_ADD_BUTTON_PADDING_RIGHT;
	const float right = snapped(t_hero.right - K_ADD_BUTTON_MARGIN, t_scale);
	const float top   = snapped(t_hero.top + K_ADD_BUTTON_MARGIN, t_scale);

	return D2D1::RectF(right - width, top, right, top + K_ADD_BUTTON_HEIGHT);
}

auto paint_add_button(ID2D1RenderTarget* t_target, const Painter& t_painter, const Hero& t_hero, const auto& t_paint) -> void
{
	const os::TrayColors&   colors = t_painter.colors;
	const D2D1_RECT_F       button = t_hero.add;
	const D2D1_ROUNDED_RECT shape{button, K_ROW_RADIUS, K_ROW_RADIUS};
	const float             middle = (button.top + button.bottom) * 0.5f;
	const D2D1_RECT_F       plus   = centered_box(button.left + K_ADD_BUTTON_PADDING_LEFT, middle, K_ADD_BUTTON_GLYPH_SIZE, t_painter.scale);

	if (t_hero.blurred != nullptr && push_rounded_clip(t_target, t_painter.factory, shape)) {
		t_target->DrawBitmap(t_hero.blurred, t_hero.box, 1.0f, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
		t_target->PopLayer();
	}

	t_target->FillRoundedRectangle(shape, t_paint(colors.background, K_GLASS_TINT_ALPHA));
	t_target->FillRoundedRectangle(shape, t_paint(colors.text, K_ADD_BUTTON_HOVER_ALPHA * t_hero.add_hover));
	paint_shine(t_target, t_painter, button, K_ROW_RADIUS, t_paint);
	paint_hairline(t_target, t_painter, button, K_ROW_RADIUS, colors.border, t_paint);
	draw_glyph(t_target, t_painter, Glyph::ADD, plus, t_paint(colors.text));
	draw_label(t_target, t_painter.formats->button.Get(), K_ADD_LABEL, plus.right + K_ADD_BUTTON_GAP, button.right - K_ADD_BUTTON_PADDING_RIGHT, button, t_paint(colors.text));
}

auto paint_hero(ID2D1RenderTarget* t_target, const Painter& t_painter, const Hero& t_hero, const auto& t_paint) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	const D2D1_RECT_F     box    = t_hero.box;
	const D2D1_RECT_F     line   = D2D1::RectF(box.left + K_HERO_INSET, box.bottom - K_HERO_TITLE_BOTTOM - K_HERO_TITLE_HEIGHT, box.right - K_HERO_INSET, box.bottom - K_HERO_TITLE_BOTTOM);
	const D2D1_RECT_F     shadow = D2D1::RectF(line.left, line.top + K_HERO_SHADOW_DROP, line.right, line.bottom + K_HERO_SHADOW_DROP);
	IDWriteTextFormat*    title  = t_painter.formats->hero_title.Get();

	if (t_hero.banner != nullptr) {
		t_target->DrawBitmap(t_hero.banner, box, 1.0f, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
		t_target->FillRectangle(box, t_paint(colors.background, K_HERO_WASH_ALPHA));
	}

	const D2D1_GRADIENT_STOP fade[]{
		{0.0f, to_d2d(colors.background, 0.0f)},
		{K_HERO_FADE_MIDDLE, to_d2d(colors.background, K_HERO_FADE_MIDDLE_ALPHA)},
		{1.0f, to_d2d(colors.background)},
	};

	fill_gradient(t_target, box, D2D1::Point2F(box.left, box.top), D2D1::Point2F(box.left, box.bottom), fade);
	draw_label(t_target, title, t_hero.title, shadow.left, shadow.right, shadow, t_paint(colors.background, K_HERO_SHADOW_ALPHA));
	draw_label(t_target, title, t_hero.title, line.left, line.right, line, t_paint(colors.text));
	paint_add_button(t_target, t_painter, t_hero, t_paint);
}

struct Tip {
	std::wstring_view label;
	float             left;
	float             middle;
	float             shown;
};

auto paint_tip(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const Tip& t_tip, const auto& t_paint) -> void
{
	const os::TrayColors&   colors  = t_painter.colors;
	IDWriteTextFormat*      caption = t_painter.formats->caption.Get();
	const float             width   = text_width(t_painter.writer, caption, t_tip.label) + K_TIP_PADDING * 2.0f;
	const float             left    = snapped(t_tip.left - K_TIP_SLIDE * (1.0f - t_tip.shown), t_painter.scale);
	const float             top     = snapped(t_tip.middle - K_TIP_HEIGHT * 0.5f, t_painter.scale);
	const D2D1_RECT_F       box     = D2D1::RectF(left, top, left + width, top + K_TIP_HEIGHT);
	const D2D1_ROUNDED_RECT shape{box, K_TIP_RADIUS, K_TIP_RADIUS};

	draw_soft_shadow(t_target, t_brush, box, K_TIP_RADIUS, K_TIP_SHADOW * t_tip.shown);
	t_target->FillRoundedRectangle(shape, t_paint(colors.background, t_tip.shown));
	paint_hairline(t_target, t_painter, box, K_TIP_RADIUS, colors.border, t_paint, t_tip.shown);
	draw_label(t_target, caption, t_tip.label, box.left + K_TIP_PADDING, box.right - K_TIP_PADDING, box, t_paint(colors.text, t_tip.shown));
}

struct FormView {
	const AccountFormState&       state;
	const FormLayout&             layout;
	std::optional<FormHit>        hot;
	std::span<const os::TrayGame> games;
	std::span<const std::wstring> game_labels;
	const MenuImages&             images;
	CaretLook                     caret;
};

[[nodiscard]] auto is_hot(const FormView& t_view, FormTarget t_target) -> bool
{
	return t_view.hot && t_view.hot->target == t_target;
}

[[nodiscard]] auto field_text_box(const FormLayout& t_layout, FormField t_field) -> D2D1_RECT_F
{
	const D2D1_RECT_F box    = t_layout.fields[t_field];
	const float       right  = t_field == FormField::PASSWORD ? t_layout.reveal.left : box.right - K_FORM_FIELD_PADDING;
	const float       middle = (box.top + box.bottom) * 0.5f;

	return D2D1::RectF(box.left + K_FORM_FIELD_PADDING, middle - K_TEXT_LINE_HEIGHT * 0.5f, right, middle + K_TEXT_LINE_HEIGHT * 0.5f);
}

[[nodiscard]] auto keycap_width(const Painter& t_painter, std::wstring_view t_key) -> float
{
	return std::ceil(text_width(t_painter.writer, t_painter.formats->keycap.Get(), t_key) + K_KEYCAP_PADDING * 2.0f);
}

auto paint_form_label(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_box, std::wstring_view t_label, bool t_optional, Color t_color, const auto& t_paint) -> void
{
	IDWriteTextFormat* caption = t_painter.formats->caption.Get();

	draw_label(t_target, caption, t_label, t_box.left, t_box.right, t_box, t_paint(t_color));

	if (t_optional) {
		const float suffix_left = t_box.left + text_width(t_painter.writer, caption, t_label);
		draw_label(t_target, caption, K_OPTIONAL_SUFFIX, suffix_left, t_box.right, t_box, t_paint(t_painter.colors.text_disabled));
	}
}

auto paint_form_box(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_box, Color t_fill, float t_fill_alpha, Color t_border, const auto& t_paint) -> void
{
	const float             half = 0.5f / t_painter.scale;
	const D2D1_ROUNDED_RECT fill{t_box, K_FORM_FIELD_RADIUS, K_FORM_FIELD_RADIUS};
	const D2D1_ROUNDED_RECT edge{D2D1::RectF(t_box.left + half, t_box.top + half, t_box.right - half, t_box.bottom - half), K_FORM_FIELD_RADIUS, K_FORM_FIELD_RADIUS};

	t_target->FillRoundedRectangle(fill, t_paint(t_fill, t_fill_alpha));
	t_target->DrawRoundedRectangle(edge, t_paint(t_border), 1.0f / t_painter.scale);
}

auto paint_form_value(ID2D1RenderTarget* t_target, const Painter& t_painter, const FormView& t_view, FormField t_field, const auto& t_paint) -> void
{
	const TextFieldLook look{
		.editor            = t_view.state.fields[t_field],
		.text              = field_text_box(t_view.layout, t_field),
		.scroll            = t_view.state.scroll[t_field],
		.focused           = t_view.state.focus == t_field,
		.placeholder       = K_FORM_PLACEHOLDERS[t_field],
		.placeholder_color = t_painter.colors.text_disabled,
	};

	paint_text_field(t_target, t_painter, look, t_paint);
}

auto paint_form_text(ID2D1RenderTarget* t_target, const Painter& t_painter, const FormView& t_view, FormField t_field, const auto& t_paint) -> void
{
	const os::TrayColors& colors   = t_painter.colors;
	const bool            focused  = t_view.state.focus == t_field;
	const bool            missing  = has_field_problem(t_view.state, t_field);
	const bool            hovered  = is_hot(t_view, FormTarget::FIELD) && t_view.hot->field == t_field;
	const Color           resting  = hovered ? colors.border : colors.separator;
	const Color           focus_to = focused ? colors.accent : resting;

	paint_form_box(t_target, t_painter, t_view.layout.fields[t_field], colors.text, K_FORM_FIELD_FILL, missing ? colors.error : focus_to, t_paint);
	paint_form_value(t_target, t_painter, t_view, t_field, t_paint);
}

auto paint_segment_wash(ID2D1RenderTarget* t_target, const D2D1_RECT_F& t_segment, Color t_color, float t_alpha, const auto& t_paint) -> void
{
	const D2D1_RECT_F       inner = D2D1::RectF(t_segment.left + K_FORM_SEGMENT_INSET, t_segment.top + K_FORM_SEGMENT_INSET, t_segment.right - K_FORM_SEGMENT_INSET, t_segment.bottom - K_FORM_SEGMENT_INSET);
	const D2D1_ROUNDED_RECT wash{inner, K_FORM_SEGMENT_RADIUS, K_FORM_SEGMENT_RADIUS};

	t_target->FillRoundedRectangle(wash, t_paint(t_color, t_alpha));
}

auto paint_riot_id(ID2D1RenderTarget* t_target, const Painter& t_painter, const FormView& t_view, const auto& t_paint) -> void
{
	const os::TrayColors&   colors         = t_painter.colors;
	const TextFormats&      formats        = *t_painter.formats;
	const FormLayout&       layout         = t_view.layout;
	const AccountFormState& state          = t_view.state;
	const D2D1_RECT_F&      box            = layout.riot_id_box;
	const D2D1_RECT_F&      region         = layout.region;
	const D2D1_RECT_F&      hash           = layout.hash;
	const float             scale          = t_painter.scale;
	const bool              typing         = is_riot_id_field(state.focus);
	const bool              region_lit     = state.regions_open || is_hot(t_view, FormTarget::REGION);
	const bool              field_hovered  = is_hot(t_view, FormTarget::FIELD) && is_riot_id_field(t_view.hot->field);
	const bool              region_missing = lacks_region(state);
	const bool              missing        = has_riot_id_problem(state) || region_missing;
	const Color             resting        = field_hovered || region_lit ? colors.border : colors.separator;
	const Color             edge           = missing ? colors.error : (typing || state.regions_open ? colors.accent : resting);
	const Color             hash_ink       = typing ? mix(colors.text_disabled, colors.accent, K_FORM_HASH_TINT) : colors.text_disabled;
	const float             hash_width     = text_width(t_painter.writer, formats.body.Get(), K_HASH);
	const float             hash_left      = (hash.left + hash.right - hash_width) * 0.5f;

	paint_form_label(t_target, t_painter, layout.labels[FormField::RIOT_NAME], K_FORM_LABELS[FormField::RIOT_NAME], true, missing ? colors.error : colors.text_dim, t_paint);
	paint_form_box(t_target, t_painter, box, colors.text, K_FORM_FIELD_FILL, edge, t_paint);

	if (state.focus == FormField::RIOT_NAME) {
		paint_segment_wash(t_target, layout.fields[FormField::RIOT_NAME], colors.accent, K_FORM_SEGMENT_WASH, t_paint);
	}

	if (state.focus == FormField::RIOT_TAG) {
		paint_segment_wash(t_target, D2D1::RectF(hash.left, box.top, layout.fields[FormField::RIOT_TAG].right, box.bottom), colors.accent, K_FORM_SEGMENT_WASH, t_paint);
	}

	if (region_lit) {
		paint_segment_wash(t_target, region, colors.text, K_FORM_GHOST_ALPHA, t_paint);
	}

	t_target->FillRectangle(D2D1::RectF(region.left, box.top + K_FORM_SEGMENT_INSET, region.left + 1.0f / scale, box.bottom - K_FORM_SEGMENT_INSET), t_paint(region_missing ? colors.error : colors.separator));
	draw_label(t_target, formats.body.Get(), K_HASH, hash_left, hash.right, hash, t_paint(hash_ink));
	paint_form_value(t_target, t_painter, t_view, FormField::RIOT_NAME, t_paint);
	paint_form_value(t_target, t_painter, t_view, FormField::RIOT_TAG, t_paint);

	const bool              chosen = state.region != 0;
	const std::wstring      code   = os::win32::to_wide(K_REGION_OPTIONS[state.region].code);
	const std::wstring_view value  = chosen ? std::wstring_view{code} : K_REGION_LABEL;
	const float             arrow  = region.right - K_FORM_FIELD_PADDING - K_CHEVRON_SIZE;
	const D2D1_RECT_F       glyph  = centered_box(arrow, (region.top + region.bottom) * 0.5f, K_CHEVRON_SIZE, scale);

	draw_label(t_target, formats.body.Get(), value, region.left + K_FORM_FIELD_PADDING, arrow, region, t_paint(chosen ? colors.text : colors.text_disabled));
	draw_turned_glyph(t_target, t_painter, Glyph::CHEVRON, glyph, state.regions_open ? K_CHEVRON_UP_DEGREES : K_CHEVRON_DOWN_DEGREES, t_paint(region_lit ? colors.text : colors.text_dim));
}

auto paint_form_tiles(ID2D1RenderTarget* t_target, const Painter& t_painter, const FormView& t_view, const auto& t_paint) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	IDWriteTextFormat*    body   = t_painter.formats->body.Get();

	paint_form_label(t_target, t_painter, t_view.layout.games_label, K_SHOW_IN_LABEL, false, colors.text_dim, t_paint);

	for (const usize index : std::views::iota(usize{0}, std::min(t_view.layout.games.size(), t_view.games.size()))) {
		const os::TrayGame&     game     = t_view.games[index];
		const D2D1_RECT_F       tile     = t_view.layout.games[index];
		const std::wstring_view label    = t_view.game_labels[index];
		const bool              selected = (t_view.state.visible_games & (1u << game.game)) != 0;
		const bool              hovered  = is_hot(t_view, FormTarget::GAME) && t_view.hot->index == index;
		const Color             resting  = hovered ? colors.border : colors.separator;
		const Color             edge     = selected ? mix(colors.separator, colors.accent, K_FORM_TILE_BORDER_TINT) : resting;
		const float             content  = K_ICON_SIZE + K_FORM_TILE_ICON_GAP + text_width(t_painter.writer, body, label);
		const float             left     = std::max(tile.left + K_FORM_TILE_PADDING, (tile.left + tile.right - content) * 0.5f);
		const float             text_x   = left + K_ICON_SIZE + K_FORM_TILE_ICON_GAP;

		paint_form_box(t_target, t_painter, tile, selected ? colors.accent : colors.text, selected ? K_FORM_TILE_TINT : K_FORM_FIELD_FILL, edge, t_paint);

		if (game.game < os::K_TRAY_MAX_GAMES && t_view.images.game_icons[game.game]) {
			draw_bitmap(t_target, t_view.images.game_icons[game.game].Get(), left, (tile.top + tile.bottom) * 0.5f, t_painter.scale, selected ? 1.0f : K_FORM_TILE_FADED_ICON);
		}

		draw_label(t_target, body, label, text_x, tile.right - K_FORM_TILE_PADDING, tile, t_paint(selected || hovered ? colors.text : colors.text_dim));
	}
}
auto paint_form_button(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_box, std::wstring_view t_label, Color t_fill, float t_fill_alpha, Color t_ink, const auto& t_paint) -> void
{
	const D2D1_ROUNDED_RECT button{t_box, K_FORM_BUTTON_RADIUS, K_FORM_BUTTON_RADIUS};

	t_target->FillRoundedRectangle(button, t_paint(t_fill, t_fill_alpha));
	draw_label(t_target, t_painter.formats->button.Get(), t_label, t_box.left, t_box.right, t_box, t_paint(t_ink));
}

auto paint_keycap(ID2D1RenderTarget* t_target, const Painter& t_painter, const D2D1_RECT_F& t_cap, std::wstring_view t_key, Color t_backdrop, float t_alpha, const auto& t_paint) -> void
{
	const os::TrayColors&   colors = t_painter.colors;
	const D2D1_ROUNDED_RECT frame{t_cap, K_KEYCAP_RADIUS, K_KEYCAP_RADIUS};
	const D2D1_RECT_F       inner = D2D1::RectF(t_cap.left + 1.0f, t_cap.top + 1.0f, t_cap.right - 1.0f, t_cap.bottom - 1.0f - K_KEYCAP_LIP);
	const D2D1_ROUNDED_RECT face{inner, K_KEYCAP_RADIUS - 1.0f, K_KEYCAP_RADIUS - 1.0f};
	const D2D1_RECT_F       label = D2D1::RectF(t_cap.left, t_cap.top, t_cap.right, t_cap.bottom - K_KEYCAP_LIP);

	t_target->FillRoundedRectangle(frame, t_paint(colors.border, t_alpha));
	t_target->FillRoundedRectangle(face, t_paint(t_backdrop, t_alpha));
	draw_label(t_target, t_painter.formats->keycap.Get(), t_key, label.left, label.right, label, t_paint(mix(colors.text_disabled, colors.text_dim, K_KEYCAP_INK_MIX), t_alpha));
}

[[nodiscard]] auto popup_height(std::span<const MenuItem> t_items) -> float
{
	const auto separators = static_cast<float>(std::ranges::count_if(t_items.subspan(1), &MenuItem::separated));

	return K_POPUP_PADDING * 2.0f + K_POPUP_ITEM_HEIGHT * static_cast<float>(t_items.size()) + K_POPUP_SEPARATOR_SPACE * separators;
}

[[nodiscard]] auto popup_row(const PopupMenu& t_menu, usize t_index) -> D2D1_RECT_F
{
	const auto  separators = static_cast<float>(std::ranges::count_if(t_menu.items.subspan(1, t_index), &MenuItem::separated));
	const float top        = t_menu.box.top + K_POPUP_PADDING + static_cast<float>(t_index) * K_POPUP_ITEM_HEIGHT + separators * K_POPUP_SEPARATOR_SPACE;

	return D2D1::RectF(t_menu.box.left + K_POPUP_PADDING, top, t_menu.box.right - K_POPUP_PADDING, top + K_POPUP_ITEM_HEIGHT);
}

[[nodiscard]] auto popup_label_inset(std::span<const MenuItem> t_items) -> float
{
	const bool has_icons = std::ranges::any_of(t_items, [](const MenuItem& t_item) { return t_item.glyph != Glyph::NONE; });

	return K_POPUP_LABEL_INSET + (has_icons ? K_POPUP_ICON_SIZE + K_POPUP_ICON_GAP : 0.0f);
}

auto paint_popup_item(ID2D1RenderTarget* t_target, const Painter& t_painter, const PopupMenu& t_menu, usize t_index, const auto& t_paint) -> void
{
	const os::TrayColors&   colors   = t_painter.colors;
	const MenuItem&         item     = t_menu.items[t_index];
	const D2D1_RECT_F       row      = popup_row(t_menu, t_index);
	const bool              enabled  = t_menu.enabled[t_index];
	const bool              hovered  = enabled && t_menu.hot == t_index;
	const bool              armed    = t_menu.armed == t_index;
	const float             middle   = (row.top + row.bottom) * 0.5f;
	const float             label_x  = row.left + popup_label_inset(t_menu.items);
	const std::wstring_view label    = armed ? K_CONFIRM_LABEL : item.label;
	const Color             backdrop = hovered ? mix(colors.background, colors.text, K_POPUP_HOVER_ALPHA) : colors.background;

	Color ink = enabled ? colors.text : colors.text_disabled;
	if (item.destructive && enabled) {
		ink = colors.error;
	}

	if (item.separated && t_index > 0) {
		const float y = snapped(row.top - K_POPUP_SEPARATOR_SPACE * 0.5f, t_painter.scale);
		t_target->FillRectangle(D2D1::RectF(row.left + K_POPUP_LABEL_INSET, y, row.right - K_POPUP_LABEL_INSET, y + 1.0f / t_painter.scale), t_paint(colors.separator));
	}

	if (hovered || armed) {
		const D2D1_ROUNDED_RECT pill{row, K_POPUP_ITEM_RADIUS, K_POPUP_ITEM_RADIUS};
		t_target->FillRoundedRectangle(pill, item.destructive ? t_paint(colors.error, K_POPUP_DANGER_ALPHA) : t_paint(colors.text, K_POPUP_HOVER_ALPHA));
	}

	if (item.glyph != Glyph::NONE) {
		const Color icon = item.destructive ? ink : (enabled ? colors.text_dim : colors.text_disabled);
		draw_glyph(t_target, t_painter, item.glyph, centered_box(row.left + K_POPUP_LABEL_INSET, middle, K_POPUP_ICON_SIZE, t_painter.scale), t_paint(icon));
	}

	draw_label(t_target, t_painter.formats->body.Get(), label, label_x, row.right, row, t_paint(ink));

	if (armed) {
		const float left  = std::clamp(t_menu.armed_seconds / K_CONFIRM_SECONDS, 0.0f, 1.0f);
		const float width = text_width(t_painter.writer, t_painter.formats->body.Get(), label) * left;
		const float top   = middle + K_CONFIRM_BAR_DROP;
		t_target->FillRoundedRectangle(D2D1_ROUNDED_RECT{D2D1::RectF(label_x, top, label_x + width, top + K_CONFIRM_BAR_HEIGHT), K_CONFIRM_BAR_HEIGHT * 0.5f, K_CONFIRM_BAR_HEIGHT * 0.5f}, t_paint(colors.error));
	}

	if (item.key.empty()) return;

	const float alpha     = enabled ? 1.0f : K_DISABLED_KEYCAP_ALPHA;
	const float cap_top   = snapped(middle - K_KEYCAP_HEIGHT * 0.5f, t_painter.scale);
	const float key_left  = row.right - K_POPUP_LABEL_INSET - keycap_width(t_painter, item.key);
	const float ctrl_left = key_left - K_KEYCAP_GAP - keycap_width(t_painter, K_SHORTCUT_KEY);

	paint_keycap(t_target, t_painter, D2D1::RectF(ctrl_left, cap_top, key_left - K_KEYCAP_GAP, cap_top + K_KEYCAP_HEIGHT), K_SHORTCUT_KEY, backdrop, alpha, t_paint);
	paint_keycap(t_target, t_painter, D2D1::RectF(key_left, cap_top, row.right - K_POPUP_LABEL_INSET, cap_top + K_KEYCAP_HEIGHT), item.key, backdrop, alpha, t_paint);
}

auto paint_popup(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const PopupMenu& t_menu, const auto& t_paint) -> void
{
	draw_soft_shadow(t_target, t_brush, t_menu.box, K_POPUP_RADIUS);
	paint_body(t_target, t_brush, t_painter.colors, t_menu.box, K_POPUP_RADIUS, t_painter.colors.border, t_painter.scale);

	for (const usize index : std::views::iota(usize{0}, t_menu.items.size())) {
		paint_popup_item(t_target, t_painter, t_menu, index, t_paint);
	}
}

auto paint_region_list(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const FormView& t_view) -> void
{
	const Panel& list = t_view.state.regions;

	D2D1::Matrix3x2F base;
	t_target->GetTransform(&base);

	draw_soft_shadow(t_target, t_brush, list.frame, K_FORM_FIELD_RADIUS);
	paint_body(t_target, t_brush, t_painter.colors, list.frame, K_FORM_FIELD_RADIUS, t_painter.colors.border, t_painter.scale);
	paint_panel(t_target, t_painter, t_brush, list, std::nullopt, base);
}

auto paint_form(ID2D1RenderTarget* t_target, const Painter& t_painter, ID2D1SolidColorBrush* t_brush, const FormView& t_view, const auto& t_paint) -> void
{
	const os::TrayColors&   colors  = t_painter.colors;
	const TextFormats&      formats = *t_painter.formats;
	const FormLayout&       layout  = t_view.layout;
	const AccountFormState& state   = t_view.state;
	const float             scale   = t_painter.scale;
	const D2D1_RECT_F       back    = centered_box(layout.back.left + (K_FORM_BACK_SIZE - K_CHEVRON_SIZE) * 0.5f, (layout.back.top + layout.back.bottom) * 0.5f, K_CHEVRON_SIZE, scale);
	const WideText          username{state.fields[FormField::USERNAME].value()};
	const std::wstring_view title = state.editing ? username.view() : K_NEW_ACCOUNT_TITLE;

	paint_row_button(t_target, layout.back, is_hot(t_view, FormTarget::BACK), 1.0f, t_paint, colors);
	draw_turned_glyph(t_target, t_painter, Glyph::CHEVRON, back, K_CHEVRON_LEFT_DEGREES, t_paint(colors.text_dim));
	draw_label(t_target, formats.strong.Get(), title, layout.header.left, layout.header.right, layout.header, t_paint(colors.text));
	draw_label(t_target, formats.count.Get(), K_ESCAPE_HINT, layout.header.left, layout.header.right, layout.header, t_paint(colors.text_disabled));

	for (const FormField field : K_PLAIN_FIELDS) {
		const bool missing = has_field_problem(state, field);
		paint_form_label(t_target, t_painter, layout.labels[field], K_FORM_LABELS[field], is_optional_field(field), missing ? colors.error : colors.text_dim, t_paint);
		paint_form_text(t_target, t_painter, t_view, field, t_paint);
	}

	const D2D1_RECT_F reveal = centered_box(layout.reveal.left + (K_FORM_REVEAL_SIZE - K_ROW_BUTTON_GLYPH_SIZE) * 0.5f, (layout.reveal.top + layout.reveal.bottom) * 0.5f, K_ROW_BUTTON_GLYPH_SIZE, scale);
	draw_glyph(t_target, t_painter, state.fields[FormField::PASSWORD].m_masked ? Glyph::EYE : Glyph::EYE_OFF, reveal, t_paint(is_hot(t_view, FormTarget::REVEAL) ? colors.text : colors.text_dim));

	if (state.riot_id_shown) {
		paint_riot_id(t_target, t_painter, t_view, t_paint);
	}

	if (!layout.games.empty()) {
		paint_form_tiles(t_target, t_painter, t_view, t_paint);
	}

	const float cancel_fill = K_FORM_GHOST_ALPHA + (is_hot(t_view, FormTarget::CANCEL) ? K_FORM_GHOST_HOVER : 0.0f);
	paint_form_button(t_target, t_painter, layout.cancel, K_CANCEL_LABEL, colors.text, cancel_fill, colors.text, t_paint);
	paint_form_button(t_target, t_painter, layout.save, K_SAVE_LABEL, colors.accent, 1.0f, colors.accent_ink, t_paint);

	if (is_hot(t_view, FormTarget::SAVE)) {
		const D2D1_ROUNDED_RECT lift{layout.save, K_FORM_BUTTON_RADIUS, K_FORM_BUTTON_RADIUS};
		t_target->FillRoundedRectangle(lift, t_paint(Color{255, 255, 255, 255}, K_BUTTON_LIFT));
	}

	paint_caret(t_target, t_painter, t_view.caret, t_paint);

	if (state.regions_open) {
		paint_region_list(t_target, t_painter, t_brush, t_view);
	}
}

struct MenuScene {
	D2D1_RECT_F              panel;
	const Panel&             rail;
	const Panel&             body;
	BodyView                 view;
	std::optional<Hero>      hero;
	std::optional<float>     marker;
	std::optional<Tip>       tip;
	std::optional<RaisedRow> raised;
	const FormView&          form;
	const PopupMenu*         popup;
};

auto paint_menu(ID2D1RenderTarget* t_target, const Painter& t_painter, const MenuScene& t_scene) -> void
{
	ComPtr<ID2D1SolidColorBrush> brush;
	if (FAILED(t_target->CreateSolidColorBrush(to_d2d(t_painter.colors.text), &brush))) return;

	const auto paint = [&](Color t_color, float t_opacity = 1.0f) {
		brush->SetColor(to_d2d(t_color, t_opacity));
		return brush.Get();
	};

	const os::TrayColors&   colors = t_painter.colors;
	const float             hair   = 1.0f / t_painter.scale;
	const D2D1_RECT_F       panel  = t_scene.panel;
	const D2D1_ROUNDED_RECT shape{panel, K_SURFACE_RADIUS, K_SURFACE_RADIUS};
	const float             seam = snapped(panel.left + K_RAIL_WIDTH, t_painter.scale) - hair;

	t_target->SetTransform(D2D1::Matrix3x2F::Identity());
	t_target->Clear(D2D1::ColorF(0.0f, 0.0f, 0.0f, 0.0f));
	draw_soft_shadow(t_target, brush.Get(), panel, K_SURFACE_RADIUS);
	t_target->FillRoundedRectangle(shape, paint(colors.background));
	paint_shine(t_target, t_painter, panel, K_SURFACE_RADIUS, paint);

	const bool clipped = push_rounded_clip(t_target, t_painter.factory, shape);

	t_target->FillRectangle(D2D1::RectF(seam, panel.top, seam + hair, panel.bottom), paint(colors.separator));
	paint_rail(t_target, t_painter, t_scene.rail, t_scene.marker, paint);

	if (t_scene.view == BodyView::FORM) {
		paint_form(t_target, t_painter, brush.Get(), t_scene.form, paint);
	} else {
		if (t_scene.hero) {
			paint_hero(t_target, t_painter, *t_scene.hero, paint);
		}

		paint_panel(t_target, t_painter, brush.Get(), t_scene.body, t_scene.raised, D2D1::Matrix3x2F::Identity());
	}

	if (t_scene.tip) {
		paint_tip(t_target, t_painter, brush.Get(), *t_scene.tip, paint);
	}

	if (clipped) {
		t_target->PopLayer();
	}

	paint_hairline(t_target, t_painter, panel, K_SURFACE_RADIUS, colors.border, paint);

	if (t_scene.popup != nullptr) {
		paint_popup(t_target, t_painter, brush.Get(), *t_scene.popup, paint);
	}
}

auto paint_toast_art(ID2D1RenderTarget* t_target, const LoginToast& t_toast, Color t_surface, const D2D1_RECT_F& t_shape, const auto& t_paint) -> void
{
	if (!t_toast.banner) return;

	const D2D1_RECT_F art = D2D1::RectF(t_shape.left, t_shape.top, t_shape.right, t_shape.top + K_TOAST_ART_HEIGHT);

	t_target->DrawBitmap(t_toast.banner.Get(), art, 1.0f, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR);
	t_target->FillRectangle(art, t_paint(t_surface, K_HERO_WASH_ALPHA));

	const D2D1_GRADIENT_STOP across[]{
		{0.0f, to_d2d(t_surface)},
		{K_TOAST_ART_SOLID, to_d2d(t_surface)},
		{K_TOAST_ART_MIDDLE, to_d2d(t_surface, K_TOAST_ART_MIDDLE_ALPHA)},
		{1.0f, to_d2d(t_surface, K_TOAST_ART_EDGE_ALPHA)},
	};

	fill_gradient(t_target, art, D2D1::Point2F(art.left, art.top), D2D1::Point2F(art.right, art.top), across);

	const D2D1_GRADIENT_STOP down[]{
		{K_TOAST_ART_FLOOR, to_d2d(t_surface, 0.0f)},
		{1.0f, to_d2d(t_surface)},
	};

	fill_gradient(t_target, art, D2D1::Point2F(art.left, art.top), D2D1::Point2F(art.left, art.bottom), down);
}

auto paint_toast_face(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, D2D1_POINT_2F t_center, const auto& t_paint) -> void
{
	const os::TrayStanding& standing = t_toast.login.standing;
	ID2D1Bitmap*            face     = standing.show_profile ? t_toast.avatar.Get() : t_toast.game_avatar.Get();
	const bool              blank    = standing.show_profile && standing.blank_icon;

	if (face != nullptr) {
		draw_bitmap(t_target, face, t_center.x - K_TOAST_AVATAR_SIZE * 0.5f, t_center.y, t_painter.scale, blank ? K_BLANK_AVATAR_OPACITY : 1.0f);
	}

	if (!standing.show_profile) return;

	const float radius = K_TOAST_AVATAR_SIZE * 0.5f + K_TOAST_RING_GAP - K_TOAST_RING_WIDTH * 0.5f;

	t_target->DrawEllipse(D2D1::Ellipse(t_center, radius, radius), t_paint(t_painter.colors.accent, K_TOAST_RING_ALPHA), K_TOAST_RING_WIDTH);
}

auto paint_toast_name(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, const D2D1_RECT_F& t_line, const auto& t_paint) -> void
{
	const os::TrayColors& colors     = t_painter.colors;
	IDWriteTextFormat*    title      = t_painter.formats->toast_title.Get();
	const float           name_right = std::min(t_line.left + t_toast.measures.name, t_line.right);
	const D2D1_RECT_F     shadow     = D2D1::RectF(t_line.left, t_line.top + K_HERO_SHADOW_DROP, t_line.right, t_line.bottom + K_HERO_SHADOW_DROP);

	draw_label(t_target, title, t_toast.name, t_line.left, name_right, shadow, t_paint(colors.background, K_HERO_SHADOW_ALPHA));
	draw_label(t_target, title, t_toast.name, t_line.left, name_right, t_line, t_paint(colors.text));
	draw_label(t_target, t_painter.formats->toast_text.Get(), t_toast.tag, name_right + K_TOAST_TAG_GAP, t_line.right, t_line, t_paint(colors.text_disabled));
}

struct StatusLook {
	Color color;
	Glyph glyph = Glyph::NONE;
};

[[nodiscard]] auto status_look(const os::TrayColors& t_colors, os::TrayLoginState t_state) -> StatusLook
{
	switch (t_state) {
		using enum os::TrayLoginState;

		case SUCCEEDED: {
			return StatusLook{.color = t_colors.success, .glyph = Glyph::CHECK_CIRCLE};
		}

		case FAILED: {
			return StatusLook{.color = t_colors.error, .glyph = Glyph::ALERT_CIRCLE};
		}

		case RUNNING: {
			break;
		}
	}

	return StatusLook{.color = t_colors.text_dim};
}

auto paint_toast_status(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, const D2D1_RECT_F& t_line, const auto& t_paint) -> void
{
	const StatusLook look   = status_look(t_painter.colors, t_toast.login.state);
	const float      middle = (t_line.top + t_line.bottom) * 0.5f;
	float            left   = t_line.left;

	if (look.glyph != Glyph::NONE) {
		draw_glyph(t_target, t_painter, look.glyph, centered_box(left, middle, K_TOAST_STATUS_GLYPH_SIZE, t_painter.scale), t_paint(look.color));
		left += K_TOAST_STATUS_GLYPH_SIZE + K_TOAST_STATUS_GAP;
	}

	draw_label(t_target, t_painter.formats->toast_text.Get(), t_toast.status, left, t_line.right, t_line, t_paint(look.color));
}

auto paint_toast_summary(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, const D2D1_RECT_F& t_shape, const auto& t_paint) -> void
{
	const float       lines       = K_TOAST_NAME_HEIGHT + K_TOAST_LINE_GAP + K_TOAST_STEP_HEIGHT;
	const float       top         = snapped(t_shape.top + (K_TOAST_ART_HEIGHT - lines) * 0.5f, t_painter.scale);
	const float       text_left   = t_shape.left + K_TOAST_TEXT_INSET;
	const float       right       = t_shape.right - K_TOAST_PADDING;
	const D2D1_RECT_F name_line   = D2D1::RectF(text_left, top, right, top + K_TOAST_NAME_HEIGHT);
	const float       status_top  = name_line.bottom + K_TOAST_LINE_GAP;
	const D2D1_RECT_F status_line = D2D1::RectF(text_left, status_top, right, status_top + K_TOAST_STEP_HEIGHT);
	const auto        face        = D2D1::Point2F(t_shape.left + K_TOAST_PADDING + K_TOAST_RING_GAP + K_TOAST_AVATAR_SIZE * 0.5f, t_shape.top + K_TOAST_ART_HEIGHT * 0.5f);

	paint_toast_face(t_target, t_painter, t_toast, face, t_paint);
	paint_toast_name(t_target, t_painter, t_toast, name_line, t_paint);
	paint_toast_status(t_target, t_painter, t_toast, status_line, t_paint);
}

auto paint_toast_details(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, const D2D1_RECT_F& t_shape, const auto& t_paint) -> void
{
	const os::TrayColors& colors      = t_painter.colors;
	const TextFormats&    formats     = *t_painter.formats;
	const ToastMeasures&  measures    = t_toast.measures;
	const float           shown       = smoothed(t_toast.details);
	const float           message_top = toast_message_top(t_shape);
	const D2D1_RECT_F     area        = D2D1::RectF(t_shape.left, message_top, t_shape.right, t_shape.bottom);
	const D2D1_RECT_F     message     = D2D1::RectF(t_shape.left + K_TOAST_TEXT_INSET, message_top, t_shape.right - K_TOAST_PADDING, message_top + measures.message_height);

	t_target->PushAxisAlignedClip(area, D2D1_ANTIALIAS_MODE_ALIASED);
	t_target->DrawText(t_toast.message.c_str(), static_cast<UINT32>(t_toast.message.size()), formats.message.Get(), message, t_paint(colors.text_dim, shown), D2D1_DRAW_TEXT_OPTIONS_CLIP);

	if (offers_retry(t_toast)) {
		const ToastButtons      buttons = toast_buttons(t_toast, t_shape);
		const D2D1_ROUNDED_RECT retry{buttons.retry, K_TOAST_BUTTON_RADIUS, K_TOAST_BUTTON_RADIUS};
		const D2D1_ROUNDED_RECT open{buttons.open, K_TOAST_BUTTON_RADIUS, K_TOAST_BUTTON_RADIUS};

		const float        retry_lift = K_BUTTON_LIFT * t_toast.hover[ToastHit::RETRY] * shown;
		const float        open_fill  = (K_TOAST_GHOST_ALPHA + K_TOAST_GHOST_HOVER * t_toast.hover[ToastHit::OPEN]) * shown;
		const std::wstring open_label = std::wstring{L"Open "} + os::win32::K_APP_NAME_WIDE;

		t_target->FillRoundedRectangle(retry, t_paint(colors.accent, shown));
		t_target->FillRoundedRectangle(retry, t_paint(K_SHINE_COLOR, retry_lift));
		draw_label(t_target, formats.button.Get(), K_RETRY_LABEL, buttons.retry.left, buttons.retry.right, buttons.retry, t_paint(colors.accent_ink, shown));

		t_target->FillRoundedRectangle(open, t_paint(colors.text, open_fill));
		draw_label(t_target, formats.button.Get(), open_label, buttons.open.left, buttons.open.right, buttons.open, t_paint(colors.text, shown));
	}

	t_target->PopAxisAlignedClip();
}

auto paint_toast_glow(ID2D1RenderTarget* t_target, const D2D1_RECT_F& t_fill, Color t_ink, const auto& t_paint) -> void
{
	const float layer_alpha = K_TOAST_GLOW_ALPHA / static_cast<float>(K_TOAST_GLOW_LAYERS);

	for (const u32 layer : std::views::iota(1u, K_TOAST_GLOW_LAYERS + 1)) {
		const float             spread = K_TOAST_GLOW_BLUR * static_cast<float>(layer) / static_cast<float>(K_TOAST_GLOW_LAYERS);
		const D2D1_ROUNDED_RECT glow{D2D1::RectF(t_fill.left - spread, t_fill.top - spread, t_fill.right + spread, t_fill.bottom + spread), spread, spread};

		t_target->FillRoundedRectangle(glow, t_paint(t_ink, layer_alpha));
	}
}

auto paint_toast_sheen(ID2D1RenderTarget* t_target, const LoginToast& t_toast, const D2D1_RECT_F& t_fill) -> void
{
	const float strength = 1.0f - smoothed(t_toast.finished);
	if (strength <= 0.0f) return;

	const float       width = K_TOAST_WIDTH * K_TOAST_SHEEN_SHARE;
	const float       left  = t_fill.left - width + (t_fill.right - t_fill.left + width) * t_toast.sheen;
	const D2D1_RECT_F band  = D2D1::RectF(left, t_fill.top, left + width, t_fill.bottom);

	const D2D1_GRADIENT_STOP stops[]{
		{0.0f, to_d2d(K_SHINE_COLOR, 0.0f)},
		{0.5f, to_d2d(K_SHINE_COLOR, K_TOAST_SHEEN_ALPHA * strength)},
		{1.0f, to_d2d(K_SHINE_COLOR, 0.0f)},
	};

	t_target->PushAxisAlignedClip(t_fill, D2D1_ANTIALIAS_MODE_ALIASED);
	fill_gradient(t_target, band, D2D1::Point2F(band.left, band.top), D2D1::Point2F(band.right, band.top), stops);
	t_target->PopAxisAlignedClip();
}

auto paint_toast_bar(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast, const D2D1_RECT_F& t_shape, const auto& t_paint) -> void
{
	const os::TrayColors& colors = t_painter.colors;
	const Color           ending = offers_retry(t_toast) ? colors.error : colors.success;
	const Color           ink    = mix(colors.accent, ending, smoothed(t_toast.finished));
	const D2D1_RECT_F     track  = D2D1::RectF(t_shape.left, t_shape.bottom - K_TOAST_BAR_HEIGHT, t_shape.right, t_shape.bottom);
	const D2D1_RECT_F     fill   = D2D1::RectF(track.left, track.top, snapped(lerp(track.left, track.right, t_toast.filled), t_painter.scale), track.bottom);

	t_target->FillRectangle(track, t_paint(colors.text, K_TOAST_BAR_TRACK_ALPHA));

	if (fill.right <= fill.left) return;

	paint_toast_glow(t_target, fill, ink, t_paint);
	t_target->FillRectangle(fill, t_paint(ink));
	paint_toast_sheen(t_target, t_toast, fill);
}

auto paint_toast(ID2D1RenderTarget* t_target, const Painter& t_painter, const LoginToast& t_toast) -> void
{
	const os::TrayColors&   colors = t_painter.colors;
	const D2D1_SIZE_F       size   = t_target->GetSize();
	const D2D1_RECT_F       shape  = toast_shape(t_toast, size.width, size.height);
	const D2D1_ROUNDED_RECT card{shape, K_TOAST_RADIUS, K_TOAST_RADIUS};

	ComPtr<ID2D1SolidColorBrush> brush;
	if (FAILED(t_target->CreateSolidColorBrush(to_d2d(colors.text), &brush))) return;

	const auto paint = [&](Color t_color, float t_opacity = 1.0f) {
		brush->SetColor(to_d2d(t_color, t_opacity));
		return brush.Get();
	};

	t_target->Clear(D2D1::ColorF(0.0f, 0.0f, 0.0f, 0.0f));
	draw_soft_shadow(t_target, brush.Get(), shape, K_TOAST_RADIUS);
	t_target->FillRoundedRectangle(card, paint(colors.background));

	const bool clipped = push_rounded_clip(t_target, t_painter.factory, card);

	paint_toast_art(t_target, t_toast, colors.background, shape, paint);
	paint_shine(t_target, t_painter, shape, K_TOAST_RADIUS, paint);
	paint_toast_summary(t_target, t_painter, t_toast, shape, paint);

	if (t_toast.details > 0.0f && !t_toast.message.empty()) {
		paint_toast_details(t_target, t_painter, t_toast, shape, paint);
	}

	paint_toast_bar(t_target, t_painter, t_toast, shape, paint);

	if (clipped) {
		t_target->PopLayer();
	}

	paint_hairline(t_target, t_painter, shape, K_TOAST_RADIUS, colors.border, paint);
}
}

namespace os {

struct Tray::Native {
	using Clock = std::chrono::steady_clock;

	HWND         window       = nullptr;
	HICON        icon         = nullptr;
	HICON        locked_icon  = nullptr;
	bool         locked       = false;
	bool         icon_added   = false;
	u32          add_attempts = 0;
	std::wstring tooltip;

	TrayColors colors{
		.background    = {37, 34, 43, 255},
		.border        = {64, 64, 70, 255},
		.separator     = {50, 50, 56, 255},
		.scroll_thumb  = {120, 120, 128, 190},
		.shadow        = {0, 0, 0, 255},
		.text          = {232, 232, 236, 255},
		.text_dim      = {150, 150, 158, 255},
		.text_disabled = {108, 108, 116, 255},
		.accent        = {176, 178, 248, 255},
		.accent_ink    = {24, 25, 30, 255},
		.success       = {80, 200, 120, 255},
		.error         = {220, 90, 80, 255},
	};

	std::span<const u8>                          game_icon_sources[K_TRAY_MAX_GAMES]{};
	std::vector<u8>                              banner_sources[K_TRAY_MAX_GAMES];
	std::unordered_map<u32, std::vector<u8>>     avatar_sources;
	std::unordered_map<u32, std::span<const u8>> crest_sources;
	std::unordered_map<u32, std::span<const u8>> frame_sources;
	float                                        shimmer = 0.0f;

	TrayEvent pending_event{};

	std::function<void(TrayMenu*)> fill_menu;
	TrayMenu                       menu{};

	ComPtr<ID2D1Factory>     factory;
	ComPtr<IDWriteFactory>   writer;
	ComPtr<ID2D1StrokeStyle> stroke;
	TextFormats              formats;
	bool                     popup_ready = false;

	HWND               menu_window = nullptr;
	Canvas             menu_canvas;
	MenuImages         images;
	Panel              rail;
	Panel              body;
	bool               open           = false;
	bool               activated      = false;
	bool               tracking_leave = false;
	bool               rail_focused   = false;
	bool               grows_up       = true;
	float              scale          = 1.0f;
	float              appear         = 0.0f;
	float              panel_height   = 0.0f;
	float              target_height  = 0.0f;
	float              marker         = 0.0f;
	RECT               work{};
	POINT              menu_origin{};
	SIZE               menu_size{};
	D2D1_RECT_F        panel_area{};
	D2D1_RECT_F        form_area{};
	BodyView           view = BodyView::ACCOUNTS;
	std::optional<u32> chosen;
	std::optional<u32> remembered_game;
	std::optional<u32> tip_row;
	float              tip_wait  = 0.0f;
	float              tip_shown = 0.0f;
	bool               animating = false;
	Clock::time_point  last_tick;

	RowDrag                                         drag;
	AccountFormState                                form;
	FormLayout                                      form_frame;
	std::optional<FormHit>                          form_hot;
	TrayAccountForm                                 saved_form{};
	std::vector<std::wstring>                       game_labels;
	std::function<void(u32, u32, TrayAccountForm*)> fill_form;
	wchar_t                                         high_surrogate = L'\0';
	std::optional<u64>                              raised;
	float                                           lift = 0.0f;
	std::optional<PopupMenu>                        popup;
	CaretMotion                                     caret;
	float                                           add_label_width = 0.0f;
	bool                                            add_hot         = false;
	float                                           add_hover       = 0.0f;
	TimerResolution                                 menu_resolution;

	TrayUpdate update      = TrayUpdate::NONE;
	float      update_spin = 0.0f;

	LoginToast      toast;
	TimerResolution toast_resolution;

	POINT             menu_anchor{};
	TextEditor        password_field;
	float             password_scroll = 0.0f;
	bool              unlocking       = false;
	bool              wrong_password  = false;
	float             shake_seconds   = 0.0f;
	float             spin_seconds    = 0.0f;
	Clock::time_point caret_epoch;

	static auto CALLBACK window_proc(HWND t_window, UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT;
	static auto CALLBACK popup_proc(HWND t_window, UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT;

	[[nodiscard]] auto handle_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT;
	[[nodiscard]] auto handle_menu_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT;
	[[nodiscard]] auto handle_toast_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT;

	auto add_icon() -> bool;
	auto remove_icon() -> void;
	auto update_icon() -> void;
	[[nodiscard]] auto shown_icon() const -> HICON;
	auto fill_tooltip(wchar_t (&t_tooltip)[128]) const -> void;

	[[nodiscard]] auto ensure_popup() -> bool;
	[[nodiscard]] auto popup_window(DWORD t_extra_style) -> HWND;
	[[nodiscard]] auto painter(float t_scale) const -> Painter;
	auto show_menu_at(POINT t_anchor) -> void;
	auto close_menu() -> void;
	auto choose(const Row& t_row) -> void;
	auto use_tool(const Row& t_row) -> void;
	auto reload_menu() -> void;
	auto build_rail() -> void;
	auto build_game_labels() -> void;
	auto build_body() -> void;
	auto lay_out_body() -> void;
	auto lay_out_rail() -> void;
	auto fit_panel() -> void;
	auto place_panels() -> void;
	[[nodiscard]] auto needed_height() const -> float;
	[[nodiscard]] auto panel_rect() const -> D2D1_RECT_F;
	[[nodiscard]] auto hero_box() const -> D2D1_RECT_F;
	[[nodiscard]] auto shows_hero() const -> bool;
	[[nodiscard]] auto shows_list() const -> bool;
	[[nodiscard]] auto chosen_game() const -> const TrayGame*;
	[[nodiscard]] auto marker_target() const -> float;
	auto choose_game(u32 t_row) -> void;
	[[nodiscard]] auto form_region_width() const -> float;
	[[nodiscard]] auto form_tile_min_width() const -> float;
	[[nodiscard]] auto form_layout(const D2D1_RECT_F& t_area, bool t_riot_id_shown) const -> FormLayout;
	[[nodiscard]] auto to_menu_space(const RECT& t_screen) const -> D2D1_RECT_F;
	[[nodiscard]] auto row_at(const Panel& t_panel, float t_y) const -> std::optional<u32>;
	[[nodiscard]] auto rail_row_at(D2D1_POINT_2F t_point) const -> std::optional<u32>;
	[[nodiscard]] auto over_add_button(D2D1_POINT_2F t_point) const -> bool;
	[[nodiscard]] auto menu_point(LPARAM t_lparam) const -> D2D1_POINT_2F;
	[[nodiscard]] auto cursor_point() const -> D2D1_POINT_2F;
	auto load_menu_images(ID2D1RenderTarget* t_target) -> void;

	auto open_add_form() -> void;
	auto open_edit_form(u32 t_body_row) -> void;
	auto start_form(bool t_riot_id_shown) -> void;
	auto wipe_form() -> void;
	auto close_form() -> void;
	auto submit_form() -> void;
	auto toggle_form_game(usize t_index) -> void;
	auto focus_field(FormField t_field) -> void;
	auto form_key(WPARAM t_key) -> void;
	[[nodiscard]] auto form_hit(D2D1_POINT_2F t_point) const -> std::optional<FormHit>;
	auto click_form(D2D1_POINT_2F t_point) -> void;
	auto build_region_list() -> void;
	auto open_regions() -> void;

	[[nodiscard]] auto focused_text() -> std::optional<FocusedText>;
	auto split_riot_id() -> void;
	[[nodiscard]] auto text_at(D2D1_POINT_2F t_point) -> bool;
	[[nodiscard]] auto text_index_at(const FocusedText& t_text, float t_x) const -> u32;
	[[nodiscard]] auto follow_caret(float t_seconds) -> bool;
	[[nodiscard]] auto caret_look() -> CaretLook;
	auto edited_text(bool t_changed) -> void;
	auto press_text(D2D1_POINT_2F t_point) -> void;
	auto select_text(D2D1_POINT_2F t_point) -> void;
	auto finish_text_selection() -> void;
	auto type_text(wchar_t t_unit) -> void;
	[[nodiscard]] auto is_selecting_text() const -> bool;

	auto open_popup(std::span<const MenuItem> t_items, D2D1_POINT_2F t_at, std::optional<u32> t_account_row) -> void;
	auto close_popup() -> void;
	[[nodiscard]] auto popup_item_at(D2D1_POINT_2F t_point) const -> std::optional<usize>;
	auto choose_popup_item(D2D1_POINT_2F t_point) -> void;
	auto run_menu_action(MenuAction t_action, std::optional<u32> t_account_row) -> void;
	[[nodiscard]] auto menu_cursor() const -> LPCWSTR;

	auto render_menu() -> void;
	auto schedule_caret_blink() -> void;
	auto on_right_click(LPARAM t_lparam) -> void;
	auto on_pointer(LPARAM t_lparam) -> void;
	auto point_at_body(std::optional<D2D1_POINT_2F> t_point) -> void;
	auto on_leave() -> void;
	auto on_press(LPARAM t_lparam) -> void;
	[[nodiscard]] auto drag_slots() const -> std::pair<u32, u32>;
	auto drag_row(float t_content_y) -> void;
	[[nodiscard]] auto row_shift(u32 t_row) const -> float;
	[[nodiscard]] auto step_rows(float t_seconds) -> bool;
	[[nodiscard]] auto step_rail(float t_seconds, float t_blend) -> bool;
	[[nodiscard]] auto step_panel(float t_seconds) -> bool;
	[[nodiscard]] auto raised_row() const -> std::optional<RaisedRow>;
	auto finish_drag() -> void;
	auto on_click(LPARAM t_lparam) -> void;
	[[nodiscard]] auto over_scrollbar(const Panel& t_panel, D2D1_POINT_2F t_point) const -> bool;
	auto scroll_panel(Panel* t_panel, float t_delta) -> void;
	auto drag_thumb(float t_y) -> void;
	auto press_update() -> void;
	auto on_key(WPARAM t_key) -> void;
	auto focus_rail(bool t_focused) -> void;
	auto step_hot(Panel* t_panel, i32 t_step) -> void;

	[[nodiscard]] auto shows_password_field() const -> bool;
	[[nodiscard]] auto password_row_box() const -> std::optional<D2D1_RECT_F>;
	[[nodiscard]] auto caret_shown() const -> bool;
	[[nodiscard]] auto shake_offset() const -> float;
	[[nodiscard]] auto over_password_submit(D2D1_POINT_2F t_point) const -> bool;
	[[nodiscard]] auto edit_password(WPARAM t_key) -> bool;
	auto on_char(wchar_t t_character) -> void;
	auto clear_password() -> void;
	auto submit_password() -> void;
	auto watch() -> void;
	auto start_animation() -> void;
	auto animate() -> void;

	[[nodiscard]] auto ensure_toast() -> bool;
	auto begin_toast() -> void;
	auto measure_toast_text() -> void;
	auto load_toast_images(ID2D1RenderTarget* t_target) -> void;
	auto raise_toast() -> void;
	auto show_login(const TrayLogin& t_login) -> void;
	auto hide_login() -> void;
	[[nodiscard]] auto toast_size() const -> SIZE;
	[[nodiscard]] auto toast_hit(LPARAM t_lparam) const -> std::optional<ToastHit>;
	auto render_toast() -> void;
	auto step_toast() -> void;
};

Tray::Tray()
	: m_native(std::make_unique<Native>())
{
}

Tray::~Tray()
{
	Native* native = m_native.get();
	native->remove_icon();

	if (native->window != nullptr) {
		KillTimer(native->window, K_ADD_ICON_RETRY_TIMER);
		DestroyWindow(native->window);
	}

	if (native->locked_icon != nullptr) {
		DestroyIcon(native->locked_icon);
	}

	native->wipe_form();
	native->clear_password();
	SecureZeroMemory(&native->saved_form, sizeof(native->saved_form));
	native->images = MenuImages{};
	native->toast.banner.Reset();
	release_canvas(&native->menu_canvas);
	release_canvas(&native->toast.canvas);

	if (native->menu_window != nullptr) {
		DestroyWindow(native->menu_window);
	}

	if (native->toast.window != nullptr) {
		DestroyWindow(native->toast.window);
	}
}

auto Tray::create(std::string_view t_tooltip) -> bool
{
	Native*         native   = m_native.get();
	const HINSTANCE instance = GetModuleHandleW(nullptr);

	const WNDCLASSEXW window_class{
		.cbSize        = sizeof(WNDCLASSEXW),
		.lpfnWndProc   = Native::window_proc,
		.hInstance     = instance,
		.lpszClassName = os::win32::K_TRAY_WINDOW_CLASS_NAME,
	};

	if (RegisterClassExW(&window_class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
		debug_log::write(K_LOG_CATEGORY, "RegisterClassExW failed, err=%lu", GetLastError());
		return false;
	}

	if (CreateWindowExW(0, os::win32::K_TRAY_WINDOW_CLASS_NAME, L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, instance, native) == nullptr) {
		debug_log::write(K_LOG_CATEGORY, "failed to create the tray window, err=%lu", GetLastError());
		native->window = nullptr;
		return false;
	}

	native->tooltip = win32::to_wide(t_tooltip);

	native->icon = win32::load_app_icon(win32::AppIconSize::SMALL_ICON);
	if (native->icon == nullptr) {
		native->icon = LoadIconW(nullptr, IDI_APPLICATION);
	}

	native->add_icon();

	return true;
}

auto Tray::on_menu_open(std::function<void(TrayMenu*)> t_fill_menu) -> void
{
	m_native->fill_menu = std::move(t_fill_menu);
}

auto Tray::on_account_edit(std::function<void(u32 t_game, u32 t_row, TrayAccountForm*)> t_fill_form) -> void
{
	m_native->fill_form = std::move(t_fill_form);
}

auto Tray::take_account_form(TrayAccountForm* t_form) -> void
{
	Native* native = m_native.get();

	*t_form = native->saved_form;
	SecureZeroMemory(&native->saved_form, sizeof(native->saved_form));
}

auto Tray::reload_menu() -> void
{
	m_native->reload_menu();
}

auto Tray::set_locked(bool t_locked) -> void
{
	Native* native = m_native.get();
	if (t_locked == native->locked) return;

	const bool reopen = native->open && !t_locked;

	native->locked         = t_locked;
	native->unlocking      = false;
	native->wrong_password = false;
	native->clear_password();
	native->close_menu();

	if (native->locked && native->locked_icon == nullptr) {
		native->locked_icon = greyscale_icon(native->icon);
	}

	native->update_icon();

	if (reopen) {
		native->show_menu_at(native->menu_anchor);
	}
}

auto Tray::take_unlock_password(std::span<char> t_out) -> std::string_view
{
	Native* native = m_native.get();
	if (t_out.empty()) return {};

	const std::string_view typed  = native->password_field.value();
	const usize            length = std::min(typed.size(), t_out.size() - 1);

	std::ranges::copy(typed.substr(0, length), t_out.begin());
	native->clear_password();

	t_out[length] = '\0';

	return std::string_view{t_out.data(), length};
}

auto Tray::show_unlock_failure() -> void
{
	Native* native = m_native.get();

	native->unlocking      = false;
	native->wrong_password = native->open;
	native->shake_seconds  = native->open ? K_SHAKE_SECONDS : 0.0f;
	native->clear_password();
	native->start_animation();
}

auto Tray::show_login(const TrayLogin& t_login) -> void
{
	m_native->show_login(t_login);
}

auto Tray::hide_login() -> void
{
	m_native->hide_login();
}

auto Tray::set_update(TrayUpdate t_update) -> void
{
	Native* native = m_native.get();
	if (t_update == native->update) return;

	native->update = t_update;
	native->reload_menu();
}

auto Tray::is_icon_visible() const -> bool
{
	return m_native->icon_added;
}

auto Tray::take_event() -> TrayEvent
{
	return std::exchange(m_native->pending_event, TrayEvent{});
}

auto Tray::set_colors(const TrayColors& t_colors) -> void
{
	m_native->colors = t_colors;
}

auto Tray::set_game_icon(u32 t_game, std::span<const u8> t_png) -> void
{
	if (t_game >= K_TRAY_MAX_GAMES) return;

	m_native->game_icon_sources[t_game] = t_png;
	m_native->images.game_icons[t_game].Reset();
	m_native->images.rail_icons[t_game].Reset();
}

auto Tray::set_game_banner(u32 t_game, std::span<const u8> t_encoded) -> void
{
	if (t_game >= K_TRAY_MAX_GAMES) return;

	m_native->banner_sources[t_game].assign(t_encoded.begin(), t_encoded.end());
	m_native->images.banners[t_game].Reset();
	m_native->images.blurred_banners[t_game].Reset();

	if (m_native->toast.login.game == t_game) {
		m_native->toast.banner.Reset();
	}
}

auto Tray::set_profile_icon(u32 t_icon, std::vector<u8> t_image) -> void
{
	if (m_native->avatar_sources.contains(t_icon)) return;

	m_native->avatar_sources.emplace(t_icon, std::move(t_image));
	m_native->images.avatars.erase(t_icon);
}

auto Tray::set_rank_crest(u32 t_crest, std::span<const u8> t_png) -> void
{
	m_native->crest_sources[t_crest] = t_png;
	m_native->images.crests.erase(t_crest);
}

auto Tray::set_rank_frame(u32 t_frame, std::span<const u8> t_png) -> void
{
	m_native->frame_sources[t_frame] = t_png;
	m_native->images.frames.erase(t_frame);
}

auto Tray::Native::shown_icon() const -> HICON
{
	return locked && locked_icon != nullptr ? locked_icon : icon;
}

auto Tray::Native::fill_tooltip(wchar_t (&t_tooltip)[128]) const -> void
{
	wcsncpy_s(t_tooltip, tooltip.c_str(), _TRUNCATE);

	if (locked) {
		wcsncat_s(t_tooltip, L" (locked)", _TRUNCATE);
	}
}

auto Tray::Native::update_icon() -> void
{
	if (!icon_added) return;

	NOTIFYICONDATAW data{
		.cbSize = sizeof(NOTIFYICONDATAW),
		.hWnd   = window,
		.uID    = K_TRAY_ICON_ID,
		.uFlags = NIF_ICON | NIF_TIP,
		.hIcon  = shown_icon(),
	};
	fill_tooltip(data.szTip);

	Shell_NotifyIconW(NIM_MODIFY, &data);
}

auto Tray::Native::ensure_popup() -> bool
{
	if (popup_ready) return true;

	clear_password();

	if (FAILED(D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, factory.GetAddressOf())) || FAILED(DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, __uuidof(IDWriteFactory), reinterpret_cast<IUnknown**>(writer.GetAddressOf())))) {
		debug_log::write(K_LOG_CATEGORY, "Direct2D or DirectWrite is unavailable, so the tray has no menu");
		return false;
	}

	const D2D1_STROKE_STYLE_PROPERTIES round = D2D1::StrokeStyleProperties(D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND, D2D1_CAP_STYLE_ROUND, D2D1_LINE_JOIN_ROUND);
	factory->CreateStrokeStyle(round, nullptr, 0, &stroke);

	const wchar_t* family = menu_font_family(writer.Get());
	formats.body          = make_format(writer.Get(), family, K_BODY_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.strong        = make_format(writer.Get(), family, K_BODY_SIZE, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.caption       = make_format(writer.Get(), family, K_CAPTION_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.count         = make_format(writer.Get(), family, K_CAPTION_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_TRAILING);
	formats.caps          = make_format(writer.Get(), family, K_CAPS_SIZE, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.hero_title    = make_format(writer.Get(), family, K_HERO_TITLE_SIZE, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.button        = make_format(writer.Get(), family, K_CAPTION_SIZE, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER);
	formats.message       = make_format(writer.Get(), family, K_TOAST_MESSAGE_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.toast_text    = make_format(writer.Get(), family, K_TOAST_TEXT_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.toast_title   = make_format(writer.Get(), family, K_TOAST_NAME_SIZE, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
	formats.keycap        = make_format(writer.Get(), family, K_KEYCAP_TEXT_SIZE, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER);

	if (formats.message) {
		formats.message->SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
		formats.message->SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR);
	}

	add_label_width = text_width(writer.Get(), formats.button.Get(), K_ADD_LABEL);

	const WNDCLASSEXW popup_class{
		.cbSize        = sizeof(WNDCLASSEXW),
		.lpfnWndProc   = popup_proc,
		.hInstance     = GetModuleHandleW(nullptr),
		.hCursor       = LoadCursorW(nullptr, IDC_ARROW),
		.lpszClassName = os::win32::K_TRAY_MENU_CLASS_NAME,
	};

	if (RegisterClassExW(&popup_class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS) {
		debug_log::write(K_LOG_CATEGORY, "RegisterClassExW for the tray menu failed, err=%lu", GetLastError());
		return false;
	}

	menu_window = popup_window(0);
	if (menu_window == nullptr) {
		debug_log::write(K_LOG_CATEGORY, "failed to create the tray menu window, err=%lu", GetLastError());
		return false;
	}

	popup_ready = true;

	return true;
}

auto Tray::Native::popup_window(DWORD t_extra_style) -> HWND
{
	return CreateWindowExW(WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | t_extra_style, os::win32::K_TRAY_MENU_CLASS_NAME, L"", WS_POPUP, 0, 0, 1, 1, nullptr, nullptr, GetModuleHandleW(nullptr), this);
}

auto Tray::Native::painter(float t_scale) const -> Painter
{
	return Painter{
		.factory     = factory.Get(),
		.writer      = writer.Get(),
		.formats     = &formats,
		.stroke      = stroke.Get(),
		.colors      = colors,
		.scale       = t_scale,
		.update_spin = update_spin,
		.password =
			PasswordField{
				.editor    = &password_field,
				.caret     = &caret,
				.scroll    = password_scroll,
				.blinked   = caret_shown(),
				.unlocking = unlocking,
				.wrong     = wrong_password,
				.shift     = shake_offset(),
				.spin      = spin_seconds / K_SPIN_SECONDS,
			},
		.images  = &images,
		.shimmer = shimmer,
	};
}

auto Tray::Native::build_rail() -> void
{
	const std::optional<u32> hot = rail.hot;

	rail.rows.clear();
	rail.hot.reset();
	chosen.reset();

	for (u32 i = 0; i < menu.game_count && !menu.locked; i += 1) {
		const TrayGame& game = menu.games[i];

		rail.rows.push_back(Row{.kind = RowKind::GAME, .label = win32::to_wide(game.title), .item = i, .icon = game.game});

		if (remembered_game == game.game) {
			chosen = static_cast<u32>(rail.rows.size() - 1);
		}
	}

	if (!chosen && !rail.rows.empty()) {
		chosen = 0;
	}

	if (menu.locked) {
		rail.rows.push_back(Row{.kind = RowKind::NOTE, .label = std::wstring{K_LOCKED_TITLE}, .glyph = Glyph::LOCK});
	}

	if (update != TrayUpdate::NONE) {
		const bool installing = update == TrayUpdate::INSTALLING;
		rail.rows.push_back(Row{.kind = RowKind::ACTION, .label = installing ? K_UPDATING_LABEL : K_UPDATE_LABEL, .glyph = installing ? Glyph::REFRESH : Glyph::DOWNLOAD, .action = TrayEventType::SHOW_UPDATES});
	}

	rail.rows.push_back(Row{.kind = RowKind::ACTION, .label = std::wstring{L"Open "} + win32::K_APP_NAME_WIDE, .glyph = Glyph::OPEN, .action = TrayEventType::SHOW_WINDOW});

	if (menu.can_lock && !menu.locked) {
		rail.rows.push_back(Row{.kind = RowKind::ACTION, .label = L"Lock vault", .glyph = Glyph::LOCK, .action = TrayEventType::LOCK});
	}

	rail.rows.push_back(Row{.kind = RowKind::ACTION, .label = L"Quit", .glyph = Glyph::POWER, .action = TrayEventType::EXIT, .destructive = true});

	for (const u32 index : std::views::iota(0u, static_cast<u32>(rail.rows.size()))) {
		rail.rows[index].chosen = chosen == index ? 1.0f : 0.0f;
	}

	if (hot && *hot < rail.rows.size()) {
		rail.hot = hot;
	}
}

auto Tray::Native::build_game_labels() -> void
{
	game_labels.clear();

	for (const TrayGame& game : std::span{menu.games, menu.game_count}) {
		game_labels.push_back(win32::to_wide(game.short_title));
	}
}

auto Tray::Native::build_body() -> void
{
	const std::vector<ShownRow> before = shown_rows(body);

	body.rows.clear();
	body.hot.reset();

	if (menu.locked) {
		body.rows.push_back(Row{.kind = RowKind::HEADING, .label = std::wstring{K_LOCKED_TITLE}, .detail = std::wstring{K_LOCKED_CAPTION}, .height = K_HEADING_ROW_HEIGHT});

		if (menu.can_unlock) {
			body.rows.push_back(Row{.kind = RowKind::PASSWORD, .height = K_PASSWORD_ROW_HEIGHT});
		}

		return;
	}

	const TrayGame* game = chosen_game();

	if (game == nullptr) {
		body.rows.push_back(Row{.kind = RowKind::NOTE, .label = L"No games", .height = K_ROW_HEIGHT});
		return;
	}

	for (const u32 index : std::views::iota(game->first_account, std::min(game->first_account + game->account_count, menu.account_count))) {
		const TrayAccount&  account  = menu.accounts[index];
		const TrayStanding& standing = account.standing;
		const std::wstring  tier     = uppercased(win32::to_wide(standing.tier));
		const std::wstring  region   = uppercased(win32::to_wide(account.region));

		body.rows.push_back(Row{
			.kind                  = RowKind::ACCOUNT,
			.label                 = win32::to_wide(account.name),
			.detail                = region,
			.note                  = win32::to_wide(account.note),
			.item                  = index,
			.blank_avatar          = standing.blank_icon,
			.looking_up            = standing.looking_up,
			.avatar                = standing.show_profile ? std::optional{standing.icon} : std::nullopt,
			.crest                 = standing.crest,
			.unranked              = standing.unranked,
			.tier                  = tier,
			.points                = win32::to_wide(standing.points),
			.tier_color            = standing.tier_color,
			.frame                 = standing.show_profile ? standing.frame : std::nullopt,
			.frame_width_per_icon  = standing.frame_width_per_icon,
			.frame_center_from_top = standing.frame_center_from_top,
			.tier_width            = tracked_width(writer.Get(), formats.caps.Get(), tier, K_TIER_TRACKING),
			.id                    = account.id,
			.detail_width          = tracked_width(writer.Get(), formats.caps.Get(), region, K_CAPS_TRACKING),
			.height                = K_ACCOUNT_ROW_HEIGHT,
		});
	}

	if (body.rows.empty()) {
		body.rows.push_back(Row{.kind = RowKind::NOTE, .label = std::wstring{K_NO_ACCOUNTS_LABEL}, .height = K_ROW_HEIGHT});
	}

	lay_out_body();
	slide_from(&body, before);
}

auto Tray::Native::lay_out_body() -> void
{
	float y = K_LIST_TOP;

	for (Row& row : body.rows) {
		row.top = y;
		y += row.height;
	}

	body.content_height = y + K_PANEL_PADDING;
}

auto Tray::Native::lay_out_rail() -> void
{
	float top    = K_RAIL_TOP;
	float bottom = rail.height - K_RAIL_BOTTOM;

	for (Row& row : rail.rows) {
		if (!is_tile(row)) continue;

		row.top    = top;
		row.height = K_TILE_SIZE;
		top += K_TILE_SIZE + K_RAIL_GAP;
	}

	for (Row& row : rail.rows | std::views::reverse) {
		if (row.kind != RowKind::ACTION) continue;

		row.height = K_TOOL_HEIGHT;
		row.top    = bottom - K_TOOL_HEIGHT;
		bottom     = row.top - K_RAIL_GAP;
	}
}

auto Tray::Native::needed_height() const -> float
{
	float rail_height = K_RAIL_TOP + K_RAIL_SPACER_MIN + K_RAIL_BOTTOM;

	for (const Row& row : rail.rows) {
		rail_height += (is_tile(row) ? K_TILE_SIZE : K_TOOL_HEIGHT) + K_RAIL_GAP;
	}

	if (view == BodyView::FORM) return std::max(rail_height, form_layout(D2D1::RectF(0.0f, 0.0f, K_BODY_WIDTH, 0.0f), form.riot_id_shown).needed_height);
	if (!shows_hero()) return std::max(rail_height, rows_height(body) + K_LOCKED_INSET * 2.0f);

	float shown_rows = 0.0f;
	u32   accounts   = 0;

	for (const Row& row : body.rows) {
		if (row.kind == RowKind::ACCOUNT && accounts == K_MOST_SHOWN_ACCOUNTS) break;

		accounts += row.kind == RowKind::ACCOUNT ? 1 : 0;
		shown_rows += row.height;
	}

	return std::max(rail_height, K_HERO_HEIGHT + K_LIST_TOP + shown_rows + K_PANEL_PADDING);
}

auto Tray::Native::fit_panel() -> void
{
	const float most = panel_area.bottom - panel_area.top;

	target_height = std::clamp(needed_height(), std::min(K_MIN_PANEL_HEIGHT, most), most);
}

auto Tray::Native::panel_rect() const -> D2D1_RECT_F
{
	const float top = grows_up ? snapped(panel_area.bottom - panel_height, scale) : panel_area.top;

	return D2D1::RectF(panel_area.left, top, panel_area.right, top + panel_height);
}

auto Tray::Native::hero_box() const -> D2D1_RECT_F
{
	const D2D1_RECT_F panel = panel_rect();

	return D2D1::RectF(panel.left + K_RAIL_WIDTH, panel.top, panel.right, panel.top + K_HERO_HEIGHT);
}

auto Tray::Native::shows_hero() const -> bool
{
	return !menu.locked && chosen.has_value() && view == BodyView::ACCOUNTS;
}

auto Tray::Native::shows_list() const -> bool
{
	return view == BodyView::ACCOUNTS;
}

auto Tray::Native::chosen_game() const -> const TrayGame*
{
	if (!chosen || *chosen >= rail.rows.size() || !rail.rows[*chosen].item) return nullptr;

	return &menu.games[*rail.rows[*chosen].item];
}

auto Tray::Native::marker_target() const -> float
{
	if (!chosen || *chosen >= rail.rows.size()) return marker;

	const Row& tile = rail.rows[*chosen];

	return tile.top + tile.height * 0.5f;
}

auto Tray::Native::place_panels() -> void
{
	const D2D1_RECT_F panel     = panel_rect();
	const float       body_left = panel.left + K_RAIL_WIDTH;

	rail.frame  = D2D1::RectF(panel.left, panel.top, body_left, panel.bottom);
	rail.height = panel.bottom - panel.top;
	lay_out_rail();

	const D2D1_RECT_F area = D2D1::RectF(body_left, panel.top, panel.right, panel.bottom);

	if (area.top != form_area.top || area.bottom != form_area.bottom || area.left != form_area.left) {
		form_area  = area;
		form_frame = form_layout(form_area, form.riot_id_shown);
	}

	if (shows_hero()) {
		body.frame = D2D1::RectF(body_left, panel.top + K_HERO_HEIGHT, panel.right, panel.bottom);
		fit_rows(&body, body.frame.bottom - body.frame.top);
		return;
	}

	body.frame = D2D1::RectF(body_left + K_LOCKED_INSET, panel.top, panel.right - K_LOCKED_INSET, panel.bottom);

	float y = std::round((area.bottom - area.top - rows_height(body)) * 0.5f);
	for (Row& row : body.rows) {
		row.top = y;
		y += row.height;
	}

	body.content_height = area.bottom - area.top;
	fit_rows(&body, body.content_height);
}

auto Tray::Native::choose_game(u32 t_row) -> void
{
	if (chosen == t_row && view == BodyView::ACCOUNTS) return;

	chosen          = t_row;
	remembered_game = rail.rows[t_row].icon;
	view            = BodyView::ACCOUNTS;
	drag            = RowDrag{};
	body.scroll     = Scroll{};
	body.rows.clear();
	raised.reset();
	popup.reset();
	form_hot.reset();
	wipe_form();
	build_body();
	fit_panel();
	place_panels();
	start_animation();
}

auto Tray::Native::form_region_width() const -> float
{
	float widest = text_width(writer.Get(), formats.body.Get(), K_REGION_LABEL);

	for (const RegionOption& option : K_REGION_OPTIONS) {
		widest = std::max(widest, text_width(writer.Get(), formats.body.Get(), win32::to_wide(option.code)));
	}

	return std::ceil(K_FORM_FIELD_PADDING * 2.0f + widest + K_ICON_GAP + K_CHEVRON_SIZE);
}

auto Tray::Native::form_tile_min_width() const -> float
{
	float widest = 0.0f;

	for (const std::wstring& label : game_labels) {
		widest = std::max(widest, text_width(writer.Get(), formats.body.Get(), label));
	}

	return std::ceil(K_FORM_TILE_PADDING * 2.0f + K_ICON_SIZE + K_FORM_TILE_ICON_GAP + widest);
}

auto Tray::Native::form_layout(const D2D1_RECT_F& t_area, bool t_riot_id_shown) const -> FormLayout
{
	FormLayout  layout;
	const float left   = t_area.left + K_FORM_PADDING;
	const float right  = t_area.right - K_FORM_PADDING;
	const float width  = right - left;
	const float column = (width - K_FORM_COLUMN_GAP) * 0.5f;
	const float second = left + column + K_FORM_COLUMN_GAP;
	const float middle = t_area.top + K_FORM_HEADER_HEIGHT * 0.5f;

	const auto place = [](float t_left, float t_top, float t_width, D2D1_RECT_F* t_label, D2D1_RECT_F* t_field) {
		*t_label = D2D1::RectF(t_left, t_top, t_left + t_width, t_top + K_FORM_LABEL_HEIGHT);
		*t_field = D2D1::RectF(t_left, t_label->bottom, t_left + t_width, t_label->bottom + K_FORM_FIELD_HEIGHT);
	};

	layout.back   = D2D1::RectF(left, middle - K_FORM_BACK_SIZE * 0.5f, left + K_FORM_BACK_SIZE, middle + K_FORM_BACK_SIZE * 0.5f);
	layout.header = D2D1::RectF(layout.back.right + K_ICON_GAP, t_area.top, right, t_area.top + K_FORM_HEADER_HEIGHT);

	float row_top = t_area.top + K_FORM_HEADER_HEIGHT;

	if (t_riot_id_shown) {
		const float region_width = form_region_width();
		const float name_width   = std::min(K_FORM_NAME_MAX_WIDTH, width - K_FORM_HASH_WIDTH - K_FORM_TAG_WIDTH - region_width);
		const float hash_left    = left + name_width;
		const float tag_left     = hash_left + K_FORM_HASH_WIDTH;
		const float region_left  = tag_left + K_FORM_TAG_WIDTH;

		place(left, row_top, region_left + region_width - left, &layout.labels[FormField::RIOT_NAME], &layout.riot_id_box);

		const D2D1_RECT_F& box              = layout.riot_id_box;
		layout.fields[FormField::RIOT_NAME] = D2D1::RectF(left, box.top, hash_left, box.bottom);
		layout.hash                         = D2D1::RectF(hash_left, box.top, tag_left, box.bottom);
		layout.fields[FormField::RIOT_TAG]  = D2D1::RectF(tag_left, box.top, region_left, box.bottom);
		layout.region                       = D2D1::RectF(region_left, box.top, box.right, box.bottom);
		row_top                             = box.bottom + K_FORM_ROW_GAP;
	}

	place(left, row_top, column, &layout.labels[FormField::USERNAME], &layout.fields[FormField::USERNAME]);
	place(second, row_top, column, &layout.labels[FormField::PASSWORD], &layout.fields[FormField::PASSWORD]);
	place(left, layout.fields[FormField::USERNAME].bottom + K_FORM_ROW_GAP, width, &layout.labels[FormField::NOTE], &layout.fields[FormField::NOTE]);

	const D2D1_RECT_F& password    = layout.fields[FormField::PASSWORD];
	const float        reveal_edge = (K_FORM_FIELD_HEIGHT - K_FORM_REVEAL_SIZE) * 0.5f;
	layout.reveal                  = D2D1::RectF(password.right - reveal_edge - K_FORM_REVEAL_SIZE, password.top + reveal_edge, password.right - reveal_edge, password.bottom - reveal_edge);

	float      content_bottom = layout.fields[FormField::NOTE].bottom;
	const auto count          = static_cast<u32>(game_labels.size());
	const bool has_games      = count > 1;

	if (has_games) {
		const float tiles_top  = content_bottom + K_FORM_ROW_GAP + K_FORM_LABEL_HEIGHT;
		const auto  fitting    = static_cast<u32>((width + K_FORM_TILE_GAP) / (form_tile_min_width() + K_FORM_TILE_GAP));
		const u32   columns    = std::clamp(fitting, 1u, count);
		const float tile_width = std::floor((width - K_FORM_TILE_GAP * static_cast<float>(columns - 1)) / static_cast<float>(columns));

		layout.games_label = D2D1::RectF(left, tiles_top - K_FORM_LABEL_HEIGHT, right, tiles_top);

		for (const u32 index : std::views::iota(0u, count)) {
			const float tile_left = left + static_cast<float>(index % columns) * (tile_width + K_FORM_TILE_GAP);
			const float tile_top  = tiles_top + static_cast<float>(index / columns) * (K_FORM_TILE_HEIGHT + K_FORM_TILE_GAP);

			layout.games.push_back(D2D1::RectF(tile_left, tile_top, tile_left + tile_width, tile_top + K_FORM_TILE_HEIGHT));
		}

		content_bottom = layout.games.back().bottom;
	}

	layout.needed_height = content_bottom + K_FORM_ROW_GAP + K_FORM_BUTTON_HEIGHT + K_FORM_PADDING - t_area.top;

	const auto  button_width = [this](std::wstring_view t_label) { return text_width(writer.Get(), formats.button.Get(), t_label) + K_FORM_BUTTON_PADDING * 2.0f; };
	const float bottom       = t_area.bottom - K_FORM_PADDING;
	const float top          = bottom - K_FORM_BUTTON_HEIGHT;
	const float save_left    = right - button_width(K_SAVE_LABEL);
	const float cancel_left  = save_left - K_FORM_BUTTON_GAP - button_width(K_CANCEL_LABEL);

	layout.save   = D2D1::RectF(save_left, top, right, bottom);
	layout.cancel = D2D1::RectF(cancel_left, top, save_left - K_FORM_BUTTON_GAP, bottom);

	const float list_height = K_PANEL_PADDING * 2.0f + K_REGION_ROW_HEIGHT * static_cast<float>(K_REGION_ROWS_SHOWN);
	const float below       = layout.region.bottom + K_REGION_LIST_GAP;
	const float above       = layout.region.top - K_REGION_LIST_GAP - list_height;
	const bool  fits_below  = below + list_height <= t_area.bottom;
	const float list_top    = fits_below ? below : std::max(above, t_area.top + K_PANEL_PADDING);
	const float list_right  = layout.region.right;
	layout.regions          = D2D1::RectF(list_right - K_REGION_LIST_WIDTH, list_top, list_right, list_top + list_height);

	return layout;
}

auto Tray::Native::to_menu_space(const RECT& t_screen) const -> D2D1_RECT_F
{
	const float left   = static_cast<float>(t_screen.left - menu_origin.x) / scale;
	const float top    = static_cast<float>(t_screen.top - menu_origin.y) / scale;
	const float right  = static_cast<float>(t_screen.right - menu_origin.x) / scale;
	const float bottom = static_cast<float>(t_screen.bottom - menu_origin.y) / scale;

	return D2D1::RectF(left, top, right, bottom);
}

auto Tray::Native::show_menu_at(POINT t_anchor) -> void
{
	if (!ensure_popup()) return;

	close_menu();

	menu_anchor = t_anchor;
	menu        = TrayMenu{};
	menu.locked = locked;
	if (fill_menu) {
		fill_menu(&menu);
	}

	const HMONITOR monitor = MonitorFromPoint(t_anchor, MONITOR_DEFAULTTONEAREST);
	MONITORINFO    info{.cbSize = sizeof(MONITORINFO)};
	GetMonitorInfoW(monitor, &info);
	work = info.rcWork;

	const float new_scale = monitor_scale(monitor);
	if (new_scale != scale) {
		scale  = new_scale;
		images = MenuImages{};
	}

	update = menu.update;
	view   = BodyView::ACCOUNTS;
	body   = Panel{};
	rail   = Panel{};
	build_game_labels();
	build_rail();
	build_body();

	const auto margin = static_cast<LONG>(std::ceil(K_SHADOW_MARGIN * scale));
	const auto width  = static_cast<LONG>(std::lround(K_PANEL_WIDTH * scale));
	SIZE       wanted{width, static_cast<LONG>(std::lround(std::min(needed_height(), K_MAX_PANEL_HEIGHT) * scale))};
	RECT       placed{};
	CalculatePopupWindowPosition(&t_anchor, &wanted, TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_WORKAREA, nullptr, &placed);

	grows_up        = placed.top < t_anchor.y;
	const LONG room = grows_up ? placed.bottom - work.top : work.bottom - placed.top;
	const LONG most = std::min(static_cast<LONG>(std::lround(K_MAX_PANEL_HEIGHT * scale)), room);
	const RECT area = grows_up ? RECT{placed.left, placed.bottom - most, placed.right, placed.bottom} : RECT{placed.left, placed.top, placed.right, placed.top + most};

	menu_origin = POINT{area.left - margin, area.top - margin};
	menu_size   = SIZE{area.right - area.left + margin * 2, area.bottom - area.top + margin * 2};
	panel_area  = to_menu_space(area);
	form_area   = D2D1_RECT_F{};

	fit_panel();
	panel_height = target_height;
	place_panels();
	marker = marker_target();

	open           = true;
	activated      = false;
	tracking_leave = false;
	rail_focused   = false;
	drag           = RowDrag{};
	add_hot        = false;
	add_hover      = 0.0f;
	tip_row.reset();
	tip_wait  = 0.0f;
	tip_shown = 0.0f;
	form_hot.reset();
	popup.reset();
	raised.reset();
	caret.restart();
	appear      = 0.0f;
	caret_epoch = Clock::now();

	render_menu();
	ShowWindow(menu_window, SW_SHOW);
	SetForegroundWindow(menu_window);
	SetTimer(menu_window, K_WATCH_TIMER, K_WATCH_INTERVAL_MS, nullptr);
	start_animation();
}

auto Tray::Native::reload_menu() -> void
{
	if (!open) return;

	menu        = TrayMenu{};
	menu.locked = locked;
	if (fill_menu) {
		fill_menu(&menu);
	}

	build_game_labels();
	build_rail();
	drag = RowDrag{};
	popup.reset();

	if (view == BodyView::FORM && chosen_game() == nullptr) {
		close_form();
	}

	if (view == BodyView::ACCOUNTS) {
		build_body();
	}

	form_area = D2D1_RECT_F{};
	fit_panel();
	place_panels();
	start_animation();
}

auto Tray::Native::close_menu() -> void
{
	if (!open) return;

	open         = false;
	animating    = false;
	rail_focused = false;
	view         = BodyView::ACCOUNTS;
	drag         = RowDrag{};
	rail.hot.reset();
	body.hot.reset();
	tip_row.reset();
	popup.reset();
	wipe_form();
	wrong_password = false;
	shake_seconds  = 0.0f;

	if (!unlocking) {
		clear_password();
	}

	KillTimer(menu_window, K_ANIMATION_TIMER);
	KillTimer(menu_window, K_WATCH_TIMER);
	KillTimer(menu_window, K_CARET_TIMER);
	menu_resolution.restore();
	ShowWindow(menu_window, SW_HIDE);
}

auto Tray::Native::choose(const Row& t_row) -> void
{
	TrayEvent event{.type = t_row.action};

	if (t_row.kind == RowKind::ACCOUNT) {
		if (locked || !t_row.item || *t_row.item >= menu.account_count) return;

		const TrayAccount& account = menu.accounts[*t_row.item];
		event                      = TrayEvent{.type = TrayEventType::QUICK_LOGIN, .game = account.game, .row = account.row};
	}

	close_menu();
	pending_event = event;
}

auto Tray::Native::use_tool(const Row& t_row) -> void
{
	if (t_row.action == TrayEventType::SHOW_UPDATES) {
		press_update();
	} else {
		choose(t_row);
	}
}

auto Tray::Native::open_add_form() -> void
{
	const TrayGame* game = chosen_game();
	if (game == nullptr) return;

	start_form(menu.asks_riot_id);
	form.game          = game->game;
	form.visible_games = static_cast<u16>(1u << form.game);
	view               = BodyView::FORM;
	add_hot            = false;
	drag               = RowDrag{};
	body.hot.reset();
	fit_panel();
	start_animation();
}

auto Tray::Native::open_edit_form(u32 t_body_row) -> void
{
	const Row& row = body.rows[t_body_row];
	if (!row.item || !fill_form) return;

	const TrayAccount& account = menu.accounts[*row.item];
	TrayAccountForm    filled{};
	fill_form(account.game, account.row, &filled);

	if (filled.editing) {
		const std::string_view      riot_input = filled.riot_id;
		const std::optional<RiotId> riot_id    = parse_riot_id(riot_input);

		start_form(true);
		form.editing       = true;
		form.game          = filled.game;
		form.row           = filled.row;
		form.region        = region_index(filled.region);
		form.visible_games = filled.visible_games;
		form.fields[FormField::USERNAME].set_value(filled.username);
		form.fields[FormField::PASSWORD].set_value(filled.password);
		form.fields[FormField::NOTE].set_value(filled.note);
		form.fields[FormField::RIOT_NAME].set_value(riot_id ? riot_id->game_name : riot_input);
		form.fields[FormField::RIOT_TAG].set_value(riot_id ? riot_id->tag_line : std::string_view{});
		form.regions.selected = static_cast<u32>(form.region);

		view = BodyView::FORM;
		body.hot.reset();
		fit_panel();
	}

	SecureZeroMemory(&filled, sizeof(filled));
	start_animation();
}

auto Tray::Native::start_form(bool t_riot_id_shown) -> void
{
	wipe_form();

	for (const FormField field : each<FormField>()) {
		form.fields[field].set_max_length(static_cast<u32>(K_FORM_CAPACITIES[field] - 1));
	}

	form.riot_id_shown                        = t_riot_id_shown;
	form.focus                                = first_form_field(form);
	form.fields[FormField::PASSWORD].m_masked = true;
	form_frame                                = form_layout(form_area, t_riot_id_shown);
	build_region_list();
	caret.restart();
	form_hot.reset();
	caret_epoch = Clock::now();
}

auto Tray::Native::wipe_form() -> void
{
	for (TextEditor& field : form.fields) {
		field.set_value({});
	}

	form = AccountFormState{};
}

auto Tray::Native::close_form() -> void
{
	wipe_form();
	form_hot.reset();
	popup.reset();
	view = BodyView::ACCOUNTS;
	build_body();
	fit_panel();
	start_animation();
}

auto Tray::Native::submit_form() -> void
{
	const std::optional<std::string> riot_id = normalized_riot_id(joined_riot_id(form));

	form.show_required = true;

	if (has_riot_id_problem(form)) {
		const bool needs_tag = !form.fields[FormField::RIOT_NAME].value().empty() && form.fields[FormField::RIOT_TAG].value().empty();
		focus_field(needs_tag ? FormField::RIOT_TAG : FormField::RIOT_NAME);
		return;
	}

	for (const FormField field : K_PLAIN_FIELDS) {
		if (has_field_problem(form, field)) {
			focus_field(field);
			return;
		}
	}

	if (lacks_region(form)) return;

	SecureZeroMemory(&saved_form, sizeof(saved_form));
	saved_form = TrayAccountForm{.editing = form.editing, .game = form.game, .row = form.row, .visible_games = form.visible_games};
	copy_to(form.fields[FormField::USERNAME].value(), saved_form.username);
	copy_to(form.fields[FormField::PASSWORD].value(), saved_form.password);
	copy_to(form.fields[FormField::NOTE].value(), saved_form.note);
	copy_to(riot_id ? std::string_view{*riot_id} : std::string_view{}, saved_form.riot_id);
	copy_to(K_REGION_OPTIONS[form.region].code, saved_form.region);

	pending_event = TrayEvent{.type = TrayEventType::SAVE_ACCOUNT};
	close_form();
}

auto Tray::Native::toggle_form_game(usize t_index) -> void
{
	if (t_index >= menu.game_count) return;

	const auto bit    = static_cast<u16>(1u << menu.games[t_index].game);
	const bool chosen = (form.visible_games & bit) != 0;

	if (chosen && form.visible_games == bit) return;

	form.visible_games = static_cast<u16>(form.visible_games ^ bit);
}

auto Tray::Native::focus_field(FormField t_field) -> void
{
	if (t_field != form.focus) {
		form.fields[form.focus].release();
		form.focus = t_field;
	}

	edited_text(true);
}

auto Tray::Native::form_key(WPARAM t_key) -> void
{
	const os::Modifiers held = os::modifiers();

	switch (t_key) {
		case VK_ESCAPE: {
			if (form.regions_open) {
				form.regions_open = false;
				start_animation();
			} else {
				close_form();
			}

			break;
		}

		case VK_TAB: {
			focus_field(next_form_field(form, held.shift ? -1 : 1));
			break;
		}

		case VK_RETURN: {
			submit_form();
			break;
		}

		default: {
			edited_text(form.fields[form.focus].press_key(win32::key_from_virtual_key(t_key), held));
			break;
		}
	}
}

auto Tray::Native::build_region_list() -> void
{
	Panel& list = form.regions;
	list.rows.clear();

	for (const RegionOption& option : K_REGION_OPTIONS) {
		list.rows.push_back(Row{.kind = RowKind::OPTION, .label = win32::to_wide(option.label), .height = K_REGION_ROW_HEIGHT});
	}

	float y = K_PANEL_PADDING;
	for (Row& row : list.rows) {
		row.top = y;
		y += row.height;
	}

	list.content_height = y + K_PANEL_PADDING;
	list.frame          = form_frame.regions;
	list.selected       = static_cast<u32>(form.region);
	fit_rows(&list, list.frame.bottom - list.frame.top);
}

auto Tray::Native::open_regions() -> void
{
	Panel&      list   = form.regions;
	const Row&  chosen = list.rows[form.region];
	const float middle = chosen.top + chosen.height * 0.5f - list.height * 0.5f;

	list.selected      = static_cast<u32>(form.region);
	list.scroll.target = std::clamp(middle, 0.0f, max_scroll(list));
	list.scroll.offset = list.scroll.target;
	list.hot.reset();
	form.regions_open = true;
	start_animation();
}

auto Tray::Native::form_hit(D2D1_POINT_2F t_point) const -> std::optional<FormHit>
{
	const FormLayout& layout = form_frame;
	const float       x      = t_point.x;
	const float       y      = t_point.y;

	if (form.regions_open && contains(form.regions.frame, x, y)) {
		const Panel&             list   = form.regions;
		const std::optional<u32> option = over_scrollbar(list, t_point) ? std::nullopt : row_at(list, y - list.frame.top + list.scroll.offset);
		if (option) return FormHit{.target = FormTarget::REGION_OPTION, .index = *option};

		return std::nullopt;
	}

	if (contains(layout.back, x, y)) return FormHit{.target = FormTarget::BACK};
	if (contains(layout.reveal, x, y)) return FormHit{.target = FormTarget::REVEAL};
	if (contains(layout.region, x, y)) return FormHit{.target = FormTarget::REGION};
	if (contains(layout.hash, x, y)) return FormHit{.target = FormTarget::FIELD, .field = FormField::RIOT_TAG};
	if (contains(layout.cancel, x, y)) return FormHit{.target = FormTarget::CANCEL};
	if (contains(layout.save, x, y)) return FormHit{.target = FormTarget::SAVE};

	for (const FormField field : each<FormField>()) {
		if (contains(layout.fields[field], x, y)) return FormHit{.target = FormTarget::FIELD, .field = field};
	}

	for (const usize index : std::views::iota(usize{0}, layout.games.size())) {
		if (contains(layout.games[index], x, y)) return FormHit{.target = FormTarget::GAME, .index = index};
	}

	return std::nullopt;
}

auto Tray::Native::click_form(D2D1_POINT_2F t_point) -> void
{
	const std::optional<FormHit> hit = form_hit(t_point);

	if (form.regions_open && (!hit || hit->target != FormTarget::REGION_OPTION)) {
		form.regions_open = false;
		start_animation();
		return;
	}

	if (!hit) return;

	switch (hit->target) {
		case FormTarget::BACK:
		case FormTarget::CANCEL: {
			close_form();
			return;
		}

		case FormTarget::FIELD: {
			break;
		}

		case FormTarget::REVEAL: {
			TextEditor& password = form.fields[FormField::PASSWORD];
			password.m_masked    = !password.m_masked;
			break;
		}

		case FormTarget::REGION: {
			open_regions();
			break;
		}

		case FormTarget::REGION_OPTION: {
			form.region           = hit->index;
			form.regions.selected = static_cast<u32>(hit->index);
			form.regions_open     = false;
			break;
		}

		case FormTarget::GAME: {
			toggle_form_game(hit->index);
			break;
		}

		case FormTarget::SAVE: {
			submit_form();
			return;
		}
	}

	start_animation();
}

auto Tray::Native::password_row_box() const -> std::optional<D2D1_RECT_F>
{
	const auto row = std::ranges::find(body.rows, RowKind::PASSWORD, &Row::kind);
	if (!shows_password_field() || row == body.rows.end()) return std::nullopt;

	return row_box(body, *row);
}

auto Tray::Native::focused_text() -> std::optional<FocusedText>
{
	if (const std::optional<D2D1_RECT_F> row = password_row_box()) {
		const D2D1_POINT_2F origin = D2D1::Point2F(body.frame.left, body.frame.top);
		return FocusedText{.editor = &password_field, .box = password_text_box(*row, shake_offset()), .scroll = &password_scroll, .origin = origin};
	}

	if (view != BodyView::FORM) return std::nullopt;

	return FocusedText{.editor = &form.fields[form.focus], .box = field_text_box(form_frame, form.focus), .scroll = &form.scroll[form.focus], .origin = D2D1::Point2F()};
}

auto Tray::Native::text_at(D2D1_POINT_2F t_point) -> bool
{
	if (const std::optional<D2D1_RECT_F> row = password_row_box()) {
		const D2D1_RECT_F field = password_field_rect(*row);
		const float       x     = t_point.x - body.frame.left;
		const float       y     = t_point.y - body.frame.top;

		return contains(field, x, y) && !contains(password_submit_rect(field), x, y);
	}

	if (view != BodyView::FORM || form.regions_open) return false;

	const std::optional<FormHit> hit = form_hit(t_point);
	if (!hit || hit->target != FormTarget::FIELD) return false;

	focus_field(hit->field);
	return true;
}

auto Tray::Native::text_index_at(const FocusedText& t_text, float t_x) const -> u32
{
	IDWriteTextFormat*     body = formats.body.Get();
	char                   mask[K_TEXT_INPUT_CAPACITY];
	const std::string_view shown  = t_text.editor->shown_text(mask);
	const float            origin = t_text.origin.x + t_text.box.left - *t_text.scroll;

	for (usize index = 0; index < shown.size();) {
		const usize next   = next_codepoint(shown, index);
		const float before = utf8_width(writer.Get(), body, shown.substr(0, index));
		const float after  = utf8_width(writer.Get(), body, shown.substr(0, next));

		if (t_x < origin + (before + after) * 0.5f) return static_cast<u32>(index);

		index = next;
	}

	return static_cast<u32>(shown.size());
}

auto Tray::Native::follow_caret(float t_seconds) -> bool
{
	const std::optional<FocusedText> text = focused_text();
	if (!text) return false;

	IDWriteTextFormat*     body = formats.body.Get();
	char                   mask[K_TEXT_INPUT_CAPACITY];
	const std::string_view shown   = text->editor->shown_text(mask);
	const float            visible = std::max(0.0f, text->box.right - text->box.left - K_CARET_WIDTH);
	const float            caret_x = utf8_width(writer.Get(), body, shown.substr(0, text->editor->cursor()));
	const Vec2             size    = caret_size(writer.Get(), body, shown, text->editor->cursor());
	float&                 scroll  = *text->scroll;

	scroll = std::clamp(scroll, caret_x - visible, caret_x);
	scroll = std::clamp(scroll, 0.0f, std::max(0.0f, utf8_width(writer.Get(), body, shown) - visible));

	const Vec2 target{text->box.left + caret_x - scroll, text->box.bottom - size.y};
	caret.follow(target, Vec2{}, K_TEXT_LINE_HEIGHT, t_seconds, true);

	return !caret.is_settled();
}

auto Tray::Native::caret_look() -> CaretLook
{
	const std::optional<FocusedText> text = focused_text();
	if (!text || shows_password_field()) return CaretLook{};

	return CaretLook{.editor = text->editor, .motion = &caret, .text = text->box, .scroll = *text->scroll, .blinked = caret_shown()};
}

auto Tray::Native::edited_text(bool t_changed) -> void
{
	if (!t_changed) return;

	wrong_password = false;
	caret_epoch    = Clock::now();
	start_animation();

	if (view == BodyView::FORM) {
		split_riot_id();
	}
}

auto Tray::Native::split_riot_id() -> void
{
	for (const FormField field : {FormField::RIOT_NAME, FormField::RIOT_TAG}) {
		const std::string_view value     = form.fields[field].value();
		const usize            separator = value.find(static_cast<char>(K_TAG_SEPARATOR));
		if (separator == std::string_view::npos) continue;

		const std::string name{trimmed(value.substr(0, separator))};
		const std::string tag{trimmed(value.substr(separator + 1))};

		if (field == FormField::RIOT_NAME || !name.empty()) {
			form.fields[FormField::RIOT_NAME].set_value(name);
		}

		form.fields[FormField::RIOT_TAG].set_value(tag);
		focus_field(FormField::RIOT_TAG);
		return;
	}
}

auto Tray::Native::press_text(D2D1_POINT_2F t_point) -> void
{
	if (unlocking || !text_at(t_point)) return;

	const std::optional<FocusedText> text = focused_text();
	if (!text) return;

	text->editor->press_at(text_index_at(*text, t_point.x), t_point.x);
	SetCapture(menu_window);
	edited_text(true);
}

auto Tray::Native::select_text(D2D1_POINT_2F t_point) -> void
{
	if (const std::optional<FocusedText> text = focused_text()) {
		edited_text(text->editor->drag_to(text_index_at(*text, t_point.x)));
	}
}

auto Tray::Native::finish_text_selection() -> void
{
	if (const std::optional<FocusedText> text = focused_text()) {
		text->editor->release();
	}

	ReleaseCapture();
}

auto Tray::Native::is_selecting_text() const -> bool
{
	if (shows_password_field()) return password_field.m_selecting;

	return view == BodyView::FORM && form.fields[form.focus].m_selecting;
}

auto Tray::Native::type_text(wchar_t t_unit) -> void
{
	const std::optional<FocusedText> text = focused_text();
	if (!text || unlocking) return;

	if (t_unit == K_TAG_SEPARATOR && view == BodyView::FORM && is_riot_id_field(form.focus)) {
		focus_field(FormField::RIOT_TAG);
		return;
	}

	if (IS_HIGH_SURROGATE(t_unit)) {
		high_surrogate = t_unit;
		return;
	}

	const wchar_t pair[]{std::exchange(high_surrogate, L'\0'), t_unit};
	const auto    units = IS_LOW_SURROGATE(t_unit) ? std::wstring_view{pair, std::size(pair)} : std::wstring_view{&t_unit, 1};

	char      utf8[K_UTF8_MAX_BYTES]{};
	const int length = WideCharToMultiByte(CP_UTF8, 0, units.data(), static_cast<int>(units.size()), utf8, static_cast<int>(std::size(utf8)), nullptr, nullptr);
	if (length <= 0) return;

	edited_text(text->editor->type(decode_utf8(std::string_view{utf8, static_cast<usize>(length)}, 0).value));
}

auto Tray::Native::open_popup(std::span<const MenuItem> t_items, D2D1_POINT_2F t_at, std::optional<u32> t_account_row) -> void
{
	const Painter                    popup_painter = painter(scale);
	const std::optional<FocusedText> text          = focused_text();
	const float                      ctrl          = keycap_width(popup_painter, K_SHORTCUT_KEY);
	float                            widest        = 0.0f;

	PopupMenu opened{.items = t_items, .account_row = t_account_row};

	for (const usize index : std::views::iota(usize{0}, t_items.size())) {
		const MenuItem&               item     = t_items[index];
		const std::optional<TextEdit> edit     = text_edit_for(item.action);
		const float                   label    = text_width(writer.Get(), formats.body.Get(), item.label);
		const float                   confirm  = item.destructive ? text_width(writer.Get(), formats.body.Get(), K_CONFIRM_LABEL) : 0.0f;
		const float                   shortcut = item.key.empty() ? 0.0f : K_POPUP_SHORTCUT_GAP + ctrl + K_KEYCAP_GAP + keycap_width(popup_painter, item.key);

		opened.enabled[index] = !edit || (text && text->editor->can_apply(*edit));
		widest                = std::max(widest, std::max(label, confirm) + shortcut);
	}

	const D2D1_RECT_F bounds = panel_rect();
	const float       width  = std::ceil(std::max(K_POPUP_MIN_WIDTH, widest + popup_label_inset(t_items) + K_POPUP_LABEL_INSET + K_POPUP_PADDING * 2.0f));
	const float       height = popup_height(t_items);
	const float       left   = std::clamp(t_at.x, bounds.left + K_PANEL_PADDING, std::max(bounds.left + K_PANEL_PADDING, bounds.right - K_PANEL_PADDING - width));
	const float       top    = std::clamp(t_at.y, bounds.top + K_PANEL_PADDING, std::max(bounds.top + K_PANEL_PADDING, bounds.bottom - K_PANEL_PADDING - height));

	opened.box = D2D1::RectF(left, top, left + width, top + height);
	popup      = opened;
	start_animation();
}

auto Tray::Native::close_popup() -> void
{
	popup.reset();
	start_animation();
}

auto Tray::Native::popup_item_at(D2D1_POINT_2F t_point) const -> std::optional<usize>
{
	if (!popup) return std::nullopt;

	for (const usize index : std::views::iota(usize{0}, popup->items.size())) {
		if (popup->enabled[index] && contains(popup_row(*popup, index), t_point.x, t_point.y)) return index;
	}

	return std::nullopt;
}

auto Tray::Native::choose_popup_item(D2D1_POINT_2F t_point) -> void
{
	const std::optional<usize> item = popup_item_at(t_point);

	if (item && popup->items[*item].destructive && popup->armed != item) {
		popup->armed         = item;
		popup->armed_seconds = K_CONFIRM_SECONDS;
		start_animation();
		return;
	}

	const PopupMenu chosen = *popup;
	close_popup();

	if (item) {
		run_menu_action(chosen.items[*item].action, chosen.account_row);
	}
}

auto Tray::Native::run_menu_action(MenuAction t_action, std::optional<u32> t_account_row) -> void
{
	if (const std::optional<TextEdit> edit = text_edit_for(t_action)) {
		if (const std::optional<FocusedText> text = focused_text()) {
			edited_text(text->editor->edit(*edit));
		}

		return;
	}

	if (!t_account_row || *t_account_row >= body.rows.size() || !body.rows[*t_account_row].item) return;

	const TrayAccount& account = menu.accounts[*body.rows[*t_account_row].item];

	switch (t_action) {
		case MenuAction::EDIT_ACCOUNT: {
			open_edit_form(*t_account_row);
			break;
		}

		case MenuAction::DELETE_ACCOUNT: {
			pending_event = TrayEvent{.type = TrayEventType::REMOVE_ACCOUNT, .game = account.game, .row = account.row};
			break;
		}

		case MenuAction::COPY_USERNAME: {
			pending_event = TrayEvent{.type = TrayEventType::COPY_USERNAME, .game = account.game, .row = account.row};
			break;
		}

		case MenuAction::COPY_PASSWORD: {
			pending_event = TrayEvent{.type = TrayEventType::COPY_PASSWORD, .game = account.game, .row = account.row};
			break;
		}

		case MenuAction::OPEN_OPGG_PAGE: {
			pending_event = TrayEvent{.type = TrayEventType::OPEN_OPGG_PAGE, .game = account.game, .row = account.row};
			break;
		}

		case MenuAction::OPEN_DPM_PAGE: {
			pending_event = TrayEvent{.type = TrayEventType::OPEN_DPM_PAGE, .game = account.game, .row = account.row};
			break;
		}

		default: {
			break;
		}
	}
}

auto Tray::Native::row_at(const Panel& t_panel, float t_y) const -> std::optional<u32>
{
	for (const u32 i : std::views::iota(0u, static_cast<u32>(t_panel.rows.size()))) {
		const Row& row = t_panel.rows[i];
		if (t_y >= row.top && t_y < row.top + row.height) return i;
	}

	return std::nullopt;
}

auto Tray::Native::rail_row_at(D2D1_POINT_2F t_point) const -> std::optional<u32>
{
	const float x = t_point.x - rail.frame.left;
	const float y = t_point.y - rail.frame.top;

	for (const u32 i : std::views::iota(0u, static_cast<u32>(rail.rows.size()))) {
		if (contains(rail_box(rail.rows[i]), x, y)) return i;
	}

	return std::nullopt;
}

auto Tray::Native::over_add_button(D2D1_POINT_2F t_point) const -> bool
{
	return shows_hero() && contains(add_button_rect(hero_box(), add_label_width, scale), t_point.x, t_point.y);
}

auto Tray::Native::menu_point(LPARAM t_lparam) const -> D2D1_POINT_2F
{
	return D2D1::Point2F(static_cast<float>(static_cast<short>(LOWORD(t_lparam))) / scale, static_cast<float>(static_cast<short>(HIWORD(t_lparam))) / scale);
}

auto Tray::Native::cursor_point() const -> D2D1_POINT_2F
{
	POINT cursor;
	GetCursorPos(&cursor);
	ScreenToClient(menu_window, &cursor);

	return D2D1::Point2F(static_cast<float>(cursor.x) / scale, static_cast<float>(cursor.y) / scale);
}

auto Tray::Native::load_menu_images(ID2D1RenderTarget* t_target) -> void
{
	for (const TrayGame& game : std::span{menu.games, menu.game_count}) {
		if (game.game >= K_TRAY_MAX_GAMES) continue;

		if (!images.rail_icons[game.game]) {
			images.rail_icons[game.game] = make_bitmap(t_target, game_icon_sources[game.game], K_TILE_ICON_SIZE, K_ICON_RADIUS, scale);
		}

		if (!images.game_icons[game.game]) {
			images.game_icons[game.game] = make_bitmap(t_target, game_icon_sources[game.game], K_ICON_SIZE, K_ICON_RADIUS, scale);
		}
	}

	if (const TrayGame* game = chosen_game(); game != nullptr && game->game < K_TRAY_MAX_GAMES) {
		const u32 shown = game->game;

		if (!images.banners[shown] || images.banner_focus[shown] != game->banner_focus_y) {
			const BannerBitmaps banner = make_banner_bitmaps(t_target, banner_sources[shown], D2D1::SizeF(K_BODY_WIDTH, K_HERO_HEIGHT), game->banner_focus_y, scale);

			images.banners[shown]         = banner.sharp;
			images.blurred_banners[shown] = banner.blurred;
			images.banner_focus[shown]    = game->banner_focus_y;
		}
	}

	for (const Row& row : body.rows) {
		if (row.avatar && !images.avatars.contains(*row.avatar)) {
			if (const auto source = avatar_sources.find(*row.avatar); source != avatar_sources.end()) {
				images.avatars[*row.avatar] = make_bitmap(t_target, source->second, K_AVATAR_SIZE, K_AVATAR_SIZE * 0.5f, scale);
			}
		}

		if (row.crest && !images.crests.contains(*row.crest)) {
			if (const auto source = crest_sources.find(*row.crest); source != crest_sources.end()) {
				images.crests[*row.crest] = make_bitmap(t_target, source->second, K_CREST_SIZE, 0.0f, scale);
			}
		}

		if (row.frame && !images.frames.contains(*row.frame)) {
			if (const auto source = frame_sources.find(*row.frame); source != frame_sources.end()) {
				images.frames[*row.frame] = make_wide_bitmap(t_target, source->second, K_AVATAR_SIZE * row.frame_width_per_icon, scale);
			}
		}
	}

	if (!images.avatars.contains(K_DEFAULT_PROFILE_ICON) && avatar_sources.contains(K_DEFAULT_PROFILE_ICON)) {
		images.avatars[K_DEFAULT_PROFILE_ICON] = make_bitmap(t_target, avatar_sources[K_DEFAULT_PROFILE_ICON], K_AVATAR_SIZE, K_AVATAR_SIZE * 0.5f, scale);
	}
}

auto Tray::Native::render_menu() -> void
{
	if (!prepare_canvas(&menu_canvas, factory.Get(), menu_size, scale)) return;

	ID2D1DCRenderTarget* target = menu_canvas.target.Get();
	load_menu_images(target);

	const TrayGame*     game  = chosen_game();
	const std::wstring  title = game != nullptr ? win32::to_wide(game->title) : std::wstring{};
	std::optional<Hero> hero;
	std::optional<Tip>  tip;

	if (shows_hero() && game != nullptr && game->game < K_TRAY_MAX_GAMES) {
		const u32 shown = game->game;

		hero = Hero{
			.box       = hero_box(),
			.banner    = images.banners[shown].Get(),
			.blurred   = images.blurred_banners[shown].Get(),
			.title     = title,
			.add       = add_button_rect(hero_box(), add_label_width, scale),
			.add_hover = add_hover,
		};
	}

	if (tip_row && *tip_row < rail.rows.size() && tip_shown > 0.0f) {
		const Row& row = rail.rows[*tip_row];
		tip            = Tip{.label = row.label, .left = rail.frame.right + K_TIP_GAP, .middle = rail.frame.top + row.top + row.height * 0.5f, .shown = tip_shown};
	}

	const FormView form_view{
		.state       = form,
		.layout      = form_frame,
		.hot         = form_hot,
		.games       = std::span{menu.games, menu.game_count},
		.game_labels = game_labels,
		.images      = images,
		.caret       = caret_look(),
	};
	const MenuScene scene{
		.panel  = panel_rect(),
		.rail   = rail,
		.body   = body,
		.view   = view,
		.hero   = hero,
		.marker = chosen && !menu.locked ? std::optional{marker} : std::nullopt,
		.tip    = tip,
		.raised = raised_row(),
		.form   = form_view,
		.popup  = popup ? &*popup : nullptr,
	};

	target->BeginDraw();
	paint_menu(target, painter(scale), scene);

	if (target->EndDraw() == D2DERR_RECREATE_TARGET) {
		menu_canvas.target.Reset();
		images = MenuImages{};
		return;
	}

	present_canvas(menu_canvas, menu_window, menu_origin, eased_out(appear));
}

auto Tray::Native::menu_cursor() const -> LPCWSTR
{
	if (popup) return popup->hot ? IDC_HAND : IDC_ARROW;

	const bool over_field = view == BodyView::FORM && form_hot && form_hot->target == FormTarget::FIELD;
	if (is_selecting_text() || over_field) return IDC_IBEAM;

	const bool over_row  = (rail.hot && !rail_focused) || body.hot.has_value();
	const bool form_part = view == BodyView::FORM && form_hot.has_value();

	return over_row || form_part || add_hot ? IDC_HAND : IDC_ARROW;
}

auto Tray::Native::on_pointer(LPARAM t_lparam) -> void
{
	if (!tracking_leave) {
		TRACKMOUSEEVENT track{.cbSize = sizeof(TRACKMOUSEEVENT), .dwFlags = TME_LEAVE, .hwndTrack = menu_window};
		tracking_leave = TrackMouseEvent(&track) != FALSE;
	}

	const D2D1_POINT_2F point = menu_point(t_lparam);

	if (body.scroll.grab) {
		drag_thumb(point.y - body.frame.top);
		return;
	}

	if (drag.pressed) {
		drag_row(point.y - body.frame.top + body.scroll.offset);
		return;
	}

	if (is_selecting_text()) {
		select_text(point);
		return;
	}

	if (popup) {
		popup->hot = popup_item_at(point);
		SetCursor(LoadCursorW(nullptr, menu_cursor()));
		start_animation();
		return;
	}

	const std::optional<u32> tile = rail_row_at(point);

	rail_focused = false;
	rail.hot     = tile && is_selectable(rail.rows[*tile]) ? tile : std::nullopt;
	add_hot      = over_add_button(point);
	form_hot     = view == BodyView::FORM ? form_hit(point) : std::nullopt;

	point_at_body(shows_list() && !add_hot && contains(body.frame, point.x, point.y) ? std::optional{point} : std::nullopt);

	if (form.regions_open) {
		const std::optional<FormHit> option = form_hot && form_hot->target == FormTarget::REGION_OPTION ? form_hot : std::nullopt;
		form.regions.hot                    = option ? std::optional{static_cast<u32>(option->index)} : std::nullopt;
		form.regions.scroll.over_bar        = contains(form.regions.frame, point.x, point.y) && over_scrollbar(form.regions, point);
	}

	SetCursor(LoadCursorW(nullptr, menu_cursor()));
	start_animation();
}

auto Tray::Native::point_at_body(std::optional<D2D1_POINT_2F> t_point) -> void
{
	body.scroll.over_bar   = false;
	body.scroll.over_thumb = false;

	if (!t_point) {
		if (!rail_focused) {
			body.hot.reset();
		}

		return;
	}

	const bool               bar   = over_scrollbar(body, *t_point);
	const float              y     = t_point->y - body.frame.top + body.scroll.offset;
	const std::optional<u32> row   = bar ? std::nullopt : row_at(body, y);
	const D2D1_RECT_F        thumb = bar ? thumb_rect(body) : D2D1_RECT_F{};
	const bool               lit   = row && is_selectable(body.rows[*row]);

	body.hot               = lit ? row : std::nullopt;
	body.scroll.over_bar   = bar;
	body.scroll.over_thumb = bar && t_point->y - body.frame.top >= thumb.top && t_point->y - body.frame.top < thumb.bottom;
}

auto Tray::Native::on_leave() -> void
{
	tracking_leave = false;
	add_hot        = false;
	form_hot.reset();
	point_at_body(std::nullopt);

	if (!rail_focused) {
		rail.hot.reset();
	}

	start_animation();
}

auto Tray::Native::on_press(LPARAM t_lparam) -> void
{
	const D2D1_POINT_2F point = menu_point(t_lparam);
	if (popup) return;

	press_text(point);
	if (is_selecting_text() || !shows_list() || add_hot || !contains(body.frame, point.x, point.y)) return;

	if (over_scrollbar(body, point)) {
		const D2D1_RECT_F thumb = thumb_rect(body);
		const float       y     = point.y - body.frame.top;
		const bool        held  = y >= thumb.top && y < thumb.bottom;

		body.scroll.grab = held ? y - thumb.top : (thumb.bottom - thumb.top) * 0.5f;
		SetCapture(menu_window);
		drag_thumb(y);
		return;
	}

	const float              y   = point.y - body.frame.top + body.scroll.offset;
	const std::optional<u32> row = row_at(body, y);
	if (!row || body.rows[*row].kind != RowKind::ACCOUNT) return;

	const Row& pressed = body.rows[*row];
	drag               = RowDrag{.pressed = row, .press_y = y, .grab = y - pressed.top - pressed.offset, .insert = *row};
	SetCapture(menu_window);
}

auto Tray::Native::on_right_click(LPARAM t_lparam) -> void
{
	const D2D1_POINT_2F point = menu_point(t_lparam);
	popup.reset();

	if (text_at(point)) {
		if (const std::optional<FocusedText> text = focused_text()) {
			text->editor->right_click_at(text_index_at(*text, point.x));
			open_popup(K_TEXT_MENU_ITEMS, point, std::nullopt);
		}

		return;
	}

	const std::optional<u32> row = shows_list() && contains(body.frame, point.x, point.y) ? row_at(body, point.y - body.frame.top + body.scroll.offset) : std::nullopt;

	if (!row || body.rows[*row].kind != RowKind::ACCOUNT) {
		start_animation();
		return;
	}

	const bool has_profile_page = body.rows[*row].item && menu.accounts[*body.rows[*row].item].has_profile_page;
	open_popup(has_profile_page ? std::span<const MenuItem>{K_PROFILE_ACCOUNT_MENU_ITEMS} : std::span<const MenuItem>{K_ACCOUNT_MENU_ITEMS}, point, row);
}

auto Tray::Native::drag_slots() const -> std::pair<u32, u32>
{
	return {0, static_cast<u32>(body.rows.size()) - 1};
}

auto Tray::Native::drag_row(float t_content_y) -> void
{
	if (!drag.lifted && std::abs(t_content_y - drag.press_y) < K_DRAG_THRESHOLD) return;

	if (!drag.lifted) {
		drag.lifted = true;
		raised      = body.rows[*drag.pressed].id;
		body.hot.reset();
	}

	const auto [first, last] = drag_slots();
	drag.lifted_top          = std::clamp(t_content_y - drag.grab, body.rows[first].top, body.rows[last].top);

	const float slot = std::round((drag.lifted_top - body.rows.front().top) / K_ACCOUNT_ROW_HEIGHT);
	drag.insert      = static_cast<u32>(std::clamp(slot, static_cast<float>(first), static_cast<float>(last)));
	start_animation();
}

auto Tray::Native::row_shift(u32 t_row) const -> float
{
	if (!drag.lifted || t_row == drag.pressed) return 0.0f;

	const u32 from = *drag.pressed;
	const u32 to   = drag.insert;

	if (from < t_row && t_row <= to) return -K_ACCOUNT_ROW_HEIGHT;
	if (to <= t_row && t_row < from) return K_ACCOUNT_ROW_HEIGHT;

	return 0.0f;
}

auto Tray::Native::step_rows(float t_seconds) -> bool
{
	bool moving = false;

	for (const u32 index : std::views::iota(0u, static_cast<u32>(body.rows.size()))) {
		Row&        row    = body.rows[index];
		const float target = row_shift(index);

		row.offset = animation::ease_toward(row.offset, target, K_ROW_SHIFT_EASE_RATE, t_seconds, animation::K_SETTLED_PIXELS);
		moving     = moving || row.offset != target;
	}

	const float lift_target = drag.lifted ? 1.0f : 0.0f;
	lift                    = animation::ease_toward(lift, lift_target, K_ROW_LIFT_EASE_RATE, t_seconds);
	moving                  = moving || lift != lift_target;

	if (raised && !drag.lifted && lift == 0.0f) {
		const auto row = std::ranges::find(body.rows, *raised, &Row::id);

		if (row == body.rows.end() || row->offset == 0.0f) {
			raised.reset();
		}
	}

	return moving;
}

auto Tray::Native::raised_row() const -> std::optional<RaisedRow>
{
	if (!raised) return std::nullopt;

	const auto row = std::ranges::find(body.rows, *raised, &Row::id);
	if (row == body.rows.end()) return std::nullopt;

	const float top = drag.lifted ? drag.lifted_top : row->top + row->offset;

	return RaisedRow{.id = *raised, .top = top, .lift = lift};
}

auto Tray::Native::finish_drag() -> void
{
	const RowDrag dropped = drag;
	drag                  = RowDrag{};
	ReleaseCapture();

	if (!dropped.lifted) {
		choose(body.rows[*dropped.pressed]);
		return;
	}

	const u32 from  = *dropped.pressed;
	const u32 to    = dropped.insert;
	Row&      moved = body.rows[from];
	moved.offset    = dropped.lifted_top - moved.top;

	if (to != from && moved.item) {
		const TrayAccount& account = menu.accounts[*moved.item];
		pending_event              = TrayEvent{.type = TrayEventType::MOVE_ACCOUNT, .game = account.game, .row = account.row, .to_row = to};

		const std::vector<ShownRow> before = shown_rows(body);
		const auto                  rows   = body.rows.begin();

		if (from < to) {
			std::rotate(rows + from, rows + from + 1, rows + to + 1);
		} else {
			std::rotate(rows + to, rows + from, rows + from + 1);
		}

		lay_out_body();
		slide_from(&body, before);
	}

	start_animation();
}

auto Tray::Native::on_click(LPARAM t_lparam) -> void
{
	const D2D1_POINT_2F point = menu_point(t_lparam);

	if (popup) {
		if (contains(popup->box, point.x, point.y)) {
			choose_popup_item(point);
		} else {
			close_popup();
		}

		return;
	}

	if (over_add_button(point)) {
		open_add_form();
		return;
	}

	if (const std::optional<u32> row = rail_row_at(point)) {
		const Row& clicked = rail.rows[*row];

		if (clicked.kind == RowKind::GAME) {
			choose_game(*row);
		} else if (clicked.kind == RowKind::ACTION) {
			use_tool(clicked);
		}

		return;
	}

	if (view == BodyView::FORM && contains(form_area, point.x, point.y)) {
		click_form(point);
		return;
	}

	if (over_password_submit(point)) {
		submit_password();
	}
}

auto Tray::Native::over_scrollbar(const Panel& t_panel, D2D1_POINT_2F t_point) const -> bool
{
	return t_panel.gutter > 0.0f && t_point.x >= t_panel.frame.right - K_PANEL_PADDING - t_panel.gutter;
}

auto Tray::Native::scroll_panel(Panel* t_panel, float t_delta) -> void
{
	if (t_panel->gutter <= 0.0f || t_panel->scroll.grab) return;

	t_panel->scroll.target = std::clamp(t_panel->scroll.target + t_delta, 0.0f, max_scroll(*t_panel));
	t_panel->scroll.awake  = K_SCROLL_AWAKE_SECONDS;
	start_animation();
}

auto Tray::Native::drag_thumb(float t_y) -> void
{
	const D2D1_RECT_F thumb  = thumb_rect(body);
	const float       travel = body.height - K_PANEL_PADDING * 2.0f - (thumb.bottom - thumb.top);
	const float       top    = t_y - *body.scroll.grab - K_PANEL_PADDING;

	body.scroll.offset = std::clamp(top / travel * max_scroll(body), 0.0f, max_scroll(body));
	body.scroll.target = body.scroll.offset;
	start_animation();
}

auto Tray::Native::press_update() -> void
{
	close_menu();
	pending_event = TrayEvent{.type = TrayEventType::SHOW_UPDATES};
}

auto Tray::Native::on_key(WPARAM t_key) -> void
{
	if (popup) {
		if (t_key == VK_ESCAPE) {
			close_popup();
		}

		return;
	}

	if (shows_password_field() && edit_password(t_key)) return;

	if (view == BodyView::FORM) {
		form_key(t_key);
		return;
	}

	Panel* panel = rail_focused ? &rail : &body;

	switch (t_key) {
		case VK_ESCAPE: {
			close_menu();
			break;
		}

		case VK_LEFT:
		case VK_RIGHT: {
			focus_rail(t_key == VK_LEFT);
			break;
		}

		case VK_UP:
		case VK_DOWN: {
			step_hot(panel, t_key == VK_DOWN ? 1 : -1);
			break;
		}

		case VK_RETURN:
		case VK_SPACE: {
			if (!panel->hot) break;

			const Row& row = panel->rows[*panel->hot];

			if (row.kind == RowKind::GAME) {
				choose_game(*panel->hot);
				focus_rail(false);
			} else if (row.kind == RowKind::ACTION) {
				use_tool(row);
			} else if (is_selectable(row)) {
				choose(row);
			}

			break;
		}

		default: {
			break;
		}
	}
}

auto Tray::Native::focus_rail(bool t_focused) -> void
{
	if (rail.rows.empty()) return;

	rail_focused = t_focused;
	rail.hot.reset();
	body.hot.reset();

	if (t_focused) {
		rail.hot = chosen;

		if (!rail.hot) {
			step_hot(&rail, 1);
		}
	} else if (shows_list()) {
		step_hot(&body, 1);
	}

	start_animation();
}

auto Tray::Native::step_hot(Panel* t_panel, i32 t_step) -> void
{
	const auto count = static_cast<u32>(t_panel->rows.size());
	if (count == 0) return;

	const u32 step = t_step > 0 ? 1 : count - 1;
	u32       row  = t_panel->hot ? *t_panel->hot : (t_step > 0 ? count - 1 : 0);

	for (u32 tries = 0; tries < count; tries += 1) {
		row = (row + step) % count;

		if (is_selectable(t_panel->rows[row])) {
			t_panel->hot = row;
			break;
		}
	}

	if (t_panel->hot && t_panel->gutter > 0.0f) {
		const Row&  lit         = t_panel->rows[*t_panel->hot];
		const float view_height = t_panel->height - K_PANEL_PADDING * 2.0f;
		float       target      = t_panel->scroll.target;

		target                 = std::min(target, lit.top - K_PANEL_PADDING);
		target                 = std::max(target, lit.top + lit.height - K_PANEL_PADDING - view_height);
		t_panel->scroll.target = std::clamp(target, 0.0f, max_scroll(*t_panel));
	}

	start_animation();
}

// The menu normally closes when it loses focus. If Windows didn't let it take focus when it opened, a click anywhere else closes it instead.
auto Tray::Native::watch() -> void
{
	if (GetForegroundWindow() == menu_window || body.scroll.grab || drag.pressed || is_selecting_text()) return;

	if (activated) {
		close_menu();
		return;
	}

	const bool pressed = ((GetAsyncKeyState(VK_LBUTTON) | GetAsyncKeyState(VK_RBUTTON) | GetAsyncKeyState(VK_MBUTTON)) & 0x8000) != 0;
	if (!pressed) return;

	POINT cursor;
	GetCursorPos(&cursor);

	if (WindowFromPoint(cursor) != menu_window) {
		close_menu();
	}
}

// Windows only sends timer messages while no input is waiting, so a pointer moving over the menu would hold the timer back and freeze the animations. Every change steps them by the time that has passed, whether the timer or the pointer asks.
auto Tray::Native::start_animation() -> void
{
	if (!open) return;

	if (!animating) {
		animating = true;
		last_tick = Clock::now();
		menu_resolution.refine();
		SetTimer(menu_window, K_ANIMATION_TIMER, K_ANIMATION_TICK_MS, nullptr);
	}

	animate();
}

auto Tray::Native::step_rail(float t_seconds, float t_blend) -> bool
{
	bool moving = false;

	for (const u32 index : std::views::iota(0u, static_cast<u32>(rail.rows.size()))) {
		Row&        row     = rail.rows[index];
		const float lit     = rail.hot == index ? 1.0f : 0.0f;
		const float picked  = chosen == index ? 1.0f : 0.0f;
		const bool  settled = std::abs(lit - row.hover) < K_SETTLED;

		row.hover  = settled ? lit : row.hover + (lit - row.hover) * t_blend;
		row.chosen = animation::ease_toward(row.chosen, picked, K_HOVER_EASE_RATE, t_seconds);
		moving     = moving || !settled || row.chosen != picked;
	}

	const float marked = marker_target();
	marker             = animation::ease_toward(marker, marked, K_MARKER_EASE_RATE, t_seconds, animation::K_SETTLED_PIXELS);
	moving             = moving || marker != marked;

	if (rail.hot != tip_row && rail.hot) {
		tip_wait = tip_shown > K_SETTLED ? K_TIP_DELAY_SECONDS : 0.0f;
		tip_row  = rail.hot;
	}

	tip_wait = rail.hot ? tip_wait + t_seconds : 0.0f;

	const bool  waiting = rail.hot && tip_wait < K_TIP_DELAY_SECONDS;
	const float tip     = rail.hot && !waiting ? 1.0f : 0.0f;
	tip_shown           = animation::ease_toward(tip_shown, tip, K_TIP_EASE_RATE, t_seconds);
	moving              = moving || waiting || tip_shown != tip;

	if (update == TrayUpdate::INSTALLING) {
		const float turns = update_spin + t_seconds / K_SPIN_SECONDS;
		update_spin       = turns - std::floor(turns);
		moving            = true;
	}

	return moving;
}

auto Tray::Native::step_panel(float t_seconds) -> bool
{
	if (panel_height == target_height) return false;

	panel_height = animation::ease_toward(panel_height, target_height, K_HEIGHT_EASE_RATE, t_seconds, animation::K_SETTLED_PIXELS);
	place_panels();

	return panel_height != target_height;
}

auto Tray::Native::animate() -> void
{
	const Clock::time_point now     = Clock::now();
	const float             seconds = std::min(std::chrono::duration<float>(now - last_tick).count(), K_LONGEST_FRAME_SECONDS);
	const float             blend   = 1.0f - std::exp(-K_HOVER_EASE_RATE * seconds);
	const float             adding  = add_hot ? 1.0f : 0.0f;
	bool                    moving  = false;

	last_tick = now;
	appear    = approached(appear, 1.0f, seconds / K_MENU_IN_SECONDS);
	add_hover = animation::ease_toward(add_hover, adding, K_HOVER_EASE_RATE, seconds);
	moving    = appear < 1.0f || add_hover != adding;
	moving    = step_panel(seconds) || moving;
	moving    = step_rail(seconds, blend) || moving;

	if (shows_list() && std::ranges::any_of(body.rows, &Row::looking_up)) {
		const float turns = shimmer + seconds / K_SHIMMER_SECONDS;
		shimmer           = turns - std::floor(turns);
		moving            = true;
	}

	moving = step_scroll(&body.scroll, seconds) || moving;
	moving = step_scroll(&form.regions.scroll, seconds) || moving;

	const auto ease = [&](Panel* t_panel) {
		for (const u32 i : std::views::iota(0u, static_cast<u32>(t_panel->rows.size()))) {
			Row&        row     = t_panel->rows[i];
			const float lit     = i == t_panel->hot && is_selectable(row) ? 1.0f : 0.0f;
			const bool  settled = std::abs(lit - row.hover) < K_SETTLED;

			row.hover = settled ? lit : row.hover + (lit - row.hover) * blend;
			moving    = moving || !settled;
		}
	};

	ease(&body);
	ease(&form.regions);

	moving = step_rows(seconds) || moving;
	moving = follow_caret(seconds) || moving;

	if (popup && popup->armed) {
		popup->armed_seconds -= seconds;
		moving = true;

		if (popup->armed_seconds <= 0.0f) {
			popup->armed.reset();
		}
	}

	spin_seconds += unlocking ? seconds : 0.0f;
	shake_seconds = std::max(0.0f, shake_seconds - seconds);
	moving        = moving || unlocking || shake_seconds > 0.0f;

	render_menu();

	if (!moving) {
		animating = false;
		KillTimer(menu_window, K_ANIMATION_TIMER);
		menu_resolution.restore();
	}

	schedule_caret_blink();
}

auto Tray::Native::schedule_caret_blink() -> void
{
	if (!focused_text()) {
		KillTimer(menu_window, K_CARET_TIMER);
		return;
	}

	const float since_typing = std::chrono::duration<float>(Clock::now() - caret_epoch).count();
	const float until_toggle = K_CARET_BLINK_SECONDS - std::fmod(since_typing, K_CARET_BLINK_SECONDS);

	SetTimer(menu_window, K_CARET_TIMER, static_cast<UINT>(std::ceil(until_toggle * 1000.0f)), nullptr);
}

auto Tray::Native::shows_password_field() const -> bool
{
	return open && locked && menu.can_unlock;
}

auto Tray::Native::caret_shown() const -> bool
{
	const bool typing = shows_password_field() ? !unlocking : open && view == BodyView::FORM;
	if (!typing) return false;

	const float since_typing = std::chrono::duration<float>(Clock::now() - caret_epoch).count();

	return std::fmod(since_typing, K_CARET_BLINK_SECONDS * 2.0f) < K_CARET_BLINK_SECONDS;
}

auto Tray::Native::shake_offset() const -> float
{
	if (shake_seconds <= 0.0f) return 0.0f;

	const float remaining = shake_seconds / K_SHAKE_SECONDS;

	return std::sin((1.0f - remaining) * K_SHAKE_TURNS * 2.0f * std::numbers::pi_v<float>) * K_SHAKE_DISTANCE * remaining;
}

auto Tray::Native::over_password_submit(D2D1_POINT_2F t_point) const -> bool
{
	const std::optional<D2D1_RECT_F> row = password_row_box();

	return row && contains(password_submit_rect(password_field_rect(*row)), t_point.x - body.frame.left, t_point.y - body.frame.top);
}

auto Tray::Native::edit_password(WPARAM t_key) -> bool
{
	if (unlocking) return true;

	if (t_key == VK_RETURN) {
		submit_password();
		return true;
	}

	if (t_key == VK_ESCAPE) return false;

	edited_text(password_field.press_key(win32::key_from_virtual_key(t_key), os::modifiers()));
	return true;
}

auto Tray::Native::on_char(wchar_t t_character) -> void
{
	if (!popup) {
		type_text(t_character);
	}
}

auto Tray::Native::clear_password() -> void
{
	password_field.set_value({});
	password_field.m_masked = true;
	password_field.set_max_length(K_TRAY_PASSWORD_LENGTH);
	password_scroll = 0.0f;
}

auto Tray::Native::submit_password() -> void
{
	if (unlocking || password_field.value().empty()) return;

	unlocking      = true;
	wrong_password = false;
	spin_seconds   = 0.0f;
	pending_event  = TrayEvent{.type = TrayEventType::UNLOCK};
	start_animation();
}

auto Tray::Native::add_icon() -> bool
{
	if (icon_added) return true;

	NOTIFYICONDATAW data{
		.cbSize           = sizeof(NOTIFYICONDATAW),
		.hWnd             = window,
		.uID              = K_TRAY_ICON_ID,
		.uFlags           = NIF_ICON | NIF_MESSAGE | NIF_TIP,
		.uCallbackMessage = K_TRAY_CALLBACK_MESSAGE,
		.hIcon            = shown_icon(),
	};
	fill_tooltip(data.szTip);

	add_attempts += 1;

	if (Shell_NotifyIconW(NIM_ADD, &data)) {
		icon_added = true;
		KillTimer(window, K_ADD_ICON_RETRY_TIMER);
		debug_log::write(K_LOG_CATEGORY, "tray icon added on attempt %u", add_attempts);
		return true;
	}

	debug_log::write(K_LOG_CATEGORY, "Shell_NotifyIcon(NIM_ADD) failed on attempt %u, err=%lu", add_attempts, GetLastError());

	if (add_attempts < K_MAX_ADD_ICON_ATTEMPTS) {
		SetTimer(window, K_ADD_ICON_RETRY_TIMER, K_ADD_ICON_RETRY_INTERVAL_MS, nullptr);
	} else {
		KillTimer(window, K_ADD_ICON_RETRY_TIMER);
		debug_log::write(K_LOG_CATEGORY, "giving up on the tray icon after %u attempts", add_attempts);
	}

	return false;
}

auto Tray::Native::remove_icon() -> void
{
	if (!icon_added) return;

	NOTIFYICONDATAW data{.cbSize = sizeof(NOTIFYICONDATAW), .hWnd = window, .uID = K_TRAY_ICON_ID};
	Shell_NotifyIconW(NIM_DELETE, &data);
	icon_added = false;
}

auto Tray::Native::handle_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT
{
	if (t_message == taskbar_created_message()) {
		debug_log::write(K_LOG_CATEGORY, "Explorer restarted - re-adding the tray icon");
		icon_added   = false;
		add_attempts = 0;
		add_icon();
		return 0;
	}

	switch (t_message) {
		case K_TRAY_CALLBACK_MESSAGE: {
			if (LOWORD(t_lparam) == WM_LBUTTONUP) {
				close_menu();
				pending_event = TrayEvent{.type = TrayEventType::SHOW_WINDOW};
			} else if (LOWORD(t_lparam) == WM_RBUTTONUP || LOWORD(t_lparam) == WM_CONTEXTMENU) {
				POINT cursor;
				GetCursorPos(&cursor);
				show_menu_at(cursor);
			}

			return 0;
		}

		case WM_TIMER: {
			if (t_wparam == K_ADD_ICON_RETRY_TIMER) {
				add_icon();
			}

			return 0;
		}

		default: {
			break;
		}
	}

	return DefWindowProcW(window, t_message, t_wparam, t_lparam);
}

auto Tray::Native::handle_menu_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT
{
	switch (t_message) {
		case WM_ACTIVATE: {
			if (LOWORD(t_wparam) != WA_INACTIVE) {
				activated = true;
			} else {
				close_menu();
			}

			break;
		}

		case WM_MOUSEMOVE: {
			on_pointer(t_lparam);
			return 0;
		}

		case WM_MOUSELEAVE: {
			on_leave();
			return 0;
		}

		case WM_LBUTTONDOWN: {
			on_press(t_lparam);
			return 0;
		}

		case WM_LBUTTONUP: {
			if (body.scroll.grab) {
				ReleaseCapture();
			} else if (drag.pressed) {
				finish_drag();
			} else if (is_selecting_text()) {
				finish_text_selection();
			} else {
				on_click(t_lparam);
			}

			return 0;
		}

		case WM_RBUTTONUP: {
			on_right_click(t_lparam);
			return 0;
		}

		case WM_CAPTURECHANGED: {
			body.scroll.grab.reset();
			drag = RowDrag{};
			password_field.release();
			form.fields[form.focus].release();
			start_animation();
			return 0;
		}

		case WM_MOUSEWHEEL: {
			const float notches = static_cast<float>(GET_WHEEL_DELTA_WPARAM(t_wparam)) / static_cast<float>(WHEEL_DELTA);

			const float delta = -notches * K_PIXELS_PER_NOTCH;

			if (form.regions_open) {
				scroll_panel(&form.regions, delta);
			} else if (shows_list() && contains(body.frame, cursor_point().x, cursor_point().y)) {
				scroll_panel(&body, delta);
			}

			return 0;
		}

		case WM_SETCURSOR: {
			SetCursor(LoadCursorW(nullptr, menu_cursor()));
			return TRUE;
		}

		case WM_KEYDOWN: {
			on_key(t_wparam);
			return 0;
		}

		case WM_CHAR: {
			on_char(static_cast<wchar_t>(t_wparam));
			return 0;
		}

		case WM_TIMER: {
			if (t_wparam == K_ANIMATION_TIMER) {
				animate();
			} else if (t_wparam == K_CARET_TIMER) {
				render_menu();
				schedule_caret_blink();
			} else if (t_wparam == K_WATCH_TIMER) {
				watch();
			}

			return 0;
		}

		default: {
			break;
		}
	}

	return DefWindowProcW(menu_window, t_message, t_wparam, t_lparam);
}

auto Tray::Native::ensure_toast() -> bool
{
	if (toast.window != nullptr) return true;
	if (!ensure_popup()) return false;

	// The toast never takes focus, which would pull the game or the Riot Client out of the front.
	toast.window = popup_window(WS_EX_NOACTIVATE);
	if (toast.window == nullptr) {
		debug_log::write(K_LOG_CATEGORY, "failed to create the login toast, err=%lu", GetLastError());
		return false;
	}

	return true;
}

auto Tray::Native::show_login(const TrayLogin& t_login) -> void
{
	if (!ensure_toast()) return;

	const bool starting     = !toast.active;
	const bool has_finished = t_login.state != TrayLoginState::RUNNING;
	const bool just_ended   = has_finished && (starting || t_login.state != toast.login.state);

	if (starting) {
		begin_toast();
	}

	const TrayStanding& shown = toast.login.standing;

	if (starting || t_login.game != toast.login.game) {
		toast.game_avatar.Reset();
	}

	if (starting || t_login.game != toast.login.game || t_login.banner_focus_y != toast.login.banner_focus_y) {
		toast.banner.Reset();
	}

	if (starting || t_login.standing.icon != shown.icon) {
		toast.avatar.Reset();
	}

	std::wstring name     = win32::to_wide(t_login.name);
	std::wstring tag      = win32::to_wide(t_login.tag);
	std::wstring status   = login_status(t_login);
	std::wstring message  = win32::to_wide(t_login.message);
	const bool   new_text = name != toast.name || tag != toast.tag || message != toast.message;

	toast.login                = t_login;
	toast.name                 = std::move(name);
	toast.tag                  = std::move(tag);
	toast.status               = std::move(status);
	toast.message              = std::move(message);
	toast.updated_at           = Clock::now();
	toast.seconds_since_update = 0.0f;
	toast.leaving              = false;

	if (starting || new_text) {
		measure_toast_text();
	}

	if (just_ended) {
		toast.linger = offers_retry(toast) || !toast.message.empty() ? K_TOAST_ERROR_SECONDS : K_TOAST_SUCCESS_SECONDS;
	}

	if (starting) {
		toast.details  = has_finished && !toast.message.empty() ? 1.0f : 0.0f;
		toast.finished = has_finished ? 1.0f : 0.0f;

		render_toast();
		ShowWindow(toast.window, SW_SHOWNOACTIVATE);
		raise_toast();
		SetTimer(toast.window, K_TOAST_TIMER, K_TOAST_TICK_MS, nullptr);
	}
}

auto Tray::Native::begin_toast() -> void
{
	const HMONITOR monitor = MonitorFromPoint(POINT{0, 0}, MONITOR_DEFAULTTOPRIMARY);
	MONITORINFO    info{.cbSize = sizeof(MONITORINFO)};
	GetMonitorInfoW(monitor, &info);

	toast.scale     = monitor_scale(monitor);
	toast.work      = info.rcWork;
	toast.appear    = 0.0f;
	toast.sheen     = 0.0f;
	toast.filled    = 0.0f;
	toast.hovered   = false;
	toast.hot       = std::nullopt;
	toast.hover     = {};
	toast.active    = true;
	toast.last_tick = Clock::now();
}

auto Tray::Native::measure_toast_text() -> void
{
	const std::wstring open_label = std::wstring{L"Open "} + win32::K_APP_NAME_WIDE;
	ToastMeasures&     measures   = toast.measures;

	measures.name           = text_width(writer.Get(), formats.toast_title.Get(), toast.name);
	measures.retry          = text_width(writer.Get(), formats.button.Get(), K_RETRY_LABEL) + K_TOAST_BUTTON_PADDING * 2.0f;
	measures.open           = text_width(writer.Get(), formats.button.Get(), open_label) + K_TOAST_BUTTON_PADDING * 2.0f;
	measures.message_height = toast.message.empty() ? 0.0f : std::min(text_height(writer.Get(), formats.message.Get(), toast.message, toast_message_room()), K_TOAST_MESSAGE_MAX);
}

auto Tray::Native::raise_toast() -> void
{
	SetWindowPos(toast.window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
	toast.seconds_since_raised = 0.0f;
}

auto Tray::Native::hide_login() -> void
{
	if (toast.active) {
		toast.leaving = true;
	}
}

auto Tray::Native::toast_size() const -> SIZE
{
	const float width  = K_TOAST_WIDTH + K_SHADOW_MARGIN * 2.0f;
	const float height = K_TOAST_SUMMARY_HEIGHT + toast_details_height(toast) + K_SHADOW_MARGIN * 2.0f;

	return SIZE{static_cast<LONG>(std::ceil(width * toast.scale)), static_cast<LONG>(std::ceil(height * toast.scale))};
}

auto Tray::Native::toast_hit(LPARAM t_lparam) const -> std::optional<ToastHit>
{
	const float       x     = static_cast<float>(static_cast<short>(LOWORD(t_lparam))) / toast.scale;
	const float       y     = static_cast<float>(static_cast<short>(HIWORD(t_lparam))) / toast.scale;
	const float       width = static_cast<float>(toast.canvas.size.cx) / toast.scale;
	const D2D1_RECT_F shape = toast_shape(toast, width, static_cast<float>(toast.canvas.size.cy) / toast.scale);

	if (!contains(shape, x, y)) return std::nullopt;
	if (!offers_retry(toast)) return ToastHit::BODY;
	if (toast.details < 1.0f) return std::nullopt;

	const ToastButtons buttons = toast_buttons(toast, shape);
	if (contains(buttons.retry, x, y)) return ToastHit::RETRY;
	if (contains(buttons.open, x, y)) return ToastHit::OPEN;

	return std::nullopt;
}

auto Tray::Native::render_toast() -> void
{
	const SIZE size = toast_size();
	if (!prepare_canvas(&toast.canvas, factory.Get(), size, toast.scale)) return;

	ID2D1DCRenderTarget* target = toast.canvas.target.Get();

	load_toast_images(target);

	const float shown = eased_out(toast.appear);
	const auto  inset = static_cast<LONG>(std::lround((K_SHADOW_MARGIN - K_TOAST_MARGIN) * toast.scale));
	const auto  slide = static_cast<LONG>(std::lround((1.0f - shown) * K_TOAST_SLIDE * toast.scale));
	const POINT origin{toast.work.right + inset - size.cx, toast.work.bottom + inset - size.cy + slide};

	target->BeginDraw();
	paint_toast(target, painter(toast.scale), toast);

	if (target->EndDraw() == D2DERR_RECREATE_TARGET) {
		toast.canvas.target.Reset();
		toast.banner.Reset();
		toast.game_avatar.Reset();
		toast.avatar.Reset();
		return;
	}

	present_canvas(toast.canvas, toast.window, origin, shown);
}

auto Tray::Native::load_toast_images(ID2D1RenderTarget* t_target) -> void
{
	const TrayStanding& standing = toast.login.standing;
	const bool          has_game = toast.login.game < K_TRAY_MAX_GAMES;

	if (!toast.banner && has_game) {
		toast.banner = make_banner_bitmaps(t_target, banner_sources[toast.login.game], D2D1::SizeF(K_TOAST_WIDTH, K_TOAST_ART_HEIGHT), toast.login.banner_focus_y, toast.scale).sharp;
	}

	if (!toast.game_avatar && has_game) {
		toast.game_avatar = make_bitmap(t_target, game_icon_sources[toast.login.game], K_TOAST_AVATAR_SIZE, K_TOAST_GAME_AVATAR_RADIUS, toast.scale);
	}

	if (!toast.avatar && standing.show_profile) {
		if (const auto source = avatar_sources.find(standing.icon); source != avatar_sources.end()) {
			toast.avatar = make_bitmap(t_target, source->second, K_TOAST_AVATAR_SIZE, K_TOAST_AVATAR_SIZE * 0.5f, toast.scale);
		}
	}
}

auto Tray::Native::step_toast() -> void
{
	const Clock::time_point now           = Clock::now();
	const float             seconds       = std::min(std::chrono::duration<float>(now - toast.last_tick).count(), 0.05f);
	const bool              has_finished  = !is_running(toast);
	const bool              shows_details = has_finished && !toast.message.empty();
	const float             hover         = 1.0f - std::exp(-K_HOVER_EASE_RATE * seconds);
	const float             turns         = toast.sheen + seconds / K_TOAST_SHEEN_SECONDS;

	toast.last_tick            = now;
	toast.sheen                = turns - std::floor(turns);
	toast.seconds_since_update = std::chrono::duration<float>(now - toast.updated_at).count();
	toast.filled               = animation::ease_toward(toast.filled, fill_target(toast), K_TOAST_FILL_EASE_RATE, seconds);
	toast.seconds_since_raised += seconds;

	if (toast.seconds_since_raised >= K_TOAST_RAISE_SECONDS) {
		raise_toast();
	}

	if (has_finished && !toast.hovered && !toast.leaving) {
		toast.linger -= seconds;

		if (toast.linger <= 0.0f) {
			toast.leaving = true;
		}
	}

	toast.appear   = approached(toast.appear, toast.leaving ? 0.0f : 1.0f, seconds / K_TOAST_IN_SECONDS);
	toast.details  = approached(toast.details, shows_details ? 1.0f : 0.0f, seconds / K_TOAST_GROW_SECONDS);
	toast.finished = approached(toast.finished, has_finished ? 1.0f : 0.0f, seconds / K_TOAST_DONE_SECONDS);

	for (const ToastHit hit : each<ToastHit>()) {
		toast.hover[hit] += ((toast.hot == hit ? 1.0f : 0.0f) - toast.hover[hit]) * hover;
	}

	if (toast.leaving && toast.appear <= 0.0f) {
		toast.active = false;
		KillTimer(toast.window, K_TOAST_TIMER);
		ShowWindow(toast.window, SW_HIDE);
		return;
	}

	render_toast();
}

auto Tray::Native::handle_toast_message(UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT
{
	switch (t_message) {
		case WM_MOUSEACTIVATE: {
			return MA_NOACTIVATE;
		}

		case WM_MOUSEMOVE: {
			if (!toast.tracking_leave) {
				TRACKMOUSEEVENT track{.cbSize = sizeof(TRACKMOUSEEVENT), .dwFlags = TME_LEAVE, .hwndTrack = toast.window};
				toast.tracking_leave = TrackMouseEvent(&track) != FALSE;
			}

			const float x     = static_cast<float>(static_cast<short>(LOWORD(t_lparam))) / toast.scale;
			const float y     = static_cast<float>(static_cast<short>(HIWORD(t_lparam))) / toast.scale;
			const float width = static_cast<float>(toast.canvas.size.cx) / toast.scale;

			toast.hot     = toast_hit(t_lparam);
			toast.hovered = contains(toast_shape(toast, width, static_cast<float>(toast.canvas.size.cy) / toast.scale), x, y);
			set_hand_cursor(toast.hot.has_value());
			return 0;
		}

		case WM_MOUSELEAVE: {
			toast.tracking_leave = false;
			toast.hovered        = false;
			toast.hot            = std::nullopt;
			return 0;
		}

		case WM_SETCURSOR: {
			set_hand_cursor(toast.hot.has_value());
			return TRUE;
		}

		case WM_LBUTTONUP: {
			const std::optional<ToastHit> hit = toast_hit(t_lparam);

			if (hit == ToastHit::RETRY) {
				pending_event = TrayEvent{.type = TrayEventType::RETRY_LOGIN};
				toast.linger  = K_TOAST_ERROR_SECONDS;
			} else if (hit == ToastHit::OPEN || hit == ToastHit::BODY) {
				pending_event = TrayEvent{.type = TrayEventType::SHOW_WINDOW};
				toast.leaving = true;
			}

			return 0;
		}

		case WM_TIMER: {
			if (t_wparam == K_TOAST_TIMER) {
				step_toast();
			}

			return 0;
		}

		default: {
			break;
		}
	}

	return DefWindowProcW(toast.window, t_message, t_wparam, t_lparam);
}

auto CALLBACK Tray::Native::window_proc(HWND t_window, UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT
{
	if (t_message == WM_NCCREATE) {
		const auto* create = reinterpret_cast<const CREATESTRUCTW*>(t_lparam);
		SetWindowLongPtrW(t_window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(create->lpCreateParams));
	}

	auto* native = reinterpret_cast<Native*>(GetWindowLongPtrW(t_window, GWLP_USERDATA));
	if (native == nullptr) return DefWindowProcW(t_window, t_message, t_wparam, t_lparam);

	native->window = t_window;

	return native->handle_message(t_message, t_wparam, t_lparam);
}

auto CALLBACK Tray::Native::popup_proc(HWND t_window, UINT t_message, WPARAM t_wparam, LPARAM t_lparam) -> LRESULT
{
	if (t_message == WM_NCCREATE) {
		const auto* create = reinterpret_cast<const CREATESTRUCTW*>(t_lparam);
		SetWindowLongPtrW(t_window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(create->lpCreateParams));
	}

	auto* native = reinterpret_cast<Native*>(GetWindowLongPtrW(t_window, GWLP_USERDATA));
	if (native == nullptr) return DefWindowProcW(t_window, t_message, t_wparam, t_lparam);

	if (t_window == native->menu_window) return native->handle_menu_message(t_message, t_wparam, t_lparam);
	if (t_window == native->toast.window) return native->handle_toast_message(t_message, t_wparam, t_lparam);

	return DefWindowProcW(t_window, t_message, t_wparam, t_lparam);
}

}
