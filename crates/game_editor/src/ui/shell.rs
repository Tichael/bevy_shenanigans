use bevy::gizmos::prelude::*;
use bevy::input::mouse::AccumulatedMouseScroll;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::selection::SelectedEntity;
use crate::selection::gizmo::GizmoCoordinateSpace;
use crate::ui::theme::EditorTheme;
use crate::viewport::{EditorCameraMode, EditorFlyCamera, EditorViewportCamera, EditorViewportDisplay, EditorViewportImage, EditorViewportPanel};

/// Marker component for the hierarchy list container node.
#[derive(Component)]
pub struct HierarchyListContainer;

/// Marker component for an item in the hierarchy list.
#[derive(Component)]
pub struct HierarchyItem(pub Entity);

/// Marker component for the inspector details container.
#[derive(Component)]
pub struct InspectorDetailsContainer;

/// Marker component for live status bar text.
#[derive(Component)]
pub struct StatusBarText;

/// Marker component for live viewport resolution text in status bar.
#[derive(Component)]
pub struct ViewportResolutionText;

/// Marker component for viewport HUD text.
#[derive(Component)]
pub struct ViewportHudText;

/// Component tagging quick toolbar action buttons.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolbarButton {
    Translate,
    Rotate,
    Scale,
    CoordSpace,
    FlyCam,
}

type HierarchyEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (Entity, Option<&'static Name>, Option<&'static Transform>),
    (With<Transform>, Without<Node>, Without<Camera>),
>;

type HierarchyInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static HierarchyItem),
    (Changed<Interaction>, With<Button>),
>;

type ToolbarInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static ToolbarButton),
    (Changed<Interaction>, With<Button>),
>;

pub struct ShellPlugin;

impl Plugin for ShellPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_editor_ui)
            .add_systems(
                Update,
                (
                    update_hierarchy_list,
                    update_inspector_panel,
                    update_status_bar,
                    update_viewport_hud,
                    update_toolbar_buttons,
                    handle_toolbar_clicks,
                    handle_hierarchy_item_clicks,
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

                // Center: Quick Toolbar Buttons (Gizmos & Camera)
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|toolbar| {
                        spawn_tool_badge(toolbar, ToolbarButton::Translate, "[W] Translate", EditorTheme::BG_BUTTON_ACTIVE, EditorTheme::TEXT_PRIMARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Rotate, "[E] Rotate", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::Scale, "[R] Scale", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::CoordSpace, "[Q] World", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);
                        spawn_tool_badge(toolbar, ToolbarButton::FlyCam, "[RMB + WASD] FlyCam", EditorTheme::BG_BUTTON, EditorTheme::TEXT_WARNING);
                    });

                // Right: Mode Badge
                header
                    .spawn(Node {
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(8.0),
                        ..default()
                    })
                    .with_children(|right_header| {
                        right_header.spawn((
                            Node {
                                border: UiRect::all(Val::Px(1.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.2, 0.6, 0.3, 0.25)),
                            BorderColor::all(EditorTheme::TEXT_SUCCESS),
                        )).with_children(|badge| {
                            badge.spawn((
                                Text::new("[EDIT MODE]"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_SUCCESS),
                            ));
                        });
                    });
            });

            // 2. CENTRAL WORK AREA (Left Panel, Viewport, Right Panel)
            root.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_grow: 1.0,
                    flex_shrink: 1.0,
                    min_width: Val::Px(0.0),
                    min_height: Val::Px(0.0),
                    flex_direction: FlexDirection::Row,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(EditorTheme::BG_ROOT),
            ))
            .with_children(|work_area| {
                // --- LEFT DOCK: SCENE HIERARCHY ---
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
                        // Header
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                height: Val::Px(30.0),
                                border: UiRect::bottom(Val::Px(EditorTheme::BORDER_WIDTH)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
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

                        // Hierarchy entity list container (Scrollable with mouse wheel)
                        left_dock.spawn((
                            Node {
                                width: Val::Percent(100.0),
                                flex_grow: 1.0,
                                flex_direction: FlexDirection::Column,
                                padding: UiRect::all(Val::Px(6.0)),
                                row_gap: Val::Px(3.0),
                                overflow: Overflow::scroll_y(),
                                ..default()
                            },
                            HierarchyListContainer,
                            RelativeCursorPosition::default(),
                        ));
                    });

                // --- CENTER VIEWPORT PANEL (Displaying the 1:1 RTT Image Texture) ---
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
                                Text::new("3D Viewport  |  Flycam: Hold Right Mouse + WASD  |  Gizmo: Translate [W]"),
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
                                height: Val::Px(30.0),
                                border: UiRect::bottom(Val::Px(EditorTheme::BORDER_WIDTH)),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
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
                    Text::new("[READY] Layer 0: Game Geometry  |  Layer 1: Infinite Grid & Gizmos  |  Click in Viewport or Hierarchy"),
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
                padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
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

/// Updates the dynamic visual state of toolbar buttons (Translate, Rotate, Scale, World/Local, FlyCam).
fn update_toolbar_buttons(
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    coord_space: Res<GizmoCoordinateSpace>,
    fly_cam_query: Query<&EditorFlyCamera, With<EditorViewportCamera>>,
    mut buttons: Query<(&ToolbarButton, &mut BackgroundColor, &Children)>,
    mut text_query: Query<(&mut Text, &mut TextColor)>,
) {
    let mode = gizmo_settings.map(|s| s.mode).unwrap_or(TransformGizmoMode::Translate);
    let is_flying = fly_cam_query.single().map(|c| c.is_flying).unwrap_or(false);

    for (btn, mut bg, children) in &mut buttons {
        let (is_active, label_text) = match btn {
            ToolbarButton::Translate => (mode == TransformGizmoMode::Translate, "[W] Translate".to_string()),
            ToolbarButton::Rotate => (mode == TransformGizmoMode::Rotate, "[E] Rotate".to_string()),
            ToolbarButton::Scale => (mode == TransformGizmoMode::Scale, "[R] Scale".to_string()),
            ToolbarButton::CoordSpace => {
                if mode == TransformGizmoMode::Scale {
                    // Temporarily display and highlight Local space when Scale tool is active
                    (true, "[Q] Local (Scale)".to_string())
                } else {
                    match *coord_space {
                        GizmoCoordinateSpace::World => (false, "[Q] World".to_string()),
                        GizmoCoordinateSpace::Local => (true, "[Q] Local".to_string()),
                    }
                }
            }
            ToolbarButton::FlyCam => (is_flying, "[RMB + WASD] FlyCam".to_string()),
        };

        if is_active {
            *bg = BackgroundColor(EditorTheme::BG_BUTTON_ACTIVE);
        } else {
            *bg = BackgroundColor(EditorTheme::BG_BUTTON);
        }

        for child in children.iter() {
            if let Ok((mut text, mut color)) = text_query.get_mut(child) {
                text.0 = label_text.clone();
                if is_active {
                    *color = TextColor(EditorTheme::TEXT_PRIMARY);
                } else if matches!(btn, ToolbarButton::FlyCam) {
                    *color = TextColor(EditorTheme::TEXT_WARNING);
                } else {
                    *color = TextColor(EditorTheme::TEXT_SECONDARY);
                }
            }
        }
    }
}

/// Allows clicking toolbar buttons to toggle gizmo mode and coordinate space.
fn handle_toolbar_clicks(
    mut gizmo_settings: Option<ResMut<TransformGizmoSettings>>,
    mut coord_space: ResMut<GizmoCoordinateSpace>,
    interactions: ToolbarInteractionQuery,
) {
    for (interaction, btn) in &interactions {
        if *interaction == Interaction::Pressed {
            match btn {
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
                ToolbarButton::FlyCam => {}
            }
        }
    }
}

/// Updates the hierarchy tree listing all selectable scene entities.
fn update_hierarchy_list(
    mut commands: Commands,
    selected: Res<SelectedEntity>,
    entities_query: HierarchyEntitiesQuery,
    list_query: Query<Entity, With<HierarchyListContainer>>,
    children_query: Query<&Children>,
) {
    let Ok(list_entity) = list_query.single() else { return };
    if !selected.is_changed() && !entities_query.is_empty() {
        // Rebuild when selection changes
    }

    // Clear existing list children
    if let Ok(children) = children_query.get(list_entity) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    commands.entity(list_entity).with_children(|list| {
        for (entity, name, transform) in entities_query.iter() {
            let is_selected = selected.0 == Some(entity);
            let display_name = if let Some(n) = name {
                n.to_string()
            } else if let Some(t) = transform {
                format!("Actor [{:.1}, {:.1}, {:.1}]", t.translation.x, t.translation.y, t.translation.z)
            } else {
                format!("Entity ({:?})", entity)
            };

            let bg = if is_selected {
                EditorTheme::BG_BUTTON_ACTIVE
            } else {
                EditorTheme::BG_BUTTON
            };
            let text_color = if is_selected {
                EditorTheme::TEXT_PRIMARY
            } else {
                EditorTheme::TEXT_SECONDARY
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(24.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                    ..default()
                },
                BackgroundColor(bg),
                Button,
                HierarchyItem(entity),
            ))
            .with_children(|item| {
                item.spawn((
                    Text::new(format!("> {}", display_name)),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(text_color),
                ));
            });
        }
    });
}

/// Allows clicking an item in the hierarchy list to select the corresponding 3D entity.
fn handle_hierarchy_item_clicks(
    mut commands: Commands,
    mut selected: ResMut<SelectedEntity>,
    interaction_query: HierarchyInteractionQuery,
) {
    for (interaction, item) in &interaction_query {
        if *interaction == Interaction::Pressed {
            if let Some(old_entity) = selected.0 {
                commands.entity(old_entity).remove::<TransformGizmoFocus>();
            }
            selected.0 = Some(item.0);
            commands.entity(item.0).insert(TransformGizmoFocus);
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

/// Updates the property inspector panel with selected entity details.
fn update_inspector_panel(
    mut commands: Commands,
    selected: Res<SelectedEntity>,
    container_query: Query<Entity, With<InspectorDetailsContainer>>,
    children_query: Query<&Children>,
    transforms: Query<&Transform>,
    names: Query<&Name>,
) {
    if !selected.is_changed() {
        return;
    }

    let Ok(container) = container_query.single() else { return };

    // Clear existing inspector children
    if let Ok(children) = children_query.get(container) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    commands.entity(container).with_children(|inspector| {
        if let Some(selected_entity) = selected.0 {
            let entity_name = names.get(selected_entity).map(|n| n.as_str()).unwrap_or("Unnamed Actor");
            
            // Entity Info Box
            inspector.spawn((
                Node {
                    width: Val::Percent(100.0),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(4.0)),
                    padding: UiRect::all(Val::Px(8.0)),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    ..default()
                },
                BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                BorderColor::all(EditorTheme::BORDER_COLOR),
            )).with_children(|info| {
                info.spawn((
                    Text::new(format!("Entity: {:?}", selected_entity)),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_ACCENT),
                ));
                info.spawn((
                    Text::new(format!("Type / Name: {}", entity_name)),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_PRIMARY),
                ));
            });

            // Transform Section
            if let Ok(transform) = transforms.get(selected_entity) {
                inspector.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        border: UiRect::all(Val::Px(1.0)),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        padding: UiRect::all(Val::Px(8.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(6.0),
                        ..default()
                    },
                    BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                    BorderColor::all(EditorTheme::BORDER_COLOR),
                )).with_children(|trans_box| {
                    trans_box.spawn((
                        Text::new("Transform"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_PRIMARY),
                    ));

                    // Translation
                    trans_box.spawn((
                        Text::new(format!(
                            "Position:  X: {:.2}   Y: {:.2}   Z: {:.2}",
                            transform.translation.x, transform.translation.y, transform.translation.z
                        )),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_SECONDARY),
                    ));

                    // Scale
                    trans_box.spawn((
                        Text::new(format!(
                            "Scale:       X: {:.2}   Y: {:.2}   Z: {:.2}",
                            transform.scale.x, transform.scale.y, transform.scale.z
                        )),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_SECONDARY),
                    ));
                });
            }
        } else {
            // Empty state
            inspector.spawn((
                Text::new("No entity selected.\n\nClick any 3D actor in the viewport or select from the scene hierarchy."),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));
        }
    });
}

fn update_status_bar(
    selected: Res<SelectedEntity>,
    viewport_image: Res<EditorViewportImage>,
    mut status_query: Query<&mut Text, (With<StatusBarText>, Without<ViewportResolutionText>)>,
    mut res_query: Query<&mut Text, (With<ViewportResolutionText>, Without<StatusBarText>)>,
) {
    if selected.is_changed()
        && let Ok(mut text) = status_query.single_mut()
    {
        if let Some(entity) = selected.0 {
            text.0 = format!("[SELECTED] {:?}  |  [W/E/R] Gizmo  |  [F] Focus  |  [Del] Delete", entity);
        } else {
            text.0 = "[READY] Layer 0: Game Geometry  |  Layer 1: Infinite Grid & Gizmos  |  Click in Viewport or Hierarchy".into();
        }
    }

    if viewport_image.is_changed()
        && let Ok(mut text) = res_query.single_mut()
    {
        text.0 = format!("{} × {} (1:1 RTT)", viewport_image.current_size.x, viewport_image.current_size.y);
    }
}

fn update_viewport_hud(
    camera_mode: Res<EditorCameraMode>,
    coord_space: Res<GizmoCoordinateSpace>,
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    mut hud_query: Query<&mut Text, With<ViewportHudText>>,
) {
    if (camera_mode.is_changed() || coord_space.is_changed() || gizmo_settings.as_ref().is_some_and(|s| s.is_changed()))
        && let Ok(mut text) = hud_query.single_mut()
    {
        let mode_str = match *camera_mode {
            EditorCameraMode::FreeCamera => "Flycam: Hold RMB + WASD",
            EditorCameraMode::GameCamera => "GameCamera (Follow Player)",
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
        text.0 = format!("3D Viewport  |  {}  |  Gizmo: {} ({})", mode_str, gizmo_str, coord_str);
    }
}
