use bevy::prelude::*;
use game_core::{AudioAmbienceZone, CharacterController, KillPlane, StaticObstacle, ThirdPersonCamera, TriggerZone};

use crate::commands::EditorCommand;
use crate::ui::inspector::EditablePropertyField;

/// Represents a typed property value for undo/redo restoration.
#[derive(Debug, Clone, PartialEq)]
pub enum PropertyValue {
    Float(f32),
    Bool(bool),
    String(String),
    #[allow(dead_code)]
    Vec3(Vec3),
}

/// Command recording property changes made in the Property Inspector.
#[derive(Debug, Clone)]
pub struct PropertyEditCommand {
    pub entity: Entity,
    pub field: EditablePropertyField,
    pub old_value: PropertyValue,
    pub new_value: PropertyValue,
    pub description: String,
}

impl PropertyEditCommand {
    pub fn new(
        entity: Entity,
        field: EditablePropertyField,
        old_value: PropertyValue,
        new_value: PropertyValue,
        description: impl Into<String>,
    ) -> Self {
        Self {
            entity,
            field,
            old_value,
            new_value,
            description: description.into(),
        }
    }

    fn apply_value(&self, world: &mut World, value: &PropertyValue) -> Result<(), String> {
        let mut entity_mut = world.get_entity_mut(self.entity).map_err(|_| {
            format!("PropertyEditCommand: Entity {:?} not found", self.entity)
        })?;

        match (self.field, value) {
            (EditablePropertyField::EntityName(_), PropertyValue::String(s)) => {
                if let Some(mut name) = entity_mut.get_mut::<Name>() {
                    *name = Name::new(s.clone());
                }
            }
            (EditablePropertyField::TranslationX(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.translation.x = *f;
                }
            }
            (EditablePropertyField::TranslationY(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.translation.y = *f;
                }
            }
            (EditablePropertyField::TranslationZ(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.translation.z = *f;
                }
            }
            (EditablePropertyField::RotationPitch(_), PropertyValue::Float(deg)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    let (y, _, r) = tf.rotation.to_euler(EulerRot::YXZ);
                    tf.rotation = Quat::from_euler(EulerRot::YXZ, y, deg.to_radians(), r);
                }
            }
            (EditablePropertyField::RotationYaw(_), PropertyValue::Float(deg)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    let (_, p, r) = tf.rotation.to_euler(EulerRot::YXZ);
                    tf.rotation = Quat::from_euler(EulerRot::YXZ, deg.to_radians(), p, r);
                }
            }
            (EditablePropertyField::RotationRoll(_), PropertyValue::Float(deg)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    let (y, p, _) = tf.rotation.to_euler(EulerRot::YXZ);
                    tf.rotation = Quat::from_euler(EulerRot::YXZ, y, p, deg.to_radians());
                }
            }
            (EditablePropertyField::ScaleX(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.scale.x = (*f).max(0.01);
                }
            }
            (EditablePropertyField::ScaleY(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.scale.y = (*f).max(0.01);
                }
            }
            (EditablePropertyField::ScaleZ(_), PropertyValue::Float(f)) => {
                if let Some(mut tf) = entity_mut.get_mut::<Transform>() {
                    tf.scale.z = (*f).max(0.01);
                }
            }
            (EditablePropertyField::WalkSpeed(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.walk_speed = (*f).max(0.0);
                }
            }
            (EditablePropertyField::SprintSpeed(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.sprint_speed = (*f).max(0.0);
                }
            }
            (EditablePropertyField::Acceleration(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.acceleration = (*f).max(1.0);
                }
            }
            (EditablePropertyField::JumpImpulse(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.jump_impulse = (*f).max(0.0);
                }
            }
            (EditablePropertyField::Gravity(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.gravity = (*f).max(0.0);
                }
            }
            (EditablePropertyField::Height(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.height = (*f).max(0.1);
                }
            }
            (EditablePropertyField::Radius(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.radius = (*f).max(0.05);
                }
            }
            (EditablePropertyField::MaxStepHeight(_), PropertyValue::Float(f)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.max_step_height = (*f).max(0.0);
                }
            }
            (EditablePropertyField::CameraDistance(_), PropertyValue::Float(f)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.distance = f.clamp(tpc.min_distance, tpc.max_distance);
                }
            }
            (EditablePropertyField::CameraPitch(_), PropertyValue::Float(f)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.pitch = f.clamp(tpc.min_pitch, tpc.max_pitch);
                }
            }
            (EditablePropertyField::CameraYaw(_), PropertyValue::Float(f)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.yaw = *f;
                }
            }
            (EditablePropertyField::CameraZoomSpeed(_), PropertyValue::Float(f)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.zoom_speed = (*f).max(0.1);
                }
            }
            (EditablePropertyField::ObstacleHalfX(_), PropertyValue::Float(f)) => {
                if let Some(mut obs) = entity_mut.get_mut::<StaticObstacle>() {
                    obs.half_extents.x = (*f).max(0.05);
                }
            }
            (EditablePropertyField::ObstacleHalfY(_), PropertyValue::Float(f)) => {
                if let Some(mut obs) = entity_mut.get_mut::<StaticObstacle>() {
                    obs.half_extents.y = (*f).max(0.05);
                }
            }
            (EditablePropertyField::ObstacleHalfZ(_), PropertyValue::Float(f)) => {
                if let Some(mut obs) = entity_mut.get_mut::<StaticObstacle>() {
                    obs.half_extents.z = (*f).max(0.05);
                }
            }
            (EditablePropertyField::ToggleGrounded(_), PropertyValue::Bool(b)) => {
                if let Some(mut cc) = entity_mut.get_mut::<CharacterController>() {
                    cc.is_grounded = *b;
                }
            }
            (EditablePropertyField::ToggleCameraActive(_), PropertyValue::Bool(b)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.is_active = *b;
                }
            }
            (EditablePropertyField::ToggleCameraLock(_), PropertyValue::Bool(b)) => {
                if let Some(mut tpc) = entity_mut.get_mut::<ThirdPersonCamera>() {
                    tpc.cursor_locked = *b;
                }
            }
            (EditablePropertyField::TriggerHalfX(_), PropertyValue::Float(f)) => {
                if let Some(mut tz) = entity_mut.get_mut::<TriggerZone>() {
                    tz.half_extents.x = (*f).max(0.1);
                }
            }
            (EditablePropertyField::TriggerHalfY(_), PropertyValue::Float(f)) => {
                if let Some(mut tz) = entity_mut.get_mut::<TriggerZone>() {
                    tz.half_extents.y = (*f).max(0.1);
                }
            }
            (EditablePropertyField::TriggerHalfZ(_), PropertyValue::Float(f)) => {
                if let Some(mut tz) = entity_mut.get_mut::<TriggerZone>() {
                    tz.half_extents.z = (*f).max(0.1);
                }
            }
            (EditablePropertyField::AudioRadius(_), PropertyValue::Float(f)) => {
                if let Some(mut az) = entity_mut.get_mut::<AudioAmbienceZone>() {
                    az.radius = (*f).max(0.5);
                }
            }
            (EditablePropertyField::AudioVolume(_), PropertyValue::Float(f)) => {
                if let Some(mut az) = entity_mut.get_mut::<AudioAmbienceZone>() {
                    az.volume = f.clamp(0.0, 1.0);
                }
            }
            (EditablePropertyField::AudioName(_), PropertyValue::String(s)) => {
                if let Some(mut az) = entity_mut.get_mut::<AudioAmbienceZone>() {
                    az.ambience_name = s.clone();
                }
            }
            (EditablePropertyField::KillPlaneHalfX(_), PropertyValue::Float(f)) => {
                if let Some(mut kp) = entity_mut.get_mut::<KillPlane>() {
                    kp.half_size.x = (*f).max(1.0);
                }
            }
            (EditablePropertyField::KillPlaneHalfZ(_), PropertyValue::Float(f)) => {
                if let Some(mut kp) = entity_mut.get_mut::<KillPlane>() {
                    kp.half_size.y = (*f).max(1.0);
                }
            }
            _ => return Err(format!("PropertyEditCommand: Unhandled field/value pair: {:?}", self.field)),
        }

        Ok(())
    }
}

impl EditorCommand for PropertyEditCommand {
    fn name(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, world: &mut World) -> Result<(), String> {
        self.apply_value(world, &self.new_value)
    }

    fn undo(&mut self, world: &mut World) -> Result<(), String> {
        self.apply_value(world, &self.old_value)
    }
}
