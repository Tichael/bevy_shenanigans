use bevy::gizmos::prelude::TransformGizmoFocus;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use game_core::{
    AudioAmbienceZone, CharacterController, EntityGuid, MovementIntent,
    SourceEntityRef, StaticObstacle, ThirdPersonCamera, TriggerZone, TriggerZoneType,
};
use uuid::Uuid;


use crate::commands::{CommandQueue, EntityFullSnapshot, SpawnEntityCommand};
use crate::pie::EditorSimulationMode;
use crate::selection::SelectedEntity;
use crate::ui::asset_browser::AssetType;
use crate::viewport::{EditorViewportCamera, EditorViewportImage, EditorViewportPanel};

/// Resource tracking the active dragged asset being placed into the 3D viewport.
#[derive(Resource, Default, Debug, Clone)]
pub struct DraggedAsset {
    pub asset_path: Option<String>,
    pub asset_name: Option<String>,
    pub asset_type: AssetType,
    pub is_dragging: bool,
    pub hover_world_pos: Option<Vec3>,
}

impl DraggedAsset {
    pub fn start_drag(&mut self, path: String, name: String, asset_type: AssetType) {
        self.asset_path = Some(path);
        self.asset_name = Some(name);
        self.asset_type = asset_type;
        self.is_dragging = true;
        self.hover_world_pos = None;
    }

    pub fn clear(&mut self) {
        self.asset_path = None;
        self.asset_name = None;
        self.asset_type = AssetType::Unknown;
        self.is_dragging = false;
        self.hover_world_pos = None;
    }
}

pub struct DragDropPlugin;

impl Plugin for DragDropPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<DraggedAsset>()
            .add_systems(
                Update,
                (
                    update_viewport_hover_raycast,
                    render_placement_ghost_gizmo,
                    handle_drag_drop_release,
                ),
            );
    }
}

/// Raycasts cursor position against scene colliders and ground plane while dragging an asset over the viewport.
#[allow(clippy::too_many_arguments)]
fn update_viewport_hover_raycast(
    mut dragged_asset: ResMut<DraggedAsset>,
    panel_query: Query<&RelativeCursorPosition, With<EditorViewportPanel>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorViewportCamera>>,
    viewport_image: Res<EditorViewportImage>,
    mut raycast: MeshRayCast,
    meshes_query: Query<Entity, With<Mesh3d>>,
) {
    if !dragged_asset.is_dragging {
        dragged_asset.hover_world_pos = None;
        return;
    }

    let Ok(rel_pos) = panel_query.single() else {
        dragged_asset.hover_world_pos = None;
        return;
    };

    if !rel_pos.cursor_over {
        dragged_asset.hover_world_pos = None;
        return;
    }

    let Some(norm) = rel_pos.normalized else {
        dragged_asset.hover_world_pos = None;
        return;
    };

    let Ok((camera, cam_gt)) = camera_query.single() else {
        dragged_asset.hover_world_pos = None;
        return;
    };

    let u = (norm.x + 0.5).clamp(0.0, 1.0);
    let v = (norm.y + 0.5).clamp(0.0, 1.0);

    let tex_x = u * viewport_image.current_size.x as f32;
    let tex_y = v * viewport_image.current_size.y as f32;

    let Ok(ray) = camera.viewport_to_world(cam_gt, Vec2::new(tex_x, tex_y)) else {
        dragged_asset.hover_world_pos = None;
        return;
    };

    let hits = raycast.cast_ray(ray, &MeshRayCastSettings::default());

    let mut hit_point: Option<Vec3> = None;
    for (hit_entity, hit_data) in hits {
        if meshes_query.contains(*hit_entity) {
            hit_point = Some(hit_data.point);
            break;
        }
    }

    // Fallback: intersect with Y=0.0 ground plane if no direct mesh was hit
    let final_pos = if let Some(pt) = hit_point {
        pt
    } else {
        let dir = ray.direction.as_vec3();
        let origin = ray.origin;
        if dir.y.abs() > 0.001 {
            let t = -origin.y / dir.y;
            if t > 0.0 {
                origin + dir * t
            } else {
                origin + dir * 10.0
            }
        } else {
            origin + dir * 10.0
        }
    };

    // Snap to 0.5m coordinates for tidy level alignment
    dragged_asset.hover_world_pos = Some(Vec3::new(
        (final_pos.x * 2.0).round() / 2.0,
        (final_pos.y * 2.0).round().max(0.0) / 2.0,
        (final_pos.z * 2.0).round() / 2.0,
    ));
}

/// Renders a dynamic wireframe ghost preview at the raycast hit point while dragging an asset.
fn render_placement_ghost_gizmo(
    dragged_asset: Res<DraggedAsset>,
    mut gizmos: Gizmos,
) {
    if !dragged_asset.is_dragging {
        return;
    }

    let Some(pos) = dragged_asset.hover_world_pos else {
        return;
    };

    let ghost_color = Color::srgb(0.2, 0.8, 1.0);
    let floor_color = Color::srgba(0.2, 0.8, 1.0, 0.4);

    // Bounding Box ghost
    gizmos.primitive_3d(
        &Cuboid::new(1.0, 2.0, 1.0),
        Isometry3d::new(pos + Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY),
        ghost_color,
    );


    // Ground Target Circle indicator
    gizmos.circle(
        Isometry3d::new(pos + Vec3::new(0.0, 0.05, 0.0), Quat::from_rotation_x(std::f32::consts::FRAC_PI_2)),
        1.2,
        floor_color,
    );
}

/// Spawns the instanced entity at the raycast hit point upon mouse button release over the 3D viewport.
#[allow(clippy::too_many_arguments)]
fn handle_drag_drop_release(
    mouse_button: Res<ButtonInput<MouseButton>>,
    mut dragged_asset: ResMut<DraggedAsset>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut selected: ResMut<SelectedEntity>,
    mut command_queue: ResMut<CommandQueue>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
) {
    if !dragged_asset.is_dragging {
        return;
    }

    if mouse_button.just_released(MouseButton::Left) {
        if sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play) {
            dragged_asset.clear();
            return;
        }

        if let (Some(path), Some(name), Some(spawn_pos)) = (
            dragged_asset.asset_path.clone(),
            dragged_asset.asset_name.clone(),
            dragged_asset.hover_world_pos,
        ) {
            let entity_guid = EntityGuid(Uuid::new_v4());
            let source_ref = SourceEntityRef::new(path.clone());
            let transform = Transform::from_translation(spawn_pos + Vec3::new(0.0, 0.5, 0.0));

            let (entity, snapshot, desc) = instantiate_asset_entity(
                &mut commands,
                &mut meshes,
                &mut materials,
                &name,
                &path,
                dragged_asset.asset_type,
                transform,
                source_ref,
                entity_guid,
            );

            // Select newly spawned entity
            if let Some(old_entity) = selected.0 {
                commands.entity(old_entity).remove::<TransformGizmoFocus>();
            }
            selected.0 = Some(entity);
            commands.entity(entity).insert(TransformGizmoFocus);

            // Push to UndoRedoHistory
            command_queue.push(Box::new(SpawnEntityCommand::new(
                entity,
                snapshot,
                desc,
            )));

            log::info!("[AssetBrowser] Dropped and spawned '{}' at {:?}", name, spawn_pos);
        }

        dragged_asset.clear();
    }
}

/// Helper building specific entity archetypes matching asset templates and models.
#[allow(clippy::too_many_arguments)]
pub fn instantiate_asset_entity(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    name: &str,
    _path: &str,
    asset_type: AssetType,
    transform: Transform,
    source_ref: SourceEntityRef,
    entity_guid: EntityGuid,
) -> (Entity, EntityFullSnapshot, &'static str) {
    let lower_name = name.to_lowercase();

    if lower_name.contains("player") {
        let mesh_handle = meshes.add(Capsule3d::new(0.4, 1.0));

        let mat_handle = materials.add(StandardMaterial {
            base_color: Color::srgb(0.2, 0.7, 0.95),
            perceptual_roughness: 0.5,
            ..default()
        });

        let cc = CharacterController {
            walk_speed: 6.5,
            sprint_speed: 11.5,
            acceleration: 35.0,
            jump_impulse: 8.5,
            gravity: 24.0,
            height: 1.8,
            radius: 0.4,
            max_step_height: 0.55,
            ..default()
        };
        let mi = MovementIntent::default();
        let tpc = ThirdPersonCamera {
            distance: 5.0,
            pitch: 0.0,
            yaw: 0.0,
            zoom_speed: 1.0,
            ..default()
        };

        let entity = commands
            .spawn((
                Name::new(format!("Instanced: {}", name)),
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(mat_handle.clone()),
                transform,
                source_ref,
                entity_guid,
                cc.clone(),
                mi.clone(),
                tpc.clone(),
            ))
            .id();

        let snap = EntityFullSnapshot {
            name: Some(format!("Instanced: {}", name)),
            transform,
            mesh: Some(mesh_handle),
            material: Some(mat_handle),
            obstacle: None,
            trigger_zone: None,
            audio_zone: None,
            kill_plane: None,
            character_controller: Some(cc),
            movement_intent: Some(mi),
            third_person_camera: Some(tpc),
        };
        (entity, snap, "Spawn Player Prefab")
    } else if lower_name.contains("chest") {
        let size = Vec3::new(1.2, 0.8, 0.9);
        let mesh_handle = meshes.add(Cuboid::new(size.x, size.y, size.z));
        let mat_handle = materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.6, 0.2),
            perceptual_roughness: 0.4,
            ..default()
        });
        let obstacle = StaticObstacle { half_extents: size / 2.0 };
        let trigger = TriggerZone {
            half_extents: Vec3::new(1.5, 1.0, 1.5),
            zone_type: TriggerZoneType::PlayerEnter,
            is_triggered: false,
        };

        let entity = commands
            .spawn((
                Name::new(format!("Instanced: {}", name)),
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(mat_handle.clone()),
                transform,
                source_ref,
                entity_guid,
                obstacle.clone(),
                trigger.clone(),
            ))
            .id();

        let snap = EntityFullSnapshot {
            name: Some(format!("Instanced: {}", name)),
            transform,
            mesh: Some(mesh_handle),
            material: Some(mat_handle),
            obstacle: Some(obstacle),
            trigger_zone: Some(trigger),
            audio_zone: None,
            kill_plane: None,
            character_controller: None,
            movement_intent: None,
            third_person_camera: None,
        };
        (entity, snap, "Spawn Chest Prefab")
    } else if lower_name.contains("audio") || asset_type == AssetType::Audio {
        let audio_zone = AudioAmbienceZone {
            radius: 10.0,
            ambience_name: name.to_string(),
            volume: 0.8,
        };

        let entity = commands
            .spawn((
                Name::new(format!("Audio: {}", name)),
                transform,
                source_ref,
                entity_guid,
                audio_zone.clone(),
            ))
            .id();

        let snap = EntityFullSnapshot {
            name: Some(format!("Audio: {}", name)),
            transform,
            mesh: None,
            material: None,
            obstacle: None,
            trigger_zone: None,
            audio_zone: Some(audio_zone),
            kill_plane: None,
            character_controller: None,
            movement_intent: None,
            third_person_camera: None,
        };
        (entity, snap, "Spawn Audio Emitter")
    } else {
        // Generic Mesh / Source Template
        let size = Vec3::new(1.5, 3.0, 1.5);
        let mesh_handle = meshes.add(Cylinder::new(size.x / 2.0, size.y));
        let mat_handle = materials.add(StandardMaterial {
            base_color: Color::srgb(0.65, 0.7, 0.75),
            perceptual_roughness: 0.6,
            ..default()
        });
        let obstacle = StaticObstacle { half_extents: size / 2.0 };

        let entity = commands
            .spawn((
                Name::new(format!("Instanced: {}", name)),
                Mesh3d(mesh_handle.clone()),
                MeshMaterial3d(mat_handle.clone()),
                transform,
                source_ref,
                entity_guid,
                obstacle.clone(),
            ))
            .id();

        let snap = EntityFullSnapshot {
            name: Some(format!("Instanced: {}", name)),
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
        (entity, snap, "Spawn Instanced Prop")
    }
}
