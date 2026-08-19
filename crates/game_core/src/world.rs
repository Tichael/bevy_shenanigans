use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_world)
            .add_systems(
                Update,
                (
                    handle_trigger_zone_overlaps,
                    handle_kill_plane_collisions,
                )
                    .run_if(|sim: Res<crate::GameSimulationState>| sim.0),
            );
    }
}

/// Tag component for collidable static blocks in the blocked map.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct StaticObstacle {
    pub half_extents: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Reflect, Default)]
pub enum TriggerZoneType {
    #[default]
    PlayerEnter,
    Checkpoint,
    EventHook,
}

/// Dedicated spatial trigger volume for game logic, encounter zones, or checkpoints.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct TriggerZone {
    pub half_extents: Vec3,
    pub zone_type: TriggerZoneType,
    pub is_triggered: bool,
}

impl Default for TriggerZone {
    fn default() -> Self {
        Self {
            half_extents: Vec3::new(2.0, 2.0, 2.0),
            zone_type: TriggerZoneType::PlayerEnter,
            is_triggered: false,
        }
    }
}

/// Spatial audio ambience zone defining ambient playback within a radius.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct AudioAmbienceZone {
    pub radius: f32,
    pub ambience_name: String,
    pub volume: f32,
}

impl Default for AudioAmbienceZone {
    fn default() -> Self {
        Self {
            radius: 8.0,
            ambience_name: "Wind_Ambience".into(),
            volume: 0.8,
        }
    }
}

/// Hazard kill plane that resets falling players to a designated respawn point.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct KillPlane {
    pub half_size: Vec2,
    pub respawn_point: Vec3,
}

impl Default for KillPlane {
    fn default() -> Self {
        Self {
            half_size: Vec2::new(100.0, 100.0),
            respawn_point: Vec3::new(0.0, 1.0, 0.0),
        }
    }
}

fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // 1. Ambient & Directional Lighting
    commands.spawn((
        Name::new("Directional Sun Light"),
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: 10_000.0,
            ..default()
        },
        Transform::from_xyz(15.0, 30.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Materials
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.28, 0.32),
        perceptual_roughness: 0.9,
        ..default()
    });

    let block_materials = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.45, 0.25), // Warm Orange
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.65, 0.85), // Cyan / Blue
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.75, 0.45), // Sage Green
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.65, 0.35), // Sand / Yellow
            perceptual_roughness: 0.7,
            ..default()
        }),
    ];

    // 2. Main Ground Plane (60x60)
    let ground_size = 60.0;
    let ground_thickness = 1.0;
    commands.spawn((
        Name::new("Ground Plane (60x60)"),
        Mesh3d(meshes.add(Cuboid::new(ground_size, ground_thickness, ground_size))),
        MeshMaterial3d(ground_material),
        Transform::from_xyz(0.0, -ground_thickness / 2.0, 0.0),
        StaticObstacle {
            half_extents: Vec3::new(ground_size / 2.0, ground_thickness / 2.0, ground_size / 2.0),
        },
    ));

    // 3. Blocked structures for testing movement, climbing, jumping, and line of sight
    let block_configs = [
        // Stepped staircase / platforms
        ("Staircase Step 1", Vec3::new(6.0, 0.5, 6.0), Vec3::new(4.0, 1.0, 4.0), 0),
        ("Staircase Step 2", Vec3::new(6.0, 1.5, 10.0), Vec3::new(4.0, 3.0, 4.0), 1),
        ("Staircase Step 3", Vec3::new(6.0, 3.0, 14.0), Vec3::new(4.0, 6.0, 4.0), 2),
        ("Staircase Step 4", Vec3::new(6.0, 4.5, 18.0), Vec3::new(4.0, 9.0, 4.0), 3),
        
        // Tall pillars / obstacles to weave through
        ("Obstacle Pillar A", Vec3::new(-8.0, 3.0, -8.0), Vec3::new(2.0, 6.0, 2.0), 0),
        ("Obstacle Pillar B", Vec3::new(-12.0, 4.0, -5.0), Vec3::new(2.0, 8.0, 2.0), 1),
        ("Obstacle Pillar C", Vec3::new(-5.0, 2.5, -12.0), Vec3::new(2.0, 5.0, 2.0), 2),
        
        // Low parkour blocks & hurdles
        ("Parkour Hurdle 1", Vec3::new(-10.0, 0.5, 8.0), Vec3::new(6.0, 1.0, 2.0), 3),
        ("Parkour Hurdle 2", Vec3::new(-10.0, 1.0, 12.0), Vec3::new(6.0, 2.0, 2.0), 0),
        ("Parkour Hurdle 3", Vec3::new(-10.0, 1.5, 16.0), Vec3::new(6.0, 3.0, 2.0), 1),

        // Large raised arena / overlook
        ("Overlook Arena Platform", Vec3::new(16.0, 2.0, -10.0), Vec3::new(12.0, 4.0, 12.0), 2),

        // Perimeter barrier walls
        ("Barrier Wall North", Vec3::new(0.0, 1.5, 30.0), Vec3::new(60.0, 3.0, 1.0), 0),
        ("Barrier Wall South", Vec3::new(0.0, 1.5, -30.0), Vec3::new(60.0, 3.0, 1.0), 0),
        ("Barrier Wall East", Vec3::new(30.0, 1.5, 0.0), Vec3::new(1.0, 3.0, 60.0), 0),
        ("Barrier Wall West", Vec3::new(-30.0, 1.5, 0.0), Vec3::new(1.0, 3.0, 60.0), 0),
    ];

    for (name, pos, size, mat_idx) in block_configs {
        commands.spawn((
            Name::new(name),
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
            MeshMaterial3d(block_materials[mat_idx % block_materials.len()].clone()),
            Transform::from_translation(pos),
            StaticObstacle {
                half_extents: size / 2.0,
            },
        ));
    }
}

fn handle_trigger_zone_overlaps(
    player_query: Query<&Transform, With<crate::player::Player>>,
    mut trigger_query: Query<(Entity, &Transform, &mut TriggerZone)>,
) {
    let Ok(player_tf) = player_query.single() else { return };
    let player_pos = player_tf.translation;

    for (_entity, zone_tf, mut zone) in &mut trigger_query {
        let zone_pos = zone_tf.translation;
        let extents = zone.half_extents;

        let is_inside = (player_pos.x - zone_pos.x).abs() <= extents.x
            && (player_pos.y - zone_pos.y).abs() <= extents.y
            && (player_pos.z - zone_pos.z).abs() <= extents.z;

        if is_inside && !zone.is_triggered {
            zone.is_triggered = true;
            log::info!("[TriggerZone] Activated {:?}", zone.zone_type);
        } else if !is_inside && zone.is_triggered && zone.zone_type == TriggerZoneType::PlayerEnter {
            zone.is_triggered = false;
        }
    }
}

fn handle_kill_plane_collisions(
    mut player_query: Query<(&mut Transform, &mut crate::player::CharacterController), With<crate::player::Player>>,
    kill_query: Query<(&Transform, &KillPlane), Without<crate::player::Player>>,
) {
    let Ok((mut player_tf, mut cc)) = player_query.single_mut() else { return };
    let player_pos = player_tf.translation;

    for (plane_tf, kill_plane) in &kill_query {
        let plane_y = plane_tf.translation.y;
        let plane_pos = plane_tf.translation;

        let within_xz = (player_pos.x - plane_pos.x).abs() <= kill_plane.half_size.x
            && (player_pos.z - plane_pos.z).abs() <= kill_plane.half_size.y;

        if within_xz && player_pos.y <= plane_y {
            log::warn!("[KillPlane] Player fell into kill plane! Respawning at {:?}", kill_plane.respawn_point);
            player_tf.translation = kill_plane.respawn_point;
            cc.velocity = Vec3::ZERO;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::{CharacterController, Player};
    use crate::GameSimulationState;

    #[test]
    fn test_trigger_zone_overlap() {
        let mut app = App::new();
        app.insert_resource(GameSimulationState(true));
        app.add_systems(Update, handle_trigger_zone_overlaps);

        let _player = app.world_mut().spawn((
            Player,
            Transform::from_xyz(2.0, 1.0, 2.0),
        )).id();

        let trigger = app.world_mut().spawn((
            Transform::from_xyz(0.0, 0.0, 0.0),
            TriggerZone {
                half_extents: Vec3::new(3.0, 3.0, 3.0),
                zone_type: TriggerZoneType::PlayerEnter,
                is_triggered: false,
            },
        )).id();

        app.update();

        let tz = app.world().get::<TriggerZone>(trigger).unwrap();
        assert!(tz.is_triggered);
    }

    #[test]
    fn test_kill_plane_respawn() {
        let mut app = App::new();
        app.insert_resource(GameSimulationState(true));
        app.add_systems(Update, handle_kill_plane_collisions);

        let player = app.world_mut().spawn((
            Player,
            Transform::from_xyz(0.0, -10.0, 0.0),
            CharacterController {
                velocity: Vec3::new(0.0, -15.0, 0.0),
                ..default()
            },
        )).id();

        let _kill_plane = app.world_mut().spawn((
            Transform::from_xyz(0.0, -5.0, 0.0),
            KillPlane {
                half_size: Vec2::new(50.0, 50.0),
                respawn_point: Vec3::new(0.0, 2.0, 0.0),
            },
        )).id();

        app.update();

        let tf = app.world().get::<Transform>(player).unwrap();
        let cc = app.world().get::<CharacterController>(player).unwrap();

        assert_eq!(tf.translation, Vec3::new(0.0, 2.0, 0.0));
        assert_eq!(cc.velocity, Vec3::ZERO);
    }
}
