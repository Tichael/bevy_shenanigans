pub mod widgets;

use bevy::prelude::*;
use game_core::{AudioAmbienceZone, CharacterController, KillPlane, MovementIntent, StaticObstacle, ThirdPersonCamera, TriggerZone};

use crate::commands::{CommandQueue, PropertyEditCommand, PropertyValue};
use crate::pie::EditorSimulationMode;
use crate::selection::gizmo::ActiveGizmoDrag;
use crate::selection::SelectedEntity;
use crate::ui::theme::EditorTheme;
pub use widgets::*;

/// Marker component for the inspector details container.
#[derive(Component)]
pub struct InspectorDetailsContainer;

/// Resource tracking the active property field being edited by typing.
#[derive(Resource, Default, Debug, Clone)]
pub struct ActiveFieldEdit {
    pub target_field: Option<EditablePropertyField>,
    pub buffer: String,
    pub original_value: Option<PropertyValue>,
}

/// Resource tracking previous inspected state to minimize unnecessary UI rebuilds while keeping live values reactive.
#[derive(Resource, Default, Debug)]
pub struct LastInspectedState {
    pub entity: Option<Entity>,
    pub transform: Option<Transform>,
    pub active_field: Option<EditablePropertyField>,
    pub buffer: String,
}

pub struct InspectorPlugin;

impl Plugin for InspectorPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ActiveFieldEdit>()
            .init_resource::<LastInspectedState>()
            .add_systems(
                Update,
                (
                    handle_property_field_clicks,
                    handle_property_typing_input,
                    update_inspector_panel,
                ),
            );
    }
}

type InspectorEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Name>,
        Option<&'static Transform>,
        Option<&'static CharacterController>,
        Option<&'static MovementIntent>,
        Option<&'static ThirdPersonCamera>,
        Option<&'static StaticObstacle>,
        Option<&'static TriggerZone>,
        Option<&'static AudioAmbienceZone>,
        Option<&'static KillPlane>,
        Option<&'static Mesh3d>,
    ),
>;

type PropertyFieldInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static EditablePropertyField),
    (Changed<Interaction>, With<Button>),
>;

/// Handles clicking on property input boxes or boolean badges to begin text entry or toggle values.
#[allow(clippy::too_many_arguments)]
fn handle_property_field_clicks(
    interaction_query: PropertyFieldInteractionQuery,
    mut active_edit: ResMut<ActiveFieldEdit>,
    mut controllers: Query<&mut CharacterController>,
    mut intents: Query<&mut MovementIntent>,
    mut cameras: Query<&mut ThirdPersonCamera>,
    mut trigger_zones: Query<&mut TriggerZone>,
    audio_zones: Query<&AudioAmbienceZone>,
    kill_planes: Query<&KillPlane>,
    transforms: Query<&Transform>,
    obstacles: Query<&StaticObstacle>,
    names: Query<&Name>,
    mut command_queue: ResMut<CommandQueue>,
) {
    for (interaction, field) in &interaction_query {
        if *interaction != Interaction::Pressed {
            continue;
        }

        match *field {
            // Booleans toggle immediately on click and record on undo stack
            EditablePropertyField::ToggleGrounded(entity) => {
                if let Ok(mut cc) = controllers.get_mut(entity) {
                    let old_val = cc.is_grounded;
                    cc.is_grounded = !old_val;
                    command_queue.push(Box::new(PropertyEditCommand::new(
                        entity,
                        *field,
                        PropertyValue::Bool(old_val),
                        PropertyValue::Bool(!old_val),
                        "Toggle Grounded",
                    )));
                }
            }
            EditablePropertyField::ToggleSprinting(entity) => {
                if let Ok(mut mi) = intents.get_mut(entity) {
                    let old_val = mi.is_sprinting;
                    mi.is_sprinting = !old_val;
                    command_queue.push(Box::new(PropertyEditCommand::new(
                        entity,
                        *field,
                        PropertyValue::Bool(old_val),
                        PropertyValue::Bool(!old_val),
                        "Toggle Sprinting",
                    )));
                }
            }
            EditablePropertyField::ToggleCameraActive(entity) => {
                if let Ok(mut tpc) = cameras.get_mut(entity) {
                    let old_val = tpc.is_active;
                    tpc.is_active = !old_val;
                    command_queue.push(Box::new(PropertyEditCommand::new(
                        entity,
                        *field,
                        PropertyValue::Bool(old_val),
                        PropertyValue::Bool(!old_val),
                        "Toggle Camera Active",
                    )));
                }
            }
            EditablePropertyField::ToggleCameraLock(entity) => {
                if let Ok(mut tpc) = cameras.get_mut(entity) {
                    let old_val = tpc.cursor_locked;
                    tpc.cursor_locked = !old_val;
                    command_queue.push(Box::new(PropertyEditCommand::new(
                        entity,
                        *field,
                        PropertyValue::Bool(old_val),
                        PropertyValue::Bool(!old_val),
                        "Toggle Camera Lock",
                    )));
                }
            }
            EditablePropertyField::ToggleTriggerState(entity) => {
                if let Ok(mut tz) = trigger_zones.get_mut(entity) {
                    let old_val = tz.is_triggered;
                    tz.is_triggered = !old_val;
                    command_queue.push(Box::new(PropertyEditCommand::new(
                        entity,
                        *field,
                        PropertyValue::Bool(old_val),
                        PropertyValue::Bool(!old_val),
                        "Toggle Trigger State",
                    )));
                }
            }
            // Number / Text Fields: open for manual text typing
            _ => {
                let (initial_str, prop_val) = match *field {
                    EditablePropertyField::EntityName(e) => {
                        let s = names.get(e).map(|n| n.as_str().to_string()).unwrap_or_default();
                        (s.clone(), Some(PropertyValue::String(s)))
                    }
                    EditablePropertyField::TranslationX(e) => {
                        let v = transforms.get(e).map(|t| t.translation.x).unwrap_or(0.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::TranslationY(e) => {
                        let v = transforms.get(e).map(|t| t.translation.y).unwrap_or(0.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::TranslationZ(e) => {
                        let v = transforms.get(e).map(|t| t.translation.z).unwrap_or(0.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::RotationPitch(e) => {
                        let deg = transforms.get(e).map(|t| {
                            let (_, p, _) = t.rotation.to_euler(EulerRot::YXZ);
                            p.to_degrees()
                        }).unwrap_or(0.0);
                        (format!("{:.1}", deg), Some(PropertyValue::Float(deg)))
                    }
                    EditablePropertyField::RotationYaw(e) => {
                        let deg = transforms.get(e).map(|t| {
                            let (y, _, _) = t.rotation.to_euler(EulerRot::YXZ);
                            y.to_degrees()
                        }).unwrap_or(0.0);
                        (format!("{:.1}", deg), Some(PropertyValue::Float(deg)))
                    }
                    EditablePropertyField::RotationRoll(e) => {
                        let deg = transforms.get(e).map(|t| {
                            let (_, _, r) = t.rotation.to_euler(EulerRot::YXZ);
                            r.to_degrees()
                        }).unwrap_or(0.0);
                        (format!("{:.1}", deg), Some(PropertyValue::Float(deg)))
                    }
                    EditablePropertyField::ScaleX(e) => {
                        let v = transforms.get(e).map(|t| t.scale.x).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::ScaleY(e) => {
                        let v = transforms.get(e).map(|t| t.scale.y).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::ScaleZ(e) => {
                        let v = transforms.get(e).map(|t| t.scale.z).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::WalkSpeed(e) => {
                        let v = controllers.get(e).map(|c| c.walk_speed).unwrap_or(6.5);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::SprintSpeed(e) => {
                        let v = controllers.get(e).map(|c| c.sprint_speed).unwrap_or(11.5);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::Acceleration(e) => {
                        let v = controllers.get(e).map(|c| c.acceleration).unwrap_or(35.0);
                        (format!("{:.1}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::JumpImpulse(e) => {
                        let v = controllers.get(e).map(|c| c.jump_impulse).unwrap_or(8.5);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::Gravity(e) => {
                        let v = controllers.get(e).map(|c| c.gravity).unwrap_or(24.0);
                        (format!("{:.1}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::Height(e) => {
                        let v = controllers.get(e).map(|c| c.height).unwrap_or(1.8);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::Radius(e) => {
                        let v = controllers.get(e).map(|c| c.radius).unwrap_or(0.4);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::MaxStepHeight(e) => {
                        let v = controllers.get(e).map(|c| c.max_step_height).unwrap_or(0.55);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::CameraDistance(e) => {
                        let v = cameras.get(e).map(|c| c.distance).unwrap_or(5.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::CameraPitch(e) => {
                        let v = cameras.get(e).map(|c| c.pitch).unwrap_or(0.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::CameraYaw(e) => {
                        let v = cameras.get(e).map(|c| c.yaw).unwrap_or(0.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::CameraZoomSpeed(e) => {
                        let v = cameras.get(e).map(|c| c.zoom_speed).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::ObstacleHalfX(e) => {
                        let v = obstacles.get(e).map(|o| o.half_extents.x).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::ObstacleHalfY(e) => {
                        let v = obstacles.get(e).map(|o| o.half_extents.y).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::ObstacleHalfZ(e) => {
                        let v = obstacles.get(e).map(|o| o.half_extents.z).unwrap_or(1.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::TriggerHalfX(e) => {
                        let v = trigger_zones.get(e).map(|tz| tz.half_extents.x).unwrap_or(2.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::TriggerHalfY(e) => {
                        let v = trigger_zones.get(e).map(|tz| tz.half_extents.y).unwrap_or(2.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::TriggerHalfZ(e) => {
                        let v = trigger_zones.get(e).map(|tz| tz.half_extents.z).unwrap_or(2.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::AudioRadius(e) => {
                        let v = audio_zones.get(e).map(|az| az.radius).unwrap_or(8.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::AudioVolume(e) => {
                        let v = audio_zones.get(e).map(|az| az.volume).unwrap_or(0.8);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::AudioName(e) => {
                        let s = audio_zones.get(e).map(|az| az.ambience_name.clone()).unwrap_or_default();
                        (s.clone(), Some(PropertyValue::String(s)))
                    }
                    EditablePropertyField::KillPlaneHalfX(e) => {
                        let v = kill_planes.get(e).map(|kp| kp.half_size.x).unwrap_or(50.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    EditablePropertyField::KillPlaneHalfZ(e) => {
                        let v = kill_planes.get(e).map(|kp| kp.half_size.y).unwrap_or(50.0);
                        (format!("{:.2}", v), Some(PropertyValue::Float(v)))
                    }
                    _ => (String::new(), None),
                };

                active_edit.target_field = Some(*field);
                active_edit.buffer = initial_str;
                active_edit.original_value = prop_val;
            }
        }
    }
}

/// Handles keyboard typing into the active property field, committing on Enter, cancelling on Escape.
#[allow(clippy::too_many_arguments)]
fn handle_property_typing_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut active_edit: ResMut<ActiveFieldEdit>,
    mut transforms: Query<&mut Transform>,
    mut controllers: Query<&mut CharacterController>,
    mut cameras: Query<&mut ThirdPersonCamera>,
    mut obstacles: Query<&mut StaticObstacle>,
    mut trigger_zones: Query<&mut TriggerZone>,
    mut audio_zones: Query<&mut AudioAmbienceZone>,
    mut kill_planes: Query<&mut KillPlane>,
    mut names: Query<&mut Name>,
    mut command_queue: ResMut<CommandQueue>,
) {
    let Some(field) = active_edit.target_field else { return };

    // 1. Commit on Enter
    if keyboard.just_pressed(KeyCode::Enter) || keyboard.just_pressed(KeyCode::NumpadEnter) {
        let old_val = active_edit.original_value.clone();
        let new_val = commit_field_value(
            field,
            &active_edit.buffer,
            &mut transforms,
            &mut controllers,
            &mut cameras,
            &mut obstacles,
            &mut trigger_zones,
            &mut audio_zones,
            &mut kill_planes,
            &mut names,
        );

        if let (Some(old), Some(new)) = (old_val, new_val)
            && old != new
        {
            let entity = match field {
                EditablePropertyField::EntityName(e)
                | EditablePropertyField::TranslationX(e)
                | EditablePropertyField::TranslationY(e)
                | EditablePropertyField::TranslationZ(e)
                | EditablePropertyField::RotationPitch(e)
                | EditablePropertyField::RotationYaw(e)
                | EditablePropertyField::RotationRoll(e)
                | EditablePropertyField::ScaleX(e)
                | EditablePropertyField::ScaleY(e)
                | EditablePropertyField::ScaleZ(e)
                | EditablePropertyField::WalkSpeed(e)
                | EditablePropertyField::SprintSpeed(e)
                | EditablePropertyField::Acceleration(e)
                | EditablePropertyField::JumpImpulse(e)
                | EditablePropertyField::Gravity(e)
                | EditablePropertyField::Height(e)
                | EditablePropertyField::Radius(e)
                | EditablePropertyField::MaxStepHeight(e)
                | EditablePropertyField::CameraDistance(e)
                | EditablePropertyField::CameraPitch(e)
                | EditablePropertyField::CameraYaw(e)
                | EditablePropertyField::CameraZoomSpeed(e)
                | EditablePropertyField::ObstacleHalfX(e)
                | EditablePropertyField::ObstacleHalfY(e)
                | EditablePropertyField::ObstacleHalfZ(e)
                | EditablePropertyField::TriggerHalfX(e)
                | EditablePropertyField::TriggerHalfY(e)
                | EditablePropertyField::TriggerHalfZ(e)
                | EditablePropertyField::AudioRadius(e)
                | EditablePropertyField::AudioVolume(e)
                | EditablePropertyField::AudioName(e)
                | EditablePropertyField::KillPlaneHalfX(e)
                | EditablePropertyField::KillPlaneHalfZ(e)
                | EditablePropertyField::ToggleGrounded(e)
                | EditablePropertyField::ToggleSprinting(e)
                | EditablePropertyField::ToggleCameraActive(e)
                | EditablePropertyField::ToggleCameraLock(e)
                | EditablePropertyField::ToggleTriggerState(e) => e,
            };

            command_queue.push(Box::new(PropertyEditCommand::new(
                entity,
                field,
                old,
                new,
                "Inspector Edit",
            )));
        }

        active_edit.target_field = None;
        active_edit.original_value = None;
        return;
    }

    // 2. Cancel on Escape
    if keyboard.just_pressed(KeyCode::Escape) {
        active_edit.target_field = None;
        active_edit.original_value = None;
        return;
    }

    // 3. Backspace
    if keyboard.just_pressed(KeyCode::Backspace) {
        active_edit.buffer.pop();
        return;
    }

    // 4. Character Inputs (Numbers, Decimal, Minus, Letters, Space)
    let is_text_field = matches!(field, EditablePropertyField::EntityName(_) | EditablePropertyField::AudioName(_));

    let chars = [
        (KeyCode::Digit0, '0'), (KeyCode::Digit1, '1'), (KeyCode::Digit2, '2'), (KeyCode::Digit3, '3'), (KeyCode::Digit4, '4'),
        (KeyCode::Digit5, '5'), (KeyCode::Digit6, '6'), (KeyCode::Digit7, '7'), (KeyCode::Digit8, '8'), (KeyCode::Digit9, '9'),
        (KeyCode::Numpad0, '0'), (KeyCode::Numpad1, '1'), (KeyCode::Numpad2, '2'), (KeyCode::Numpad3, '3'), (KeyCode::Numpad4, '4'),
        (KeyCode::Numpad5, '5'), (KeyCode::Numpad6, '6'), (KeyCode::Numpad7, '7'), (KeyCode::Numpad8, '8'), (KeyCode::Numpad9, '9'),
        (KeyCode::Period, '.'), (KeyCode::NumpadDecimal, '.'), (KeyCode::Minus, '-'), (KeyCode::NumpadSubtract, '-'),
    ];

    for (key, ch) in chars {
        if keyboard.just_pressed(key) {
            active_edit.buffer.push(ch);
        }
    }

    if is_text_field {
        let letter_keys = [
            (KeyCode::KeyA, 'a'), (KeyCode::KeyB, 'b'), (KeyCode::KeyC, 'c'), (KeyCode::KeyD, 'd'),
            (KeyCode::KeyE, 'e'), (KeyCode::KeyF, 'f'), (KeyCode::KeyG, 'g'), (KeyCode::KeyH, 'h'),
            (KeyCode::KeyI, 'i'), (KeyCode::KeyJ, 'j'), (KeyCode::KeyK, 'k'), (KeyCode::KeyL, 'l'),
            (KeyCode::KeyM, 'm'), (KeyCode::KeyN, 'n'), (KeyCode::KeyO, 'o'), (KeyCode::KeyP, 'p'),
            (KeyCode::KeyQ, 'q'), (KeyCode::KeyR, 'r'), (KeyCode::KeyS, 's'), (KeyCode::KeyT, 't'),
            (KeyCode::KeyU, 'u'), (KeyCode::KeyV, 'v'), (KeyCode::KeyW, 'w'), (KeyCode::KeyX, 'x'),
            (KeyCode::KeyY, 'y'), (KeyCode::KeyZ, 'z'), (KeyCode::Space, ' '),
        ];
        let shift = keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight);
        for (key, ch) in letter_keys {
            if keyboard.just_pressed(key) {
                let ch_to_add = if shift { ch.to_ascii_uppercase() } else { ch };
                active_edit.buffer.push(ch_to_add);
            }
        }
    }
}

/// Commits typed string buffer into entity component values and returns the new PropertyValue.
#[allow(clippy::too_many_arguments)]
fn commit_field_value(
    field: EditablePropertyField,
    buffer: &str,
    transforms: &mut Query<&mut Transform>,
    controllers: &mut Query<&mut CharacterController>,
    cameras: &mut Query<&mut ThirdPersonCamera>,
    obstacles: &mut Query<&mut StaticObstacle>,
    trigger_zones: &mut Query<&mut TriggerZone>,
    audio_zones: &mut Query<&mut AudioAmbienceZone>,
    kill_planes: &mut Query<&mut KillPlane>,
    names: &mut Query<&mut Name>,
) -> Option<PropertyValue> {
    let parsed_f32 = buffer.trim().parse::<f32>().ok();

    match field {
        EditablePropertyField::EntityName(entity) => {
            let str_val = buffer.trim().to_string();
            if let Ok(mut name) = names.get_mut(entity) {
                *name = Name::new(str_val.clone());
            }
            Some(PropertyValue::String(str_val))
        }
        EditablePropertyField::TranslationX(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                tf.translation.x = val;
                Some(PropertyValue::Float(val))
            } else { None }
        }
        EditablePropertyField::TranslationY(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                tf.translation.y = val;
                Some(PropertyValue::Float(val))
            } else { None }
        }
        EditablePropertyField::TranslationZ(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                tf.translation.z = val;
                Some(PropertyValue::Float(val))
            } else { None }
        }
        EditablePropertyField::RotationPitch(entity) => {
            if let (Some(deg), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let (y, _, r) = tf.rotation.to_euler(EulerRot::YXZ);
                tf.rotation = Quat::from_euler(EulerRot::YXZ, y, deg.to_radians(), r);
                Some(PropertyValue::Float(deg))
            } else { None }
        }
        EditablePropertyField::RotationYaw(entity) => {
            if let (Some(deg), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let (_, p, r) = tf.rotation.to_euler(EulerRot::YXZ);
                tf.rotation = Quat::from_euler(EulerRot::YXZ, deg.to_radians(), p, r);
                Some(PropertyValue::Float(deg))
            } else { None }
        }
        EditablePropertyField::RotationRoll(entity) => {
            if let (Some(deg), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let (y, p, _) = tf.rotation.to_euler(EulerRot::YXZ);
                tf.rotation = Quat::from_euler(EulerRot::YXZ, y, p, deg.to_radians());
                Some(PropertyValue::Float(deg))
            } else { None }
        }
        EditablePropertyField::ScaleX(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let final_val = val.max(0.01);
                tf.scale.x = final_val;
                Some(PropertyValue::Float(final_val))
            } else { None }
        }
        EditablePropertyField::ScaleY(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let final_val = val.max(0.01);
                tf.scale.y = final_val;
                Some(PropertyValue::Float(final_val))
            } else { None }
        }
        EditablePropertyField::ScaleZ(entity) => {
            if let (Some(val), Ok(mut tf)) = (parsed_f32, transforms.get_mut(entity)) {
                let final_val = val.max(0.01);
                tf.scale.z = final_val;
                Some(PropertyValue::Float(final_val))
            } else { None }
        }
        EditablePropertyField::WalkSpeed(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.0);
                cc.walk_speed = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::SprintSpeed(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.0);
                cc.sprint_speed = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::Acceleration(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(1.0);
                cc.acceleration = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::JumpImpulse(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.0);
                cc.jump_impulse = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::Gravity(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.0);
                cc.gravity = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::Height(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.1);
                cc.height = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::Radius(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.05);
                cc.radius = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::MaxStepHeight(entity) => {
            if let (Some(val), Ok(mut cc)) = (parsed_f32, controllers.get_mut(entity)) {
                let v = val.max(0.0);
                cc.max_step_height = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::CameraDistance(entity) => {
            if let (Some(val), Ok(mut tpc)) = (parsed_f32, cameras.get_mut(entity)) {
                let v = val.clamp(tpc.min_distance, tpc.max_distance);
                tpc.distance = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::CameraPitch(entity) => {
            if let (Some(val), Ok(mut tpc)) = (parsed_f32, cameras.get_mut(entity)) {
                let v = val.clamp(tpc.min_pitch, tpc.max_pitch);
                tpc.pitch = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::CameraYaw(entity) => {
            if let (Some(val), Ok(mut tpc)) = (parsed_f32, cameras.get_mut(entity)) {
                tpc.yaw = val;
                Some(PropertyValue::Float(val))
            } else { None }
        }
        EditablePropertyField::CameraZoomSpeed(entity) => {
            if let (Some(val), Ok(mut tpc)) = (parsed_f32, cameras.get_mut(entity)) {
                let v = val.max(0.1);
                tpc.zoom_speed = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::ObstacleHalfX(entity) => {
            if let (Some(val), Ok(mut obs)) = (parsed_f32, obstacles.get_mut(entity)) {
                let v = val.max(0.05);
                obs.half_extents.x = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::ObstacleHalfY(entity) => {
            if let (Some(val), Ok(mut obs)) = (parsed_f32, obstacles.get_mut(entity)) {
                let v = val.max(0.05);
                obs.half_extents.y = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::ObstacleHalfZ(entity) => {
            if let (Some(val), Ok(mut obs)) = (parsed_f32, obstacles.get_mut(entity)) {
                let v = val.max(0.05);
                obs.half_extents.z = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::TriggerHalfX(entity) => {
            if let (Some(val), Ok(mut tz)) = (parsed_f32, trigger_zones.get_mut(entity)) {
                let v = val.max(0.1);
                tz.half_extents.x = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::TriggerHalfY(entity) => {
            if let (Some(val), Ok(mut tz)) = (parsed_f32, trigger_zones.get_mut(entity)) {
                let v = val.max(0.1);
                tz.half_extents.y = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::TriggerHalfZ(entity) => {
            if let (Some(val), Ok(mut tz)) = (parsed_f32, trigger_zones.get_mut(entity)) {
                let v = val.max(0.1);
                tz.half_extents.z = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::AudioRadius(entity) => {
            if let (Some(val), Ok(mut az)) = (parsed_f32, audio_zones.get_mut(entity)) {
                let v = val.max(0.5);
                az.radius = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::AudioVolume(entity) => {
            if let (Some(val), Ok(mut az)) = (parsed_f32, audio_zones.get_mut(entity)) {
                let v = val.clamp(0.0, 1.0);
                az.volume = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::AudioName(entity) => {
            let str_val = buffer.trim().to_string();
            if let Ok(mut az) = audio_zones.get_mut(entity) {
                az.ambience_name = str_val.clone();
            }
            Some(PropertyValue::String(str_val))
        }
        EditablePropertyField::KillPlaneHalfX(entity) => {
            if let (Some(val), Ok(mut kp)) = (parsed_f32, kill_planes.get_mut(entity)) {
                let v = val.max(1.0);
                kp.half_size.x = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        EditablePropertyField::KillPlaneHalfZ(entity) => {
            if let (Some(val), Ok(mut kp)) = (parsed_f32, kill_planes.get_mut(entity)) {
                let v = val.max(1.0);
                kp.half_size.y = v;
                Some(PropertyValue::Float(v))
            } else { None }
        }
        _ => None,
    }
}

/// Updates the property inspector panel with rich, editable reflected component cards.
#[allow(clippy::too_many_arguments)]
fn update_inspector_panel(
    mut commands: Commands,
    selected: Res<SelectedEntity>,
    active_edit: Res<ActiveFieldEdit>,
    drag_state: Option<Res<ActiveGizmoDrag>>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    mut last_state: ResMut<LastInspectedState>,
    container_query: Query<Entity, With<InspectorDetailsContainer>>,
    children_query: Query<&Children>,
    entities_query: InspectorEntitiesQuery,
) {
    let Ok(container) = container_query.single() else { return };

    let current_entity = selected.0;
    let current_tf = current_entity.and_then(|e| entities_query.get(e).ok().and_then(|(_, tf, _, _, _, _, _, _, _, _)| tf.copied()));

    let is_dragging = drag_state.as_ref().is_some_and(|d| d.is_dragging);
    let is_simulating = sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play);

    let needs_update = selected.is_changed()
        || active_edit.is_changed()
        || current_entity != last_state.entity
        || active_edit.target_field != last_state.active_field
        || active_edit.buffer != last_state.buffer
        || ((is_dragging || is_simulating) && current_tf != last_state.transform);

    if !needs_update {
        return;
    }

    last_state.entity = current_entity;
    last_state.transform = current_tf;
    last_state.active_field = active_edit.target_field;
    last_state.buffer = active_edit.buffer.clone();

    // Clear existing inspector children
    if let Ok(children) = children_query.get(container) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    commands.entity(container).with_children(|inspector| {
        let Some(selected_entity) = current_entity else {
            // Empty state
            inspector.spawn((
                Text::new("No entity selected.\n\nClick any 3D actor in the viewport or select from the scene hierarchy."),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_SECONDARY),
            ));
            return;
        };

        let Ok((name_opt, transform_opt, cc_opt, mi_opt, tpc_opt, obs_opt, tz_opt, az_opt, kp_opt, mesh_opt)) =
            entities_query.get(selected_entity)
        else {
            return;
        };

        let entity_name = name_opt.map(|n| n.as_str()).unwrap_or("Unnamed Actor");
        let active_field = active_edit.target_field;
        let active_buffer = &active_edit.buffer;

        // 1. Entity Overview Card
        inspector
            .spawn((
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
            ))
            .with_children(|info| {
                info.spawn((
                    Text::new(format!("Entity: {:?}", selected_entity)),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_ACCENT),
                ));

                let name_field = EditablePropertyField::EntityName(selected_entity);
                spawn_editable_text_row(
                    info,
                    "Name",
                    entity_name,
                    name_field,
                    active_field == Some(name_field),
                    active_buffer,
                );
            });

        // 2. Transform Component
        if let Some(transform) = transform_opt {
            spawn_component_box(inspector, "Transform", |section| {
                // Translation
                spawn_editable_vec3_row(
                    section,
                    "Position",
                    transform.translation,
                    active_field,
                    active_buffer,
                    EditablePropertyField::TranslationX(selected_entity),
                    EditablePropertyField::TranslationY(selected_entity),
                    EditablePropertyField::TranslationZ(selected_entity),
                );

                // Rotation Euler
                spawn_editable_euler_row(
                    section,
                    selected_entity,
                    transform.rotation,
                    active_field,
                    active_buffer,
                );

                // Scale
                spawn_editable_vec3_row(
                    section,
                    "Scale",
                    transform.scale,
                    active_field,
                    active_buffer,
                    EditablePropertyField::ScaleX(selected_entity),
                    EditablePropertyField::ScaleY(selected_entity),
                    EditablePropertyField::ScaleZ(selected_entity),
                );
            });
        }

        // 3. Character Controller Component
        if let Some(cc) = cc_opt {
            spawn_component_box(inspector, "CharacterController", |section| {
                let f_walk = EditablePropertyField::WalkSpeed(selected_entity);
                spawn_editable_float_row(section, "Walk Speed", cc.walk_speed, f_walk, active_field == Some(f_walk), active_buffer);

                let f_sprint = EditablePropertyField::SprintSpeed(selected_entity);
                spawn_editable_float_row(section, "Sprint Speed", cc.sprint_speed, f_sprint, active_field == Some(f_sprint), active_buffer);

                let f_accel = EditablePropertyField::Acceleration(selected_entity);
                spawn_editable_float_row(section, "Acceleration", cc.acceleration, f_accel, active_field == Some(f_accel), active_buffer);

                let f_jump = EditablePropertyField::JumpImpulse(selected_entity);
                spawn_editable_float_row(section, "Jump Impulse", cc.jump_impulse, f_jump, active_field == Some(f_jump), active_buffer);

                let f_grav = EditablePropertyField::Gravity(selected_entity);
                spawn_editable_float_row(section, "Gravity", cc.gravity, f_grav, active_field == Some(f_grav), active_buffer);

                spawn_interactive_bool_row(
                    section,
                    "Is Grounded",
                    cc.is_grounded,
                    EditablePropertyField::ToggleGrounded(selected_entity),
                );

                let f_height = EditablePropertyField::Height(selected_entity);
                spawn_editable_float_row(section, "Height", cc.height, f_height, active_field == Some(f_height), active_buffer);

                let f_rad = EditablePropertyField::Radius(selected_entity);
                spawn_editable_float_row(section, "Radius", cc.radius, f_rad, active_field == Some(f_rad), active_buffer);

                let f_step = EditablePropertyField::MaxStepHeight(selected_entity);
                spawn_editable_float_row(section, "Max Step Height", cc.max_step_height, f_step, active_field == Some(f_step), active_buffer);
            });
        }

        // 4. Movement Intent Component
        if let Some(mi) = mi_opt {
            spawn_component_box(inspector, "MovementIntent", |section| {
                spawn_read_only_text_row(section, "Direction", &format!("{:.2}, {:.2}, {:.2}", mi.direction.x, mi.direction.y, mi.direction.z));
                spawn_interactive_bool_row(
                    section,
                    "Is Sprinting",
                    mi.is_sprinting,
                    EditablePropertyField::ToggleSprinting(selected_entity),
                );
            });
        }

        // 5. Third Person Camera Component
        if let Some(tpc) = tpc_opt {
            spawn_component_box(inspector, "ThirdPersonCamera", |section| {
                let f_dist = EditablePropertyField::CameraDistance(selected_entity);
                spawn_editable_float_row(section, "Distance", tpc.distance, f_dist, active_field == Some(f_dist), active_buffer);

                let f_pitch = EditablePropertyField::CameraPitch(selected_entity);
                spawn_editable_float_row(section, "Pitch (rad)", tpc.pitch, f_pitch, active_field == Some(f_pitch), active_buffer);

                let f_yaw = EditablePropertyField::CameraYaw(selected_entity);
                spawn_editable_float_row(section, "Yaw (rad)", tpc.yaw, f_yaw, active_field == Some(f_yaw), active_buffer);

                let f_zoom = EditablePropertyField::CameraZoomSpeed(selected_entity);
                spawn_editable_float_row(section, "Zoom Speed", tpc.zoom_speed, f_zoom, active_field == Some(f_zoom), active_buffer);

                spawn_interactive_bool_row(
                    section,
                    "Is Active",
                    tpc.is_active,
                    EditablePropertyField::ToggleCameraActive(selected_entity),
                );
                spawn_interactive_bool_row(
                    section,
                    "Cursor Locked",
                    tpc.cursor_locked,
                    EditablePropertyField::ToggleCameraLock(selected_entity),
                );
            });
        }

        // 6. Static Obstacle Component
        if let Some(obs) = obs_opt {
            spawn_component_box(inspector, "StaticObstacle", |section| {
                spawn_editable_vec3_row(
                    section,
                    "Half Extents",
                    obs.half_extents,
                    active_field,
                    active_buffer,
                    EditablePropertyField::ObstacleHalfX(selected_entity),
                    EditablePropertyField::ObstacleHalfY(selected_entity),
                    EditablePropertyField::ObstacleHalfZ(selected_entity),
                );
            });
        }

        // 7. Trigger Zone Component
        if let Some(tz) = tz_opt {
            spawn_component_box(inspector, "TriggerZone", |section| {
                spawn_read_only_text_row(section, "Zone Type", &format!("{:?}", tz.zone_type));
                spawn_interactive_bool_row(
                    section,
                    "Is Triggered",
                    tz.is_triggered,
                    EditablePropertyField::ToggleTriggerState(selected_entity),
                );
                spawn_editable_vec3_row(
                    section,
                    "Half Extents",
                    tz.half_extents,
                    active_field,
                    active_buffer,
                    EditablePropertyField::TriggerHalfX(selected_entity),
                    EditablePropertyField::TriggerHalfY(selected_entity),
                    EditablePropertyField::TriggerHalfZ(selected_entity),
                );
            });
        }

        // 8. Audio Ambience Zone Component
        if let Some(az) = az_opt {
            spawn_component_box(inspector, "AudioAmbienceZone", |section| {
                let f_name = EditablePropertyField::AudioName(selected_entity);
                spawn_editable_text_row(section, "Track Name", &az.ambience_name, f_name, active_field == Some(f_name), active_buffer);

                let f_rad = EditablePropertyField::AudioRadius(selected_entity);
                spawn_editable_float_row(section, "Radius (m)", az.radius, f_rad, active_field == Some(f_rad), active_buffer);

                let f_vol = EditablePropertyField::AudioVolume(selected_entity);
                spawn_editable_float_row(section, "Volume (0-1)", az.volume, f_vol, active_field == Some(f_vol), active_buffer);
            });
        }

        // 9. Kill Plane Component
        if let Some(kp) = kp_opt {
            spawn_component_box(inspector, "KillPlane", |section| {
                let f_hx = EditablePropertyField::KillPlaneHalfX(selected_entity);
                spawn_editable_float_row(section, "Half Size X", kp.half_size.x, f_hx, active_field == Some(f_hx), active_buffer);

                let f_hz = EditablePropertyField::KillPlaneHalfZ(selected_entity);
                spawn_editable_float_row(section, "Half Size Z", kp.half_size.y, f_hz, active_field == Some(f_hz), active_buffer);

                spawn_read_only_text_row(section, "Respawn Point", &format!("{:.1}, {:.1}, {:.1}", kp.respawn_point.x, kp.respawn_point.y, kp.respawn_point.z));
            });
        }

        // 10. Mesh Component
        if mesh_opt.is_some() {
            spawn_component_box(inspector, "Mesh3d", |section| {
                spawn_read_only_text_row(section, "Geometry", "Attached 3D Asset");
            });
        }
    });
}
