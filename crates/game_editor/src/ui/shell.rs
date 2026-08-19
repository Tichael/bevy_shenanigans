use bevy::gizmos::prelude::*;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use game_core::ThirdPersonCamera;

use crate::commands::{CommandQueue, UndoRedoHistory};
use crate::pie::{EditorSimulationMode, StepSimulationRequest};
use crate::selection::gizmo::GizmoCoordinateSpace;
use crate::selection::SelectedEntity;
use crate::tools::{EditorSnappingSettings, PendingPrimitiveSpawns, SpawnPrimitiveEvent};
use crate::ui::hierarchy::HierarchyListContainer;
use crate::ui::inspector::InspectorDetailsContainer;
use crate::ui::theme::EditorTheme;
use crate::viewport::{EditorCameraMode, EditorFlyCamera, EditorViewportCamera, EditorViewportDisplay, EditorViewportImage, EditorViewportPanel};

/// Marker component for live status bar text.
#[derive(Component)]
pub struct StatusBarText;

/// Marker component for live viewport resolution text in status bar.
#[derive(Component)]
pub struct ViewportResolutionText;

/// Marker component for viewport HUD text.
#[derive(Component)]
pub struct ViewportHudText;

/// Marker component for mode status badge text in top right.
#[derive(Component)]
pub struct ModeBadgeText;

/// Marker component for mode status badge container node in top right.
#[derive(Component)]
pub struct ModeBadgeContainer;

/// Component tagging quick toolbar action buttons.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarButton {
    Undo,
    Redo,
    Play,
    Pause,
    Step,
    Translate,
    Rotate,
    Scale,
    CoordSpace,
    GridSnap,
    CamMode,
}

/// Component tagging quick palette action buttons.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteButton {
    Spawn(SpawnPrimitiveEvent),
    SnapSurface,
}

type ToolbarInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static ToolbarButton),
    (Changed<Interaction>, With<Button>),
>;

type PaletteInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static PaletteButton),
    (Changed<Interaction>, With<Button>),
>;

pub struct ShellPlugin;

impl Plugin for ShellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_editor_ui)
            .add_systems(
                Update,
                (
                    update_status_bar,
                    update_viewport_hud,
                    update_toolbar_buttons,
                    update_mode_badge,
                    handle_toolbar_clicks,
                    handle_palette_clicks,
                    handle_ui_scroll,
                ),
            );
    }
}

fn setup_editor_ui(mut commands: Commands, viewport_image: Res<EditorViewportImage>) {
    // 2D UI Camera (renders over the main window)
    commands.spawn((
        Camera2d,
        Camera {
            order: 10,
            ..default()
        },
    ));

    // Root UI Layout (Full screen flex-column)
    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                ..default()
            },
            BackgroundColor(EditorTheme::BG_ROOT),
        ))
        .with_children(|root| {
            // 1. TOP HEADER & TOOLBAR
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(EditorTheme::HEADER_HEIGHT),
                    border: UiRect::bottom(Val::Px(EditorTheme::BORDER_WIDTH)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(4.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(EditorTheme::BG_HEADER_BAR),
                BorderColor::all(EditorTheme::BORDER_COLOR),
            ))
            .with_children(|header| {
                // Left: Logo & Project Name
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(10.0),
                        ..default()
                    })
                    .with_children(|logo_box| {
                        logo_box.spawn((
                            Text::new("[BEVY EDITOR]"),
                            TextFont {
                                font_size: FontSize::Px(13.0),
                                ..default()
                            },
                            TextColor(EditorTheme::TEXT_ACCENT),
                        ));
                        logo_box.spawn((
                            Text::new("|  3D Sandbox Level"),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(EditorTheme::TEXT_SECONDARY),
                        ));
                    });

                // Center: Quick Toolbar Buttons (Undo/Redo, PIE Simulation & Gizmos)
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(5.0),
                        ..default()
                    })
                    .with_children(|toolbar| {
                        // Undo / Redo
                        spawn_tool_badge(toolbar, ToolbarButton::Undo, "↶ Undo", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Redo, "↷ Redo", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);

                        // Separator
                        toolbar.spawn((
                            Node {
                                width: Val::Px(1.0),
                                height: Val::Px(16.0),
                                margin: UiRect::axes(Val::Px(3.0), Val::Px(0.0)),
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BORDER_COLOR),
                        ));

                        // PIE Controls
                        spawn_tool_badge(toolbar, ToolbarButton::Play, "[F5] Play", Color::srgba(0.18, 0.55, 0.28, 0.8), EditorTheme::TEXT_PRIMARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Pause, "[F6] Pause", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Step, "[F7] Step", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);

                        // Separator
                        toolbar.spawn((
                            Node {
                                width: Val::Px(1.0),
                                height: Val::Px(16.0),
                                margin: UiRect::axes(Val::Px(3.0), Val::Px(0.0)),
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BORDER_COLOR),
                        ));

                        // Transform Tools
                        spawn_tool_badge(toolbar, ToolbarButton::Translate, "[W] Translate", EditorTheme::BG_BUTTON_ACTIVE, EditorTheme::TEXT_PRIMARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Rotate, "[E] Rotate", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Scale, "[R] Scale", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::CoordSpace, "[Q] World", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::GridSnap, "Snap: Off", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::CamMode, "[F8] Lock", EditorTheme::BG_BUTTON, EditorTheme::TEXT_WARNING);
                    });

                // Right: Mode Status Indicator Badge
                header
                    .spawn((
                        Node {
                            border: UiRect::all(Val::Px(1.0)),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.2, 0.6, 0.3, 0.25)),
                        BorderColor::all(EditorTheme::TEXT_SUCCESS),
                        ModeBadgeContainer,
                    ))
                    .with_children(|badge| {
                        badge.spawn((
                            Text::new("[EDIT MODE]"),
                            TextFont {
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(EditorTheme::TEXT_SUCCESS),
                            ModeBadgeText,
                        ));
                    });
            });

            // 2. MAIN CENTER WORK AREA (Split 3-Column Dock Layout)
            root.spawn(Node {
                width: Val::Percent(100.0),
                flex_grow: 1.0,
                flex_direction: FlexDirection::Row,
                min_width: Val::Px(0.0),
                min_height: Val::Px(0.0),
                ..default()
            })
            .with_children(|work_area| {
                // --- LEFT DOCK: SCENE HIERARCHY & GREYBOX PALETTE ---
                work_area
                    .spawn((
                        Node {
                            width: Val::Px(EditorTheme::LEFT_PANEL_WIDTH),
                            height: Val::Percent(100.0),
                            border: UiRect::right(Val::Px(EditorTheme::BORDER_WIDTH)),
                            flex_direction: FlexDirection::Column,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(EditorTheme::BG_PANEL),
                        BorderColor::all(EditorTheme::BORDER_COLOR),
                    ))
                    .with_children(|left_dock| {
                        // Section 1 Header: Scene Hierarchy
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(28.0),
                                border: UiRect::bottom(Val::Px(EditorTheme::BORDER_WIDTH)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                            BorderColor::all(EditorTheme::BORDER_COLOR),
                        )).with_children(|panel_hdr| {
                            panel_hdr.spawn((
                                Text::new("SCENE HIERARCHY"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_PRIMARY),
                            ));
                        });

                        // Hierarchy list container (Scrollable with mouse wheel)
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::all(Val::Px(6.0)),
                                row_gap: Val::Px(2.0),
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                            HierarchyListContainer,
                            RelativeCursorPosition::default(),
                        ));

                        // Section 2 Header: Greybox Primitive Palette
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(28.0),
                                border: UiRect::axes(Val::Px(0.0), Val::Px(EditorTheme::BORDER_WIDTH)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                            BorderColor::all(EditorTheme::BORDER_COLOR),
                        )).with_children(|panel_hdr| {
                            panel_hdr.spawn((
                                Text::new("GREYBOX PRIMITIVES & VOLUMES"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_PRIMARY),
                            ));
                        });

                        // Greybox Palette Grid Container
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::all(Val::Px(8.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(6.0),
                                flex_shrink: 0.0,
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BG_PANEL),
                        )).with_children(|palette_dock| {
                            // Row 1: Box & Sphere
                            palette_dock.spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                ..default()
                            }).with_children(|row| {
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::Cuboid), "+ Box", EditorTheme::TEXT_PRIMARY);
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::Sphere), "+ Sphere", EditorTheme::TEXT_PRIMARY);
                            });

                            // Row 2: Cylinder & Capsule
                            palette_dock.spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                ..default()
                            }).with_children(|row| {
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::Cylinder), "+ Cylinder", EditorTheme::TEXT_PRIMARY);
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::Capsule), "+ Capsule", EditorTheme::TEXT_PRIMARY);
                            });

                            // Row 3: Floor Plane & Trigger Zone
                            palette_dock.spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                ..default()
                            }).with_children(|row| {
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::Plane), "+ Floor", EditorTheme::TEXT_PRIMARY);
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::TriggerZone), "+ Trigger", Color::srgb(1.0, 0.8, 0.2));
                            });

                            // Row 4: Audio Zone & Kill Plane
                            palette_dock.spawn(Node {
                                width: Val::Percent(100.0),
                                flex_direction: FlexDirection::Row,
                                column_gap: Val::Px(6.0),
                                ..default()
                            }).with_children(|row| {
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::AudioZone), "+ Audio", Color::srgb(0.3, 0.8, 1.0));
                                spawn_palette_btn(row, PaletteButton::Spawn(SpawnPrimitiveEvent::KillPlane), "+ Kill Plane", Color::srgb(1.0, 0.35, 0.35));
                            });

                            // Row 5: Quick Surface Snap
                            spawn_palette_btn(palette_dock, PaletteButton::SnapSurface, "Drop to Floor [End]", EditorTheme::TEXT_ACCENT);
                        });
                    });

                // --- CENTER DOCK: 3D VIEWPORT CONTAINER ---
                work_area
                    .spawn((
                        Node {
                            flex_grow: 1.0,
                            flex_shrink: 1.0,
                            min_width: Val::Px(0.0),
                            min_height: Val::Px(0.0),
                            height: Val::Percent(100.0),
                            position_type: PositionType::Relative,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::BLACK),
                        EditorViewportPanel,
                        RelativeCursorPosition::default(),
                    ))
                    .with_children(|viewport_panel| {
                        // Embedded Offscreen 3D RTT Texture
                        viewport_panel.spawn((
                            ImageNode::new(viewport_image.handle.clone()),
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(0.0),
                                left: Val::Px(0.0),
                                right: Val::Px(0.0),
                                bottom: Val::Px(0.0),
                                width: Val::Percent(100.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            EditorViewportDisplay,
                        ));

                        // Viewport Top Overlay HUD
                        viewport_panel.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(10.0),
                                left: Val::Px(12.0),
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                flex_direction: FlexDirection::Column,
                                row_gap: Val::Px(2.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.08, 0.09, 0.11, 0.85)),
                            BorderColor::all(EditorTheme::BORDER_COLOR),
                        )).with_children(|hud| {
                            hud.spawn((
                                Text::new("3D Viewport  |  Flycam: Hold RMB + WASD  |  Gizmo: Translate [W]"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_PRIMARY),
                                ViewportHudText,
                            ));
                        });
                    });

                // --- RIGHT DOCK: PROPERTY INSPECTOR ---
                work_area
                    .spawn((
                        Node {
                            width: Val::Px(EditorTheme::RIGHT_PANEL_WIDTH),
                            height: Val::Percent(100.0),
                            border: UiRect::left(Val::Px(EditorTheme::BORDER_WIDTH)),
                            flex_direction: FlexDirection::Column,
                            flex_shrink: 0.0,
                            ..default()
                        },
                        BackgroundColor(EditorTheme::BG_PANEL),
                        BorderColor::all(EditorTheme::BORDER_COLOR),
                    ))
                    .with_children(|right_dock| {
                        // Header
                        right_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(28.0),
                                border: UiRect::bottom(Val::Px(EditorTheme::BORDER_WIDTH)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                            BorderColor::all(EditorTheme::BORDER_COLOR),
                        )).with_children(|panel_hdr| {
                            panel_hdr.spawn((
                                Text::new("PROPERTY INSPECTOR"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_PRIMARY),
                            ));
                        });

                        // Inspector details container (Scrollable with mouse wheel)
                        right_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::all(Val::Px(10.0)),
                                row_gap: Val::Px(8.0),
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                            InspectorDetailsContainer,
                            RelativeCursorPosition::default(),
                        ));
                    });
            });

            // 3. BOTTOM STATUS BAR
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(EditorTheme::STATUS_HEIGHT),
                    border: UiRect::top(Val::Px(EditorTheme::BORDER_WIDTH)),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(2.0)),
                    flex_shrink: 0.0,
                    ..default()
                },
                BackgroundColor(EditorTheme::BG_STATUS_BAR),
                BorderColor::all(EditorTheme::BORDER_COLOR),
            ))
            .with_children(|status_bar| {
                status_bar.spawn((
                    Text::new("[READY] Layer 0: Game Geometry  |  Layer 1: Wireframes & Gizmos  |  Ctrl+Z: Undo"),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_SECONDARY),
                    StatusBarText,
                ));

                status_bar.spawn((
                    Text::new("1280 × 720 (1:1 RTT)"),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_SECONDARY),
                    ViewportResolutionText,
                ));
            });
        });
}

fn spawn_tool_badge(parent: &mut ChildSpawnerCommands, button_type: ToolbarButton, text: &str, bg: Color, fg: Color) {
    parent
        .spawn((
            Node {
                border_radius: BorderRadius::all(Val::Px(3.0)),
                padding: UiRect::axes(Val::Px(7.0), Val::Px(3.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            Button,
            button_type,
        ))
        .with_children(|badge| {
            badge.spawn((
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(fg),
            ));
        });
}

fn spawn_palette_btn(parent: &mut ChildSpawnerCommands, action: PaletteButton, text: &str, fg: Color) {
    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                height: Val::Px(24.0),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(EditorTheme::BG_BUTTON),
            Button,
            action,
        ))
        .with_children(|btn| {
            btn.spawn((
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(fg),
            ));
        });
}

/// Updates the dynamic visual state of toolbar buttons (Undo, Redo, Play, Pause, Step, Translate, Rotate, Scale, Snapping, CamMode).
#[allow(clippy::too_many_arguments)]
fn update_toolbar_buttons(
    history: Option<Res<UndoRedoHistory>>,
    snapping_settings: Option<Res<EditorSnappingSettings>>,
    sim_mode: Res<State<EditorSimulationMode>>,
    camera_mode: Res<EditorCameraMode>,
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    coord_space: Res<GizmoCoordinateSpace>,
    mut buttons: Query<(&ToolbarButton, &mut BackgroundColor, &Children)>,
    mut text_query: Query<(&mut Text, &mut TextColor)>,
) {
    let mode = gizmo_settings.map(|s| s.mode).unwrap_or(TransformGizmoMode::Translate);
    let current_sim = *sim_mode.get();

    let can_undo = history.as_ref().is_some_and(|h| h.can_undo());
    let can_redo = history.as_ref().is_some_and(|h| h.can_redo());

    for (btn, mut bg, children) in &mut buttons {
        let (is_active, label_text, custom_bg, custom_fg) = match btn {
            ToolbarButton::Undo => (
                can_undo,
                "↶ Undo".to_string(),
                None,
                Some(if can_undo { EditorTheme::TEXT_PRIMARY } else { EditorTheme::TEXT_SECONDARY.with_alpha(0.4) }),
            ),
            ToolbarButton::Redo => (
                can_redo,
                "↷ Redo".to_string(),
                None,
                Some(if can_redo { EditorTheme::TEXT_PRIMARY } else { EditorTheme::TEXT_SECONDARY.with_alpha(0.4) }),
            ),
            ToolbarButton::Play => match current_sim {
                EditorSimulationMode::Edit => (false, "[F5] Play".to_string(), Some(Color::srgba(0.18, 0.55, 0.28, 0.8)), Some(EditorTheme::TEXT_PRIMARY)),
                EditorSimulationMode::Play | EditorSimulationMode::Paused => (true, "[F5] Stop".to_string(), Some(Color::srgba(0.75, 0.25, 0.25, 0.85)), Some(EditorTheme::TEXT_PRIMARY)),
            },
            ToolbarButton::Pause => (current_sim == EditorSimulationMode::Paused, "[F6] Pause".to_string(), None, None),
            ToolbarButton::Step => (false, "[F7] Step".to_string(), None, None),
            ToolbarButton::Translate => (mode == TransformGizmoMode::Translate, "[W] Translate".to_string(), None, None),
            ToolbarButton::Rotate => (mode == TransformGizmoMode::Rotate, "[E] Rotate".to_string(), None, None),
            ToolbarButton::Scale => (mode == TransformGizmoMode::Scale, "[R] Scale".to_string(), None, None),
            ToolbarButton::CoordSpace => {
                if mode == TransformGizmoMode::Scale {
                    (true, "[Q] Local (Scale)".to_string(), None, None)
                } else {
                    match *coord_space {
                        GizmoCoordinateSpace::World => (false, "[Q] World".to_string(), None, None),
                        GizmoCoordinateSpace::Local => (true, "[Q] Local".to_string(), None, None),
                    }
                }
            }
            ToolbarButton::GridSnap => {
                let snap_str = if let Some(ref snap) = snapping_settings {
                    match snap.grid_snap {
                        Some(grid) => format!("Snap: {:.2}m", grid),
                        None => "Snap: Off".to_string(),
                    }
                } else {
                    "Snap: Off".to_string()
                };
                (snapping_settings.as_ref().is_some_and(|s| s.grid_snap.is_some()), snap_str, None, None)
            }
            ToolbarButton::CamMode => match *camera_mode {
                EditorCameraMode::GameCamera => (true, "[F8] Lock".to_string(), None, Some(EditorTheme::TEXT_WARNING)),
                EditorCameraMode::FreeCamera => (false, "[F8] Unlock".to_string(), None, Some(EditorTheme::TEXT_SECONDARY)),
            },
        };

        if let Some(custom_color) = custom_bg {
            *bg = BackgroundColor(custom_color);
        } else if is_active {
            *bg = BackgroundColor(EditorTheme::BG_BUTTON_ACTIVE);
        } else {
            *bg = BackgroundColor(EditorTheme::BG_BUTTON);
        }

        for child in children.iter() {
            if let Ok((mut text, mut color)) = text_query.get_mut(child) {
                text.0 = label_text.clone();
                if let Some(cfg) = custom_fg {
                    *color = TextColor(cfg);
                } else if is_active {
                    *color = TextColor(EditorTheme::TEXT_PRIMARY);
                } else {
                    *color = TextColor(EditorTheme::TEXT_SECONDARY);
                }
            }
        }
    }
}

/// Updates the dynamic top-right status mode badge (Edit, Play, Paused).
fn update_mode_badge(
    sim_mode: Res<State<EditorSimulationMode>>,
    mut badge_container: Query<(&mut BackgroundColor, &mut BorderColor), With<ModeBadgeContainer>>,
    mut badge_text: Query<(&mut Text, &mut TextColor), With<ModeBadgeText>>,
) {
    if !sim_mode.is_changed() {
        return;
    }

    let Ok((mut bg, mut border)) = badge_container.single_mut() else { return };
    let Ok((mut text, mut text_color)) = badge_text.single_mut() else { return };

    match *sim_mode.get() {
        EditorSimulationMode::Edit => {
            text.0 = "[EDIT MODE]".to_string();
            *text_color = TextColor(EditorTheme::TEXT_SUCCESS);
            *bg = BackgroundColor(Color::srgba(0.2, 0.6, 0.3, 0.25));
            *border = BorderColor::all(EditorTheme::TEXT_SUCCESS);
        }
        EditorSimulationMode::Play => {
            text.0 = "[PLAYING (F5: Stop)]".to_string();
            *text_color = TextColor(EditorTheme::TEXT_ACCENT);
            *bg = BackgroundColor(Color::srgba(0.2, 0.5, 0.8, 0.35));
            *border = BorderColor::all(EditorTheme::TEXT_ACCENT);
        }
        EditorSimulationMode::Paused => {
            text.0 = "[PAUSED (F7: Step)]".to_string();
            *text_color = TextColor(EditorTheme::TEXT_WARNING);
            *bg = BackgroundColor(Color::srgba(0.8, 0.6, 0.1, 0.35));
            *border = BorderColor::all(EditorTheme::TEXT_WARNING);
        }
    }
}

/// Allows clicking toolbar buttons to toggle simulation modes, gizmo mode, coordinate space, snapping, undo/redo.
#[allow(clippy::too_many_arguments)]
fn handle_toolbar_clicks(
    sim_mode: Res<State<EditorSimulationMode>>,
    mut next_sim_mode: ResMut<NextState<EditorSimulationMode>>,
    mut step_request: ResMut<StepSimulationRequest>,
    mut camera_mode: ResMut<EditorCameraMode>,
    mut camera_query: Query<(&Transform, &mut ThirdPersonCamera, &mut EditorFlyCamera), With<EditorViewportCamera>>,
    mut gizmo_settings: Option<ResMut<TransformGizmoSettings>>,
    mut coord_space: ResMut<GizmoCoordinateSpace>,
    mut snapping_settings: Option<ResMut<EditorSnappingSettings>>,
    mut command_queue: ResMut<CommandQueue>,
    interactions: ToolbarInteractionQuery,
) {
    for (interaction, btn) in &interactions {
        if *interaction == Interaction::Pressed {
            match btn {
                ToolbarButton::Undo => {
                    command_queue.request_undo();
                }
                ToolbarButton::Redo => {
                    command_queue.request_redo();
                }
                ToolbarButton::Play => match sim_mode.get() {
                    EditorSimulationMode::Edit => {
                        next_sim_mode.set(EditorSimulationMode::Play);
                    }
                    EditorSimulationMode::Play | EditorSimulationMode::Paused => {
                        next_sim_mode.set(EditorSimulationMode::Edit);
                    }
                },
                ToolbarButton::Pause => match sim_mode.get() {
                    EditorSimulationMode::Play => {
                        next_sim_mode.set(EditorSimulationMode::Paused);
                    }
                    EditorSimulationMode::Paused => {
                        next_sim_mode.set(EditorSimulationMode::Play);
                    }
                    EditorSimulationMode::Edit => {}
                },
                ToolbarButton::Step => {
                    if *sim_mode.get() == EditorSimulationMode::Paused {
                        step_request.request();
                    }
                }
                ToolbarButton::Translate => {
                    if let Some(ref mut s) = gizmo_settings {
                        s.mode = TransformGizmoMode::Translate;
                    }
                }
                ToolbarButton::Rotate => {
                    if let Some(ref mut s) = gizmo_settings {
                        s.mode = TransformGizmoMode::Rotate;
                    }
                }
                ToolbarButton::Scale => {
                    if let Some(ref mut s) = gizmo_settings {
                        s.mode = TransformGizmoMode::Scale;
                    }
                }
                ToolbarButton::CoordSpace => {
                    *coord_space = match *coord_space {
                        GizmoCoordinateSpace::World => GizmoCoordinateSpace::Local,
                        GizmoCoordinateSpace::Local => GizmoCoordinateSpace::World,
                    };
                }
                ToolbarButton::GridSnap => {
                    if let Some(ref mut snap) = snapping_settings {
                        snap.cycle_grid_snap();
                    }
                }
                ToolbarButton::CamMode => {
                    *camera_mode = match *camera_mode {
                        EditorCameraMode::FreeCamera => {
                            if let Ok((cam_tf, mut tpc, _)) = camera_query.single_mut() {
                                let (yaw, pitch, _) = cam_tf.rotation.to_euler(EulerRot::YXZ);
                                tpc.yaw = yaw;
                                tpc.pitch = pitch;
                                tpc.is_active = true;
                                tpc.cursor_locked = true;
                            }
                            EditorCameraMode::GameCamera
                        }
                        EditorCameraMode::GameCamera => {
                            if let Ok((cam_tf, mut tpc, mut fly_cam)) = camera_query.single_mut() {
                                let (yaw, pitch, _) = cam_tf.rotation.to_euler(EulerRot::YXZ);
                                fly_cam.yaw = yaw;
                                fly_cam.pitch = pitch;
                                tpc.is_active = false;
                                tpc.cursor_locked = false;
                            }
                            EditorCameraMode::FreeCamera
                        }
                    };
                }
            }
        }
    }
}

type PaletteEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Transform,
        Option<&'static bevy::camera::primitives::Aabb>,
        Option<&'static game_core::StaticObstacle>,
    ),
    Without<EditorViewportCamera>,
>;

/// Allows clicking greybox palette buttons to spawn primitives or drop selected entity to surface.
fn handle_palette_clicks(
    interactions: PaletteInteractionQuery,
    mut pending_spawns: ResMut<PendingPrimitiveSpawns>,
    selected: Res<SelectedEntity>,
    mut entities_query: PaletteEntitiesQuery,
    mut command_queue: ResMut<CommandQueue>,
) {
    for (interaction, btn) in &interactions {
        if *interaction == Interaction::Pressed {
            match btn {
                PaletteButton::Spawn(event) => {
                    pending_spawns.spawn(*event);
                }
                PaletteButton::SnapSurface => {
                    if let Some(entity) = selected.0
                        && let Ok((_, selected_tf, aabb_opt, _)) = entities_query.get(entity)
                    {
                        let current_pos = selected_tf.translation;
                        let old_transform = *selected_tf;

                        let half_height = if let Some(aabb) = aabb_opt {
                            aabb.half_extents.y * selected_tf.scale.y
                        } else {
                            0.5 * selected_tf.scale.y
                        };

                        let mut highest_surface_y: Option<f32> = None;
                        for (other_entity, other_tf, _, obstacle_opt) in entities_query.iter() {
                            if other_entity == entity { continue; }
                            if let Some(obstacle) = obstacle_opt {
                                let other_pos = other_tf.translation;
                                let extents = obstacle.half_extents * other_tf.scale;
                                if current_pos.x >= other_pos.x - extents.x && current_pos.x <= other_pos.x + extents.x
                                    && current_pos.z >= other_pos.z - extents.z && current_pos.z <= other_pos.z + extents.z
                                {
                                    let top_y = other_pos.y + extents.y;
                                    if top_y <= current_pos.y + 0.1 {
                                        highest_surface_y = Some(highest_surface_y.map_or(top_y, |prev| prev.max(top_y)));
                                    }
                                }
                            }
                        }

                        let target_y = highest_surface_y.unwrap_or(0.0) + half_height;
                        if (target_y - current_pos.y).abs() > 0.001 {
                            if let Ok((_, mut tf, _, _)) = entities_query.get_mut(entity) {
                                tf.translation.y = target_y;
                            }
                            let mut new_tf = old_transform;
                            new_tf.translation.y = target_y;
                            command_queue.push(Box::new(
                                crate::commands::TransformCommand::new(entity, old_transform, new_tf, "Surface Snap (Palette)")
                            ));
                        }
                    }
                }
            }
        }
    }
}

/// Handles mouse wheel scrolling for scrollable UI panels (Hierarchy and Inspector).
fn handle_ui_scroll(
    mouse_scroll: Res<AccumulatedMouseScroll>,
    mut scrollable_query: Query<(&RelativeCursorPosition, &mut ScrollPosition, &ComputedNode)>,
) {
    if mouse_scroll.delta.y.abs() < 0.001 {
        return;
    }

    for (rel_pos, mut scroll_pos, computed_node) in &mut scrollable_query {
        if rel_pos.cursor_over {
            let max_scroll = (computed_node.content_size.y - computed_node.size.y).max(0.0);
            scroll_pos.y = (scroll_pos.y - mouse_scroll.delta.y * 28.0).clamp(0.0, max_scroll);
        }
    }
}

fn update_status_bar(
    history: Option<Res<UndoRedoHistory>>,
    sim_mode: Res<State<EditorSimulationMode>>,
    camera_mode: Res<EditorCameraMode>,
    selected: Res<SelectedEntity>,
    viewport_image: Res<EditorViewportImage>,
    mut status_query: Query<&mut Text, (With<StatusBarText>, Without<ViewportResolutionText>)>,
    mut res_query: Query<&mut Text, (With<ViewportResolutionText>, Without<StatusBarText>)>,
) {
    let last_action_str = history.as_ref().and_then(|h| h.last_action_label.as_ref()).cloned();

    if let Ok(mut text) = status_query.single_mut() {
        match *sim_mode.get() {
            EditorSimulationMode::Edit => {
                let action_prefix = if let Some(ref action) = last_action_str {
                    format!(" | Last: {}", action)
                } else {
                    String::new()
                };

                if let Some(entity) = selected.0 {
                    text.0 = format!("[SELECTED] {:?}  |  [W/E/R] Gizmo  |  [End] Snap Surf  |  [Del] Delete  |  [Ctrl+Z] Undo{}", entity, action_prefix);
                } else {
                    text.0 = format!("[EDIT MODE] Viewport / Palette / Hierarchy  |  Ctrl+Z: Undo  |  [F5] Play{}", action_prefix);
                }
            }
            EditorSimulationMode::Play => {
                let cam_hint = match *camera_mode {
                    EditorCameraMode::GameCamera => "[F8] Unlock Camera",
                    EditorCameraMode::FreeCamera => "[F8] Lock to Player",
                };
                text.0 = format!("[PLAYING] WASD: Move  |  Space: Jump  |  Shift: Sprint  |  {}  |  [Esc] Free Mouse  |  [F5] Stop", cam_hint);
            }
            EditorSimulationMode::Paused => {
                text.0 = "[PAUSED] [F7] Step Frame  |  [F6] Resume  |  [F5] Stop & Reset Level".into();
            }
        }
    }

    if viewport_image.is_changed()
        && let Ok(mut text) = res_query.single_mut()
    {
        text.0 = format!("{} × {} (1:1 RTT)", viewport_image.current_size.x, viewport_image.current_size.y);
    }
}

fn update_viewport_hud(
    sim_mode: Res<State<EditorSimulationMode>>,
    camera_mode: Res<EditorCameraMode>,
    coord_space: Res<GizmoCoordinateSpace>,
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    snapping_settings: Option<Res<EditorSnappingSettings>>,
    mut hud_query: Query<&mut Text, With<ViewportHudText>>,
) {
    if let Ok(mut text) = hud_query.single_mut() {
        let mode_str = match *camera_mode {
            EditorCameraMode::FreeCamera => "FreeCam (Unlocked / RMB Fly)",
            EditorCameraMode::GameCamera => "GameCam (Locked to Player)",
        };
        let (gizmo_str, coord_str) = if let Some(settings) = gizmo_settings {
            match settings.mode {
                TransformGizmoMode::Translate => ("Translate [W]", match *coord_space {
                    GizmoCoordinateSpace::World => "World",
                    GizmoCoordinateSpace::Local => "Local",
                }),
                TransformGizmoMode::Rotate => ("Rotate [E]", match *coord_space {
                    GizmoCoordinateSpace::World => "World",
                    GizmoCoordinateSpace::Local => "Local",
                }),
                TransformGizmoMode::Scale => ("Scale [R]", "Local"),
            }
        } else {
            ("Translate", "World")
        };

        let snap_info = if let Some(ref snap) = snapping_settings {
            match snap.grid_snap {
                Some(grid) => format!(" | Snap: {:.2}m", grid),
                None => String::new(),
            }
        } else {
            String::new()
        };

        match *sim_mode.get() {
            EditorSimulationMode::Edit => {
                text.0 = format!("3D Viewport  |  {}  |  Gizmo: {} ({}){}", mode_str, gizmo_str, coord_str, snap_info);
            }
            EditorSimulationMode::Play => {
                text.0 = format!("PIE: PLAYING  |  {}  |  [F8] Cam  |  [F6] Pause  |  [F5] Stop", mode_str);
            }
            EditorSimulationMode::Paused => {
                text.0 = "PIE: PAUSED  |  [F7] Step Frame  |  [F6] Resume  |  [F5] Stop & Reset".to_string();
            }
        }
    }
}
