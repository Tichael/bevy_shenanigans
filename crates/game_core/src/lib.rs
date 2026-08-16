use bevy::prelude::*;

pub mod camera;
pub mod player;
pub mod world;

pub use camera::{CameraPlugin, ThirdPersonCamera};
pub use player::{CharacterController, MovementIntent, Player, PlayerPlugin};
pub use world::{StaticObstacle, WorldPlugin};

/// Core gameplay plugin bundling all game logic, components, and reflection registration.
pub struct GameCorePlugin;

impl Plugin for GameCorePlugin {
    fn build(&self, app: &mut App) {
        app.register_type::<Player>()
            .register_type::<MovementIntent>()
            .register_type::<CharacterController>()
            .register_type::<ThirdPersonCamera>()
            .register_type::<StaticObstacle>()
            .add_plugins((WorldPlugin, PlayerPlugin, CameraPlugin));
    }
}
