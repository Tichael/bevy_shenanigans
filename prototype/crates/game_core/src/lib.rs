use bevy::prelude::*;

pub mod camera;
pub mod level;
pub mod player;
pub mod world;

pub use camera::{CameraPlugin, ThirdPersonCamera};
pub use level::{EditorOnly, EntityGuid, InLayer, SourceEntityRef};
pub use player::{CharacterController, MovementIntent, Player, PlayerPlugin};
pub use world::{AudioAmbienceZone, KillPlane, StaticObstacle, TriggerZone, TriggerZoneType, WorldPlugin};

/// Controls whether real-time gameplay physics and player input simulation are active.
/// In `game_launcher`, this is always `true`.
/// In `game_editor`, this is `false` during Editor Mode and `true` during Play Mode.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub struct GameSimulationState(pub bool);

impl Default for GameSimulationState {
    fn default() -> Self {
        Self(true)
    }
}

/// Core gameplay plugin bundling all game logic, components, and reflection registration.
pub struct GameCorePlugin;

impl Plugin for GameCorePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameSimulationState>()
            .register_type::<GameSimulationState>()
            .register_type::<Player>()
            .register_type::<MovementIntent>()
            .register_type::<CharacterController>()
            .register_type::<ThirdPersonCamera>()
            .register_type::<StaticObstacle>()
            .register_type::<TriggerZone>()
            .register_type::<TriggerZoneType>()
            .register_type::<AudioAmbienceZone>()
            .register_type::<KillPlane>()
            .register_type::<SourceEntityRef>()
            .register_type::<EntityGuid>()
            .register_type::<InLayer>()
            .register_type::<EditorOnly>()
            .add_plugins((WorldPlugin, PlayerPlugin, CameraPlugin));
    }
}

