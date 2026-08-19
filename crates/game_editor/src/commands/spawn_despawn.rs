use bevy::gizmos::prelude::TransformGizmoFocus;
use bevy::prelude::*;
use game_core::{AudioAmbienceZone, CharacterController, KillPlane, MovementIntent, StaticObstacle, ThirdPersonCamera, TriggerZone};

use crate::commands::EditorCommand;
use crate::selection::SelectedEntity;

/// Complete snapshot of an entity's component state to support reliable spawning/despawning.
#[derive(Debug, Clone)]
pub struct EntityFullSnapshot {
    pub name: Option<String>,
    pub transform: Transform,
    pub mesh: Option<Handle<Mesh>>,
    pub material: Option<Handle<StandardMaterial>>,
    pub obstacle: Option<StaticObstacle>,
    pub trigger_zone: Option<TriggerZone>,
    pub audio_zone: Option<AudioAmbienceZone>,
    pub kill_plane: Option<KillPlane>,
    pub character_controller: Option<CharacterController>,
    pub movement_intent: Option<MovementIntent>,
    pub third_person_camera: Option<ThirdPersonCamera>,
}

impl EntityFullSnapshot {
    /// Captures a snapshot from an existing entity in the world.
    #[allow(dead_code)]
    pub fn from_world(world: &World, entity: Entity) -> Option<Self> {
        let entity_ref = world.get_entity(entity).ok()?;
        let transform = entity_ref.get::<Transform>().copied().unwrap_or_default();
        let name = entity_ref.get::<Name>().map(|n| n.as_str().to_string());
        let mesh = entity_ref.get::<Mesh3d>().map(|m| m.0.clone());
        let material = entity_ref.get::<MeshMaterial3d<StandardMaterial>>().map(|m| m.0.clone());
        let obstacle = entity_ref.get::<StaticObstacle>().cloned();
        let trigger_zone = entity_ref.get::<TriggerZone>().cloned();
        let audio_zone = entity_ref.get::<AudioAmbienceZone>().cloned();
        let kill_plane = entity_ref.get::<KillPlane>().cloned();
        let character_controller = entity_ref.get::<CharacterController>().cloned();
        let movement_intent = entity_ref.get::<MovementIntent>().cloned();
        let third_person_camera = entity_ref.get::<ThirdPersonCamera>().cloned();

        Some(Self {
            name,
            transform,
            mesh,
            material,
            obstacle,
            trigger_zone,
            audio_zone,
            kill_plane,
            character_controller,
            movement_intent,
            third_person_camera,
        })
    }

    /// Spawns this snapshot into the world as a new entity and returns the newly allocated Entity.
    pub fn spawn(&self, world: &mut World) -> Entity {
        let mut entity_mut = world.spawn(self.transform);

        if let Some(ref n) = self.name {
            entity_mut.insert(Name::new(n.clone()));
        }
        if let Some(ref m) = self.mesh {
            entity_mut.insert(Mesh3d(m.clone()));
        }
        if let Some(ref mat) = self.material {
            entity_mut.insert(MeshMaterial3d(mat.clone()));
        }
        if let Some(ref obs) = self.obstacle {
            entity_mut.insert(obs.clone());
        }
        if let Some(ref tz) = self.trigger_zone {
            entity_mut.insert(tz.clone());
        }
        if let Some(ref az) = self.audio_zone {
            entity_mut.insert(az.clone());
        }
        if let Some(ref kp) = self.kill_plane {
            entity_mut.insert(kp.clone());
        }
        if let Some(ref cc) = self.character_controller {
            entity_mut.insert(cc.clone());
        }
        if let Some(ref mi) = self.movement_intent {
            entity_mut.insert(mi.clone());
        }
        if let Some(ref tpc) = self.third_person_camera {
            entity_mut.insert(tpc.clone());
        }

        entity_mut.id()
    }
}

/// Command recording the creation / spawning of an entity.
#[derive(Debug, Clone)]
pub struct SpawnEntityCommand {
    pub entity: Option<Entity>,
    pub snapshot: EntityFullSnapshot,
    pub description: String,
}

impl SpawnEntityCommand {
    pub fn new(entity: Entity, snapshot: EntityFullSnapshot, description: impl Into<String>) -> Self {
        Self {
            entity: Some(entity),
            snapshot,
            description: description.into(),
        }
    }
}

impl EditorCommand for SpawnEntityCommand {
    fn name(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, world: &mut World) -> Result<(), String> {
        // Redo / Execute: if entity was despawned, respawn it
        if self.entity.is_none() || world.get_entity(self.entity.unwrap()).is_err() {
            let new_entity = self.snapshot.spawn(world);
            self.entity = Some(new_entity);

            // Select newly respawned entity
            if let Some(mut selected) = world.get_resource_mut::<SelectedEntity>() {
                selected.0 = Some(new_entity);
            }
            if let Ok(mut entity_mut) = world.get_entity_mut(new_entity) {
                entity_mut.insert(TransformGizmoFocus);
            }
        }
        Ok(())
    }

    fn undo(&mut self, world: &mut World) -> Result<(), String> {
        if let Some(entity) = self.entity.take() {
            if let Some(mut selected) = world.get_resource_mut::<SelectedEntity>()
                && selected.0 == Some(entity)
            {
                selected.0 = None;
            }
            world.despawn(entity);
        }
        Ok(())
    }
}

/// Command recording the deletion / despawning of an entity.
#[derive(Debug, Clone)]
pub struct DespawnEntityCommand {
    pub entity: Option<Entity>,
    pub snapshot: EntityFullSnapshot,
    pub description: String,
}

impl DespawnEntityCommand {
    pub fn new(entity: Entity, snapshot: EntityFullSnapshot, description: impl Into<String>) -> Self {
        Self {
            entity: Some(entity),
            snapshot,
            description: description.into(),
        }
    }
}

impl EditorCommand for DespawnEntityCommand {
    fn name(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, world: &mut World) -> Result<(), String> {
        if let Some(entity) = self.entity.take() {
            if let Some(mut selected) = world.get_resource_mut::<SelectedEntity>()
                && selected.0 == Some(entity)
            {
                selected.0 = None;
            }
            if world.get_entity(entity).is_ok() {
                world.despawn(entity);
            }
        }
        Ok(())
    }

    fn undo(&mut self, world: &mut World) -> Result<(), String> {
        let new_entity = self.snapshot.spawn(world);
        self.entity = Some(new_entity);

        if let Some(mut selected) = world.get_resource_mut::<SelectedEntity>() {
            selected.0 = Some(new_entity);
        }
        if let Ok(mut entity_mut) = world.get_entity_mut(new_entity) {
            entity_mut.insert(TransformGizmoFocus);
        }
        Ok(())
    }
}
