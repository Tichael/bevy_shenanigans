use bevy::prelude::*;
use crate::ui::theme::EditorTheme;

/// Tag component identifying an editable property field and its target entity & property.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditablePropertyField {
    EntityName(Entity),
    // Transform
    TranslationX(Entity),
    TranslationY(Entity),
    TranslationZ(Entity),
    RotationPitch(Entity),
    RotationYaw(Entity),
    RotationRoll(Entity),
    ScaleX(Entity),
    ScaleY(Entity),
    ScaleZ(Entity),
    // Character Controller
    WalkSpeed(Entity),
    SprintSpeed(Entity),
    Acceleration(Entity),
    JumpImpulse(Entity),
    Gravity(Entity),
    Height(Entity),
    Radius(Entity),
    MaxStepHeight(Entity),
    ToggleGrounded(Entity),
    // Movement Intent
    ToggleSprinting(Entity),
    // Third Person Camera
    CameraDistance(Entity),
    CameraPitch(Entity),
    CameraYaw(Entity),
    CameraZoomSpeed(Entity),
    ToggleCameraActive(Entity),
    ToggleCameraLock(Entity),
    // Static Obstacle
    ObstacleHalfX(Entity),
    ObstacleHalfY(Entity),
    ObstacleHalfZ(Entity),
    // Trigger Zone
    TriggerHalfX(Entity),
    TriggerHalfY(Entity),
    TriggerHalfZ(Entity),
    ToggleTriggerState(Entity),
    // Audio Ambience Zone
    AudioRadius(Entity),
    AudioVolume(Entity),
    AudioName(Entity),
    // Kill Plane
    KillPlaneHalfX(Entity),
    KillPlaneHalfZ(Entity),
}

/// Spawns a component section container with a title and border.
pub fn spawn_component_box<F>(
    parent: &mut ChildSpawnerCommands,
    title: &str,
    build_content: F,
) where
    F: FnOnce(&mut ChildSpawnerCommands),
{
    parent
        .spawn((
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
        ))
        .with_children(|section| {
            // Header
            section.spawn((
                Node {
                    width: Val::Percent(100.0),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    margin: UiRect::bottom(Val::Px(2.0)),
                    ..default()
                },
            )).with_children(|hdr| {
                hdr.spawn((
                    Text::new(title),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_ACCENT),
                ));
            });

            build_content(section);
        });
}

/// Spawns an editable 3-axis Vector row (X, Y, Z) with click-to-edit numeric input boxes.
#[allow(clippy::too_many_arguments)]
pub fn spawn_editable_vec3_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    val: Vec3,
    active_field: Option<EditablePropertyField>,
    active_buffer: &str,
    field_x: EditablePropertyField,
    field_y: EditablePropertyField,
    field_z: EditablePropertyField,
) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(4.0),
                    ..default()
                },
            ))
            .with_children(|values| {
                spawn_editable_chip(values, "X", val.x, Color::srgb(0.9, 0.3, 0.3), field_x, active_field == Some(field_x), active_buffer);
                spawn_editable_chip(values, "Y", val.y, Color::srgb(0.3, 0.85, 0.3), field_y, active_field == Some(field_y), active_buffer);
                spawn_editable_chip(values, "Z", val.z, Color::srgb(0.35, 0.6, 0.95), field_z, active_field == Some(field_z), active_buffer);
            });
        });
}

/// Spawns an editable Euler angles row converting quaternion rotation into Pitch, Yaw, Roll degrees.
pub fn spawn_editable_euler_row(
    parent: &mut ChildSpawnerCommands,
    entity: Entity,
    rot: Quat,
    active_field: Option<EditablePropertyField>,
    active_buffer: &str,
) {
    let (yaw, pitch, roll) = rot.to_euler(EulerRot::YXZ);
    let pitch_deg = pitch.to_degrees();
    let yaw_deg = yaw.to_degrees();
    let roll_deg = roll.to_degrees();

    let field_p = EditablePropertyField::RotationPitch(entity);
    let field_y = EditablePropertyField::RotationYaw(entity);
    let field_r = EditablePropertyField::RotationRoll(entity);

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new("Rotation (Euler °)"),
                TextFont {
                    font_size: FontSize::Px(10.5),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(4.0),
                    ..default()
                },
            ))
            .with_children(|values| {
                spawn_editable_chip(values, "P", pitch_deg, Color::srgb(0.9, 0.3, 0.3), field_p, active_field == Some(field_p), active_buffer);
                spawn_editable_chip(values, "Y", yaw_deg, Color::srgb(0.3, 0.85, 0.3), field_y, active_field == Some(field_y), active_buffer);
                spawn_editable_chip(values, "R", roll_deg, Color::srgb(0.35, 0.6, 0.95), field_r, active_field == Some(field_r), active_buffer);
            });
        });
}

/// Spawns a clickable editable coordinate chip that opens manual text typing on click.
fn spawn_editable_chip(
    parent: &mut ChildSpawnerCommands,
    axis: &str,
    val: f32,
    color: Color,
    field: EditablePropertyField,
    is_editing: bool,
    active_buffer: &str,
) {
    let bg = if is_editing {
        EditorTheme::BG_BUTTON_ACTIVE
    } else {
        EditorTheme::BG_PANEL
    };
    let border = if is_editing {
        BorderColor::all(EditorTheme::TEXT_ACCENT)
    } else {
        BorderColor::all(Color::NONE)
    };

    let display_str = if is_editing {
        format!("{}_", active_buffer)
    } else {
        format!("{:.2}", val)
    };

    parent
        .spawn((
            Node {
                flex_grow: 1.0,
                border_radius: BorderRadius::all(Val::Px(3.0)),
                border: UiRect::all(Val::Px(1.0)),
                padding: UiRect::axes(Val::Px(6.0), Val::Px(3.0)),
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            BackgroundColor(bg),
            border,
            Button,
            field,
        ))
        .with_children(|chip| {
            chip.spawn((
                Text::new(axis),
                TextFont {
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                TextColor(color),
            ));

            chip.spawn((
                Text::new(display_str),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(if is_editing { EditorTheme::TEXT_ACCENT } else { EditorTheme::TEXT_PRIMARY }),
            ));
        });
}

/// Spawns an editable float field row with click-to-type number box.
pub fn spawn_editable_float_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    val: f32,
    field: EditablePropertyField,
    is_editing: bool,
    active_buffer: &str,
) {
    let bg = if is_editing {
        EditorTheme::BG_BUTTON_ACTIVE
    } else {
        EditorTheme::BG_PANEL
    };
    let border = if is_editing {
        BorderColor::all(EditorTheme::TEXT_ACCENT)
    } else {
        BorderColor::all(Color::NONE)
    };
    let display_str = if is_editing {
        format!("{}_", active_buffer)
    } else {
        format!("{:.2}", val)
    };

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Node {
                    min_width: Val::Px(65.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(bg),
                border,
                Button,
                field,
            ))
            .with_children(|val_box| {
                val_box.spawn((
                    Text::new(display_str),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(if is_editing { EditorTheme::TEXT_ACCENT } else { EditorTheme::TEXT_PRIMARY }),
                ));
            });
        });
}

/// Spawns an editable entity name row with click-to-edit text box.
pub fn spawn_editable_text_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    val: &str,
    field: EditablePropertyField,
    is_editing: bool,
    active_buffer: &str,
) {
    let bg = if is_editing {
        EditorTheme::BG_BUTTON_ACTIVE
    } else {
        EditorTheme::BG_PANEL
    };
    let border = if is_editing {
        BorderColor::all(EditorTheme::TEXT_ACCENT)
    } else {
        BorderColor::all(Color::NONE)
    };
    let display_str = if is_editing {
        format!("{}_", active_buffer)
    } else {
        val.to_string()
    };

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Node {
                    min_width: Val::Px(90.0),
                    max_width: Val::Px(160.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(bg),
                border,
                Button,
                field,
            ))
            .with_children(|val_box| {
                val_box.spawn((
                    Text::new(display_str),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(if is_editing { EditorTheme::TEXT_ACCENT } else { EditorTheme::TEXT_PRIMARY }),
                ));
            });
        });
}

/// Spawns an interactive clickable boolean toggle badge row.
pub fn spawn_interactive_bool_row(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    val: bool,
    toggle_act: EditablePropertyField,
) {
    let (status_str, status_color) = if val {
        ("True", EditorTheme::TEXT_SUCCESS)
    } else {
        ("False", EditorTheme::TEXT_SECONDARY)
    };

    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Node {
                    min_width: Val::Px(45.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                BackgroundColor(EditorTheme::BG_BUTTON),
                Button,
                toggle_act,
            ))
            .with_children(|val_box| {
                val_box.spawn((
                    Text::new(status_str),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(status_color),
                ));
            });
        });
}

/// Spawns a labeled read-only text row.
pub fn spawn_read_only_text_row(parent: &mut ChildSpawnerCommands, label: &str, val: &str) {
    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|row| {
            row.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));

            row.spawn((
                Text::new(val),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_PRIMARY),
            ));
        });
}
