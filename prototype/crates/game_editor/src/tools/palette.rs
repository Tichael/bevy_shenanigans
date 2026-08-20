use bevy::gizmos::prelude::TransformGizmoFocus;
use bevy::prelude::*;
use game_core::{AudioAmbienceZone, KillPlane, StaticObstacle, TriggerZone, TriggerZoneType};

use crate::commands::{CommandQueue, EntityFullSnapshot, SpawnEntityCommand};
use crate::selection::SelectedEntity;
use crate::viewport::EditorViewportCamera;

/// Action requesting spawning of a greybox primitive or spatial volume.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnPrimitiveEvent {
    Cuboid,
    Sphere,
    Cylinder,
    Capsule,
    Plane,
    TriggerZone,
    AudioZone,
    KillPlane,
}

/// Resource queue for requested primitive spawns.
#[derive(Resource, Default)]
pub struct PendingPrimitiveSpawns(pub Vec<SpawnPrimitiveEvent>);

impl PendingPrimitiveSpawns {
    pub fn spawn(&mut self, event: SpawnPrimitiveEvent) {
        self.0.push(event);
    }
}

pub struct PalettePlugin;

impl Plugin for PalettePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<PendingPrimitiveSpawns>()
            .add_systems(Update, handle_spawn_primitive_events);
    }
}

fn handle_spawn_primitive_events(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut pending_spawns: ResMut<PendingPrimitiveSpawns>,
    mut selected: ResMut<SelectedEntity>,
    camera_query: Query<&GlobalTransform, With<EditorViewportCamera>>,
    mut command_queue: ResMut<CommandQueue>,
) {
    if pending_spawns.0.is_empty() {
        return;
    }

    let spawn_events: Vec<SpawnPrimitiveEvent> = pending_spawns.0.drain(..).collect();

    let spawn_pos = if let Ok(cam_gt) = camera_query.single() {
        let forward = cam_gt.forward();
        let target = cam_gt.translation() + forward * 8.0;
        // Snap to clean 0.5m coordinates for tidy level blockouts
        Vec3::new(
            (target.x * 2.0).round() / 2.0,
            (target.y * 2.0).round().max(1.0) / 2.0,
            (target.z * 2.0).round() / 2.0,
        )
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };

    for event in spawn_events {
        let (entity, snapshot, desc) = match event {
            SpawnPrimitiveEvent::Cuboid => {
                let size = Vec3::new(2.0, 2.0, 2.0);
                let mesh_handle = meshes.add(Cuboid::new(size.x, size.y, size.z));
                let mat_handle = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.72, 0.74, 0.78),
                    perceptual_roughness: 0.8,
                    ..default()
                });
                let obstacle = StaticObstacle { half_extents: size / 2.0 };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Greybox Cuboid"),
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(mat_handle.clone()),
                    transform,
                    obstacle.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Greybox Cuboid".into()),
                    transform,
                    mesh: Some(mesh_handle),
                    material: Some(mat_handle),
                    obstacle: Some(obstacle),
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn Cuboid")
            }

            SpawnPrimitiveEvent::Sphere => {
                let radius = 1.0;
                let mesh_handle = meshes.add(Sphere::new(radius));
                let mat_handle = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.3, 0.7, 0.88),
                    perceptual_roughness: 0.6,
                    ..default()
                });
                let obstacle = StaticObstacle { half_extents: Vec3::splat(radius) };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Greybox Sphere"),
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(mat_handle.clone()),
                    transform,
                    obstacle.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Greybox Sphere".into()),
                    transform,
                    mesh: Some(mesh_handle),
                    material: Some(mat_handle),
                    obstacle: Some(obstacle),
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn Sphere")
            }

            SpawnPrimitiveEvent::Cylinder => {
                let radius = 1.0;
                let height = 2.5;
                let mesh_handle = meshes.add(Cylinder::new(radius, height));
                let mat_handle = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.9, 0.58, 0.28),
                    perceptual_roughness: 0.7,
                    ..default()
                });
                let obstacle = StaticObstacle { half_extents: Vec3::new(radius, height / 2.0, radius) };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Greybox Cylinder"),
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(mat_handle.clone()),
                    transform,
                    obstacle.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Greybox Cylinder".into()),
                    transform,
                    mesh: Some(mesh_handle),
                    material: Some(mat_handle),
                    obstacle: Some(obstacle),
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn Cylinder")
            }

            SpawnPrimitiveEvent::Capsule => {
                let radius = 0.5;
                let length = 1.5;
                let mesh_handle = meshes.add(Capsule3d::new(radius, length));
                let mat_handle = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.4, 0.8, 0.45),
                    perceptual_roughness: 0.7,
                    ..default()
                });
                let obstacle = StaticObstacle { half_extents: Vec3::new(radius, (length + radius * 2.0) / 2.0, radius) };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Greybox Capsule"),
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(mat_handle.clone()),
                    transform,
                    obstacle.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Greybox Capsule".into()),
                    transform,
                    mesh: Some(mesh_handle),
                    material: Some(mat_handle),
                    obstacle: Some(obstacle),
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn Capsule")
            }

            SpawnPrimitiveEvent::Plane => {
                let size = Vec3::new(12.0, 0.2, 12.0);
                let mesh_handle = meshes.add(Cuboid::new(size.x, size.y, size.z));
                let mat_handle = materials.add(StandardMaterial {
                    base_color: Color::srgb(0.48, 0.5, 0.55),
                    perceptual_roughness: 0.9,
                    ..default()
                });
                let obstacle = StaticObstacle { half_extents: size / 2.0 };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Greybox Floor Plane"),
                    Mesh3d(mesh_handle.clone()),
                    MeshMaterial3d(mat_handle.clone()),
                    transform,
                    obstacle.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Greybox Floor Plane".into()),
                    transform,
                    mesh: Some(mesh_handle),
                    material: Some(mat_handle),
                    obstacle: Some(obstacle),
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn Plane")
            }

            SpawnPrimitiveEvent::TriggerZone => {
                let tz = TriggerZone {
                    half_extents: Vec3::new(3.0, 2.0, 3.0),
                    zone_type: TriggerZoneType::PlayerEnter,
                    is_triggered: false,
                };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Trigger Zone Volume"),
                    transform,
                    tz.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Trigger Zone Volume".into()),
                    transform,
                    mesh: None,
                    material: None,
                    obstacle: None,
                    trigger_zone: Some(tz),
                    audio_zone: None,
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn TriggerZone")
            }

            SpawnPrimitiveEvent::AudioZone => {
                let az = AudioAmbienceZone {
                    radius: 10.0,
                    ambience_name: "Cave_Wind_Loop".into(),
                    volume: 0.75,
                };
                let transform = Transform::from_translation(spawn_pos);

                let entity = commands.spawn((
                    Name::new("Audio Ambience Zone"),
                    transform,
                    az.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Audio Ambience Zone".into()),
                    transform,
                    mesh: None,
                    material: None,
                    obstacle: None,
                    trigger_zone: None,
                    audio_zone: Some(az),
                    kill_plane: None,
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn AudioZone")
            }

            SpawnPrimitiveEvent::KillPlane => {
                let kp = KillPlane {
                    half_size: Vec2::new(60.0, 60.0),
                    respawn_point: Vec3::new(0.0, 1.5, 0.0),
                };
                let transform = Transform::from_translation(Vec3::new(spawn_pos.x, -5.0, spawn_pos.z));

                let entity = commands.spawn((
                    Name::new("Kill Plane Boundary"),
                    transform,
                    kp.clone(),
                )).id();

                let snap = EntityFullSnapshot {
                    name: Some("Kill Plane Boundary".into()),
                    transform,
                    mesh: None,
                    material: None,
                    obstacle: None,
                    trigger_zone: None,
                    audio_zone: None,
                    kill_plane: Some(kp),
                    character_controller: None,
                    movement_intent: None,
                    third_person_camera: None,
                };
                (entity, snap, "Spawn KillPlane")
            }
        };

        // Select and highlight new entity
        if let Some(old_entity) = selected.0 {
            commands.entity(old_entity).remove::<TransformGizmoFocus>();
        }
        selected.0 = Some(entity);
        commands.entity(entity).insert(TransformGizmoFocus);

        // Record on Undo stack
        command_queue.push(Box::new(SpawnEntityCommand::new(
            entity,
            snapshot,
            desc,
        )));

        log::info!("[Palette] Spawned {:?} ({:?})", desc, entity);
    }
}
