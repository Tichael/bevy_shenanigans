use bevy::prelude::*;
use uuid::Uuid;

/// References a Source Entity template file (`assets/entities/*.entity.bsn`).
/// Used by Instanced Entities placed in a level to inherit properties from a base prefab.
#[derive(Component, Debug, Clone, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct SourceEntityRef(pub String);

impl SourceEntityRef {
    pub fn new(path: impl Into<String>) -> Self {
        Self(path.into())
    }
}

/// Persistent unique identifier assigned to authored entities.
/// Preserves cross-entity references and undo/redo identity across sessions.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect)]
#[reflect(Component)]
pub struct EntityGuid(pub Uuid);

impl EntityGuid {
    pub fn generate() -> Self {
        Self(Uuid::new_v4())
    }
}

impl Default for EntityGuid {
    fn default() -> Self {
        Self::generate()
    }
}

/// Associates an entity with a specific discrete level layer (`.layer.bsn`).
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct InLayer(pub Entity);

/// Tags an entity as authoring/editor-only (gizmos, wireframes, debug cameras).
/// Stripped by `game_builder` during release builds.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq, Default, Reflect)]
#[reflect(Component)]
pub struct EditorOnly;
