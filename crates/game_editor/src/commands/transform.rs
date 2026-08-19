use bevy::prelude::*;
use crate::commands::EditorCommand;

/// Command recording transform changes (gizmo translation, rotation, scaling, snapping).
#[derive(Debug, Clone)]
pub struct TransformCommand {
    pub entity: Entity,
    pub old_transform: Transform,
    pub new_transform: Transform,
    pub description: String,
}

impl TransformCommand {
    pub fn new(entity: Entity, old_transform: Transform, new_transform: Transform, description: impl Into<String>) -> Self {
        Self {
            entity,
            old_transform,
            new_transform,
            description: description.into(),
        }
    }
}

impl EditorCommand for TransformCommand {
    fn name(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, world: &mut World) -> Result<(), String> {
        let mut entity_mut = world.get_entity_mut(self.entity).map_err(|_| {
            format!("TransformCommand: Entity {:?} not found", self.entity)
        })?;

        if let Some(mut transform) = entity_mut.get_mut::<Transform>() {
            *transform = self.new_transform;
            Ok(())
        } else {
            Err(format!("TransformCommand: Entity {:?} has no Transform", self.entity))
        }
    }

    fn undo(&mut self, world: &mut World) -> Result<(), String> {
        let mut entity_mut = world.get_entity_mut(self.entity).map_err(|_| {
            format!("TransformCommand (undo): Entity {:?} not found", self.entity)
        })?;

        if let Some(mut transform) = entity_mut.get_mut::<Transform>() {
            *transform = self.old_transform;
            Ok(())
        } else {
            Err(format!("TransformCommand (undo): Entity {:?} has no Transform", self.entity))
        }
    }
}
