pub mod gizmo;

use bevy::gizmos::prelude::*;
use bevy::picking::mesh_picking::ray_cast::{MeshRayCast, MeshRayCastSettings};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

pub use gizmo::{ActiveGizmoDrag, GizmoPlugin};
use crate::commands::{CommandQueue, DespawnEntityCommand, EntityFullSnapshot};
use crate::pie::EditorSimulationMode;
use crate::viewport::{EditorCameraMode, EditorFlyCamera, EditorViewportCamera, EditorViewportImage, EditorViewportPanel};

/// Active selected entity in the editor.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SelectedEntity(pub Option<Entity>);

pub struct SelectionPlugin;

impl Plugin for SelectionPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SelectedEntity>()
            .add_plugins(GizmoPlugin)
            .add_systems(
                Update,
                (
                    handle_viewport_click_selection.after(crate::selection::gizmo::handle_gizmo_interaction),
                    handle_selection_actions,
                    handle_focus_camera,
                ),
            );
    }
}

/// Raycasts from the RTT viewport image coordinates into the 3D scene when left-clicking inside the viewport.
#[allow(clippy::too_many_arguments)]
fn handle_viewport_click_selection(
    mut commands: Commands,
    mouse_button: Res<ButtonInput<MouseButton>>,
    mut selected: ResMut<SelectedEntity>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    camera_mode: Option<Res<EditorCameraMode>>,
    drag_state: Res<ActiveGizmoDrag>,
    panel_query: Query<&RelativeCursorPosition, With<EditorViewportPanel>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorViewportCamera>>,
    viewport_image: Res<EditorViewportImage>,
    mut raycast: MeshRayCast,
    selectable_query: Query<Entity, (With<Mesh3d>, With<Transform>)>,
) {
    // In Play mode, only allow selection when camera is Unlocked (FreeCamera)
    let is_locked_play = sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play)
        && camera_mode.as_ref().is_some_and(|c| **c == EditorCameraMode::GameCamera);

    if is_locked_play
        || drag_state.is_dragging
        || !mouse_button.just_pressed(MouseButton::Left)
        || mouse_button.pressed(MouseButton::Right)
    {
        return;
    }

    let Ok(rel_pos) = panel_query.single() else { return };
    if !rel_pos.cursor_over {
        return;
    }
    let Some(norm) = rel_pos.normalized else { return };

    let Ok((camera, cam_gt)) = camera_query.single() else { return };

    // norm.x in [-0.5, 0.5], norm.y in [-0.5, 0.5] (y is down in UI space)
    let u = (norm.x + 0.5).clamp(0.0, 1.0);
    let v = (norm.y + 0.5).clamp(0.0, 1.0);

    // Map UV coordinates to the physical RTT texture pixel dimensions
    let tex_x = u * viewport_image.current_size.x as f32;
    let tex_y = v * viewport_image.current_size.y as f32;

    // Generate 3D ray through offscreen camera
    let Ok(ray) = camera.viewport_to_world(cam_gt, Vec2::new(tex_x, tex_y)) else { return };

    let hits = raycast.cast_ray(ray, &MeshRayCastSettings::default());

    // Find the closest selectable 3D mesh hit
    let mut closest_hit: Option<Entity> = None;
    for (hit_entity, _) in hits {
        if selectable_query.contains(*hit_entity) {
            closest_hit = Some(*hit_entity);
            break;
        }
    }

    if let Some(target) = closest_hit {
        if let Some(old_entity) = selected.0
            && old_entity != target
        {
            commands.entity(old_entity).remove::<TransformGizmoFocus>();
        }
        selected.0 = Some(target);
        commands.entity(target).insert(TransformGizmoFocus);
    } else {
        // Clicked on empty space: clear selection
        if let Some(old_entity) = selected.0.take() {
            commands.entity(old_entity).remove::<TransformGizmoFocus>();
        }
    }
}

type EntitySnapshotQuery<'w, 's> = Query<
    'w,
    's,
    (
        Option<&'static Name>,
        Option<&'static Transform>,
        Option<&'static Mesh3d>,
        Option<&'static MeshMaterial3d<StandardMaterial>>,
        Option<&'static game_core::StaticObstacle>,
        Option<&'static game_core::TriggerZone>,
        Option<&'static game_core::AudioAmbienceZone>,
        Option<&'static game_core::KillPlane>,
        Option<&'static game_core::CharacterController>,
        Option<&'static game_core::MovementIntent>,
        Option<&'static game_core::ThirdPersonCamera>,
    ),
>;

/// Allows deleting selected entity via Delete key (only in Edit mode), recording action on Undo stack.
#[allow(clippy::too_many_arguments)]
fn handle_selection_actions(
    keyboard: Res<ButtonInput<KeyCode>>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    active_edit: Option<Res<crate::ui::inspector::ActiveFieldEdit>>,
    snapshot_query: EntitySnapshotQuery,
    mut command_queue: ResMut<CommandQueue>,
    mut commands: Commands,
    mut selected: ResMut<SelectedEntity>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }
    if sim_mode.is_some_and(|m| *m.get() == EditorSimulationMode::Play) {
        return;
    }

    if keyboard.just_pressed(KeyCode::Delete)
        && let Some(entity) = selected.0.take()
    {
        if let Ok((name, tf, mesh, mat, obs, tz, az, kp, cc, mi, tpc)) = snapshot_query.get(entity) {
            let snap = EntityFullSnapshot {
                name: name.map(|n| n.as_str().to_string()),
                transform: tf.copied().unwrap_or_default(),
                mesh: mesh.map(|m| m.0.clone()),
                material: mat.map(|m| m.0.clone()),
                obstacle: obs.cloned(),
                trigger_zone: tz.cloned(),
                audio_zone: az.cloned(),
                kill_plane: kp.cloned(),
                character_controller: cc.cloned(),
                movement_intent: mi.cloned(),
                third_person_camera: tpc.cloned(),
            };
            let desc = format!("Delete {}", name.map(|n| n.as_str()).unwrap_or("Actor"));
            command_queue.push(Box::new(DespawnEntityCommand::new(
                entity,
                snap,
                desc,
            )));
        }

        commands.entity(entity).despawn();
    }
}

/// Focuses the editor camera onto the selected entity's position when pressing 'F'.
fn handle_focus_camera(
    keyboard: Res<ButtonInput<KeyCode>>,
    selected: Res<SelectedEntity>,
    active_edit: Option<Res<crate::ui::inspector::ActiveFieldEdit>>,
    transforms: Query<&Transform, Without<EditorViewportCamera>>,
    mut camera_query: Query<(&mut Transform, &mut EditorFlyCamera), With<EditorViewportCamera>>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }

    if keyboard.just_pressed(KeyCode::KeyF)
        && let Some(selected_entity) = selected.0
        && let Ok(target_transform) = transforms.get(selected_entity)
        && let Ok((mut cam_transform, mut fly_cam)) = camera_query.single_mut()
    {
        let target_pos = target_transform.translation;
        let current_offset = cam_transform.translation - target_pos;
        let direction = if current_offset.length_squared() > 0.01 {
            current_offset.normalize()
        } else {
            Vec3::new(0.0, 0.5, 1.0).normalize()
        };
        cam_transform.translation = target_pos + direction * 10.0;
        cam_transform.look_at(target_pos, Vec3::Y);

        let (yaw, pitch, _) = cam_transform.rotation.to_euler(EulerRot::YXZ);
        fly_cam.yaw = yaw;
        fly_cam.pitch = pitch;
    }
}
