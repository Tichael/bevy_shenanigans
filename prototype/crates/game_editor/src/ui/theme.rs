use bevy::prelude::*;

/// Centralized UI theme colors, borders, and dimensions for the Bevy Editor.
#[allow(dead_code)]
pub struct EditorTheme;

#[allow(dead_code)]
impl EditorTheme {
    // Background Surfaces
    pub const BG_ROOT: Color = Color::srgb(0.09, 0.10, 0.12);       // #17191f
    pub const BG_PANEL: Color = Color::srgb(0.11, 0.12, 0.15);      // #1c1f26
    pub const BG_PANEL_HEADER: Color = Color::srgb(0.13, 0.15, 0.18);// #21262e
    pub const BG_HEADER_BAR: Color = Color::srgb(0.08, 0.09, 0.11); // #14171c
    pub const BG_STATUS_BAR: Color = Color::srgb(0.07, 0.08, 0.10); // #12141a
    pub const BG_BUTTON: Color = Color::srgb(0.16, 0.18, 0.22);     // #292e38
    pub const BG_BUTTON_HOVER: Color = Color::srgb(0.22, 0.25, 0.31);// #38404f
    pub const BG_BUTTON_ACTIVE: Color = Color::srgb(0.14, 0.35, 0.65);// Accent Blue

    // Borders & Dividers
    pub const BORDER_COLOR: Color = Color::srgb(0.18, 0.20, 0.25);  // #2e3340
    pub const BORDER_ACCENT: Color = Color::srgb(0.25, 0.50, 0.85); // Active selection border
    pub const BORDER_ACTIVE: Color = Color::srgb(0.35, 0.65, 0.95);

    // Text Colors
    pub const TEXT_PRIMARY: Color = Color::srgb(0.92, 0.93, 0.95);  // Off-white
    pub const TEXT_SECONDARY: Color = Color::srgb(0.60, 0.64, 0.70);// Muted gray
    pub const TEXT_ACCENT: Color = Color::srgb(0.35, 0.70, 1.00);   // Electric Blue
    pub const TEXT_SUCCESS: Color = Color::srgb(0.35, 0.85, 0.45);  // Emerald Green
    pub const TEXT_WARNING: Color = Color::srgb(0.95, 0.75, 0.25);  // Gold
    pub const TEXT_DANGER: Color = Color::srgb(0.95, 0.35, 0.35);   // Coral Red
    pub const TEXT_ERROR: Color = Color::srgb(0.95, 0.35, 0.35);    // Red

    // VCS Lock Status Indicators
    pub const VCS_LOCKED_YOU: Color = Color::srgb(0.25, 0.85, 0.45);   // 🟢 Checked out by you
    pub const VCS_LOCKED_OTHER: Color = Color::srgb(0.95, 0.35, 0.35); // 🔴 Locked by other
    pub const VCS_HIJACKED: Color = Color::srgb(0.95, 0.80, 0.25);     // 🟡 Hijacked
    pub const VCS_OUTDATED: Color = Color::srgb(1.00, 0.60, 0.20);     // ⚠️ Outdated
    pub const VCS_UNLOCKED: Color = Color::srgb(0.55, 0.60, 0.68);     // ⚪ Unlocked

    // Dimensions
    pub const HEADER_HEIGHT: f32 = 38.0;
    pub const STATUS_HEIGHT: f32 = 26.0;
    pub const LEFT_PANEL_WIDTH: f32 = 280.0;
    pub const RIGHT_PANEL_WIDTH: f32 = 320.0;
    pub const ASSET_BROWSER_HEIGHT: f32 = 210.0;
    pub const BORDER_WIDTH: f32 = 1.0;
    pub const BORDER_RADIUS: f32 = 4.0;

}
