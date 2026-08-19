use bevy::camera::primitives::Aabb;
use bevy::gizmos::prelude::*;
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::commands::{CommandQueue, TransformCommand};
use crate::pie::EditorSimulationMode;
use crate::selection::SelectedEntity;
use crate::tools::EditorSnappingSettings;
use crate::viewport::{EditorCameraMode, EditorViewportCamera, EditorViewportImage, EditorViewportPanel};

/// Coordinate space for transform manipulation.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoCoordinateSpace {
    #[default]
    World,
    Local,
}

/// Active gizmo drag state.
#[derive(Resource, Default, Debug, Clone)]
pub struct ActiveGizmoDrag {
    pub is_dragging: bool,
    pub axis: Option<GizmoAxis>,
    pub drag_start_world: Vec3,
    pub initial_transform: Transform,
    pub gizmo_origin: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GizmoAxis {
    X,
    Y,
    Z,
    Center,
}

pub struct GizmoPlugin;

impl Plugin for GizmoPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<TransformGizmoPlugin>() {
            app.add_plugins(TransformGizmoPlugin);
        }
        app.init_resource::<GizmoCoordinateSpace>()
            .init_resource::<ActiveGizmoDrag>()
            .add_systems(Startup, configure_gizmo_rendering)
            .add_systems(
                Update,
                (
                    handle_gizmo_hotkeys,
                    handle_gizmo_interaction,
                    draw_editor_transform_gizmos,
                ),
            );
    }
}

/// Sets depth bias to -1.0 so gizmos and selection outlines render always on top of all 3D geometry.
fn configure_gizmo_rendering(mut config_store: ResMut<GizmoConfigStore>) {
    let (config, _) = config_store.config_mut::<DefaultGizmoConfigGroup>();
    config.depth_bias = -1.0;
    config.line.width = 2.5;
}

/// Allows hotkey switching of gizmo modes:
/// - W: Translate
/// - E: Rotate
/// - R: Scale
/// - Q: Toggle World / Local coordinate space
fn handle_gizmo_hotkeys(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    active_edit: Option<Res<crate::ui::inspector::ActiveFieldEdit>>,
    gizmo_settings: Option<ResMut<TransformGizmoSettings>>,
    mut coord_space: ResMut<GizmoCoordinateSpace>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }
    if sim_mode.is_some_and(|m| *m.get() == EditorSimulationMode::Play) {
        return;
    }
    if mouse.pressed(MouseButton::Right) {
        return;
    }

    if let Some(mut settings) = gizmo_settings {
        if keyboard.just_pressed(KeyCode::KeyW) {
            settings.mode = TransformGizmoMode::Translate;
        } else if keyboard.just_pressed(KeyCode::KeyE) {
            settings.mode = TransformGizmoMode::Rotate;
        } else if keyboard.just_pressed(KeyCode::KeyR) {
            settings.mode = TransformGizmoMode::Scale;
        }
    }

    if keyboard.just_pressed(KeyCode::KeyQ) {
        *coord_space = match *coord_space {
            GizmoCoordinateSpace::World => GizmoCoordinateSpace::Local,
            GizmoCoordinateSpace::Local => GizmoCoordinateSpace::World,
        };
    }
}

/// Handles mouse clicking and dragging on gizmo axes to translate, rotate, or scale the selected entity.
#[allow(clippy::too_many_arguments)]
pub fn handle_gizmo_interaction(
    mouse: Res<ButtonInput<MouseButton>>,
    selected: Res<SelectedEntity>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    camera_mode: Option<Res<EditorCameraMode>>,
    coord_space: Res<GizmoCoordinateSpace>,
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    snapping_settings: Option<Res<EditorSnappingSettings>>,
    panel_query: Query<&RelativeCursorPosition, With<EditorViewportPanel>>,
    camera_query: Query<(&Camera, &GlobalTransform), With<EditorViewportCamera>>,
    viewport_image: Res<EditorViewportImage>,
    mut transforms: Query<(&mut Transform, &GlobalTransform)>,
    mut drag_state: ResMut<ActiveGizmoDrag>,
    mut command_queue: ResMut<CommandQueue>,
) {
    let is_locked_play = sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play)
        && camera_mode.as_ref().is_some_and(|c| **c == EditorCameraMode::GameCamera);

    if is_locked_play {
        drag_state.is_dragging = false;
        drag_state.axis = None;
        return;
    }

    let Some(selected_entity) = selected.0 else {
        drag_state.is_dragging = false;
        drag_state.axis = None;
        return;
    };

    let Ok(rel_pos) = panel_query.single() else { return };
    let Ok((camera, cam_gt)) = camera_query.single() else { return };
    let Ok((_, global_transform)) = transforms.get(selected_entity) else { return };

    let pos = global_transform.translation();
    let (_scale, rot_quat, _) = global_transform.to_scale_rotation_translation();

    let mode = gizmo_settings.map(|s| s.mode).unwrap_or(TransformGizmoMode::Translate);

    // Scale mode always operates in local space to maintain pure diagonal scaling without shear
    let rot = if mode == TransformGizmoMode::Scale {
        rot_quat
    } else {
        match *coord_space {
            GizmoCoordinateSpace::World => Quat::IDENTITY,
            GizmoCoordinateSpace::Local => rot_quat,
        }
    };

    let cam_dist = (cam_gt.translation() - pos).length();
    let length = (cam_dist * 0.14).max(0.05);

    let x_dir = rot * Vec3::X;
    let y_dir = rot * Vec3::Y;
    let z_dir = rot * Vec3::Z;

    // 1. Check if user starts dragging a gizmo handle
    if mouse.just_pressed(MouseButton::Left) && !mouse.pressed(MouseButton::Right) && rel_pos.cursor_over
        && let Some(norm) = rel_pos.normalized
    {
        let u = (norm.x + 0.5).clamp(0.0, 1.0);
        let v = (norm.y + 0.5).clamp(0.0, 1.0);
        let tex_x = u * viewport_image.current_size.x as f32;
        let tex_y = v * viewport_image.current_size.y as f32;

        if let Ok(ray) = camera.viewport_to_world(cam_gt, Vec2::new(tex_x, tex_y)) {
            let hit_threshold = length * 0.22;
            let mut best_axis = None;
            let mut drag_initial_pt = pos;

            match mode {
                TransformGizmoMode::Translate | TransformGizmoMode::Scale => {
                    // Test center anchor
                    let (dist_center, _) = distance_ray_to_point(&ray, pos);
                    let hit_center = dist_center <= hit_threshold * 1.3;

                    // Test X, Y, Z axis shafts
                    let (dist_x, _) = distance_ray_to_segment(&ray, pos, pos + x_dir * length);
                    let (dist_y, _) = distance_ray_to_segment(&ray, pos, pos + y_dir * length);
                    let (dist_z, _) = distance_ray_to_segment(&ray, pos, pos + z_dir * length);

                    let mut min_dist = hit_threshold;

                    if hit_center {
                        best_axis = Some(GizmoAxis::Center);
                    } else {
                        if dist_x < min_dist {
                            min_dist = dist_x;
                            best_axis = Some(GizmoAxis::X);
                        }
                        if dist_y < min_dist {
                            min_dist = dist_y;
                            best_axis = Some(GizmoAxis::Y);
                        }
                        if dist_z < min_dist {
                            best_axis = Some(GizmoAxis::Z);
                        }
                    }

                    if let Some(axis) = best_axis {
                        let plane_normal = match axis {
                            GizmoAxis::X => (cam_gt.translation() - pos).cross(x_dir).cross(x_dir).normalize_or(Vec3::Y),
                            GizmoAxis::Y => (cam_gt.translation() - pos).cross(y_dir).cross(y_dir).normalize_or(Vec3::Z),
                            GizmoAxis::Z => (cam_gt.translation() - pos).cross(z_dir).cross(z_dir).normalize_or(Vec3::X),
                            GizmoAxis::Center => cam_gt.forward().into(),
                        };
                        drag_initial_pt = intersect_ray_plane(&ray, pos, plane_normal).unwrap_or(pos);
                    }
                }
                TransformGizmoMode::Rotate => {
                    let ring_radius = length * 0.8;
                    let (dist_x, pt_x) = distance_ray_to_ring(&ray, pos, x_dir, ring_radius);
                    let (dist_y, pt_y) = distance_ray_to_ring(&ray, pos, y_dir, ring_radius);
                    let (dist_z, pt_z) = distance_ray_to_ring(&ray, pos, z_dir, ring_radius);

                    let mut min_dist = hit_threshold;
                    if dist_x < min_dist {
                        min_dist = dist_x;
                        best_axis = Some(GizmoAxis::X);
                        drag_initial_pt = pt_x.unwrap_or(pos);
                    }
                    if dist_y < min_dist {
                        min_dist = dist_y;
                        best_axis = Some(GizmoAxis::Y);
                        drag_initial_pt = pt_y.unwrap_or(pos);
                    }
                    if dist_z < min_dist {
                        best_axis = Some(GizmoAxis::Z);
                        drag_initial_pt = pt_z.unwrap_or(pos);
                    }
                }
            }

            if let Some(axis) = best_axis
                && let Ok((entity_tf, _)) = transforms.get(selected_entity)
            {
                drag_state.is_dragging = true;
                drag_state.axis = Some(axis);
                drag_state.initial_transform = *entity_tf;
                drag_state.gizmo_origin = pos;
                drag_state.drag_start_world = drag_initial_pt;
            }
        }
    }

    // 2. Perform active dragging
    if drag_state.is_dragging && mouse.pressed(MouseButton::Left)
        && let (Some(axis), Some(norm)) = (drag_state.axis, rel_pos.normalized)
    {
        let u = (norm.x + 0.5).clamp(0.0, 1.0);
        let v = (norm.y + 0.5).clamp(0.0, 1.0);
        let tex_x = u * viewport_image.current_size.x as f32;
        let tex_y = v * viewport_image.current_size.y as f32;

        if let Ok(ray) = camera.viewport_to_world(cam_gt, Vec2::new(tex_x, tex_y)) {
            let axis_dir = match axis {
                GizmoAxis::X => x_dir,
                GizmoAxis::Y => y_dir,
                GizmoAxis::Z => z_dir,
                GizmoAxis::Center => Vec3::ZERO,
            };

            let plane_normal = match mode {
                TransformGizmoMode::Rotate => axis_dir,
                _ => match axis {
                    GizmoAxis::X => (cam_gt.translation() - pos).cross(x_dir).cross(x_dir).normalize_or(Vec3::Y),
                    GizmoAxis::Y => (cam_gt.translation() - pos).cross(y_dir).cross(y_dir).normalize_or(Vec3::Z),
                    GizmoAxis::Z => (cam_gt.translation() - pos).cross(z_dir).cross(z_dir).normalize_or(Vec3::X),
                    GizmoAxis::Center => cam_gt.forward().into(),
                },
            };

            if let Some(current_pt) = intersect_ray_plane(&ray, drag_state.gizmo_origin, plane_normal)
                && let Ok((mut entity_tf, _)) = transforms.get_mut(selected_entity)
            {
                match mode {
                    TransformGizmoMode::Translate => {
                        let mut new_pos = if axis == GizmoAxis::Center {
                            let delta = current_pt - drag_state.drag_start_world;
                            drag_state.initial_transform.translation + delta
                        } else {
                            let delta = current_pt - drag_state.drag_start_world;
                            let projected = delta.dot(axis_dir) * axis_dir;
                            drag_state.initial_transform.translation + projected
                        };

                        if let Some(ref snap) = snapping_settings {
                            new_pos = snap.snap_translation(new_pos);
                        }
                        entity_tf.translation = new_pos;
                    }
                    TransformGizmoMode::Rotate => {
                        let v_start = (drag_state.drag_start_world - drag_state.gizmo_origin).normalize_or_zero();
                        let v_cur = (current_pt - drag_state.gizmo_origin).normalize_or_zero();
                        if v_start.length_squared() > 0.01 && v_cur.length_squared() > 0.01 {
                            let cross = v_start.cross(v_cur);
                            let dot = v_start.dot(v_cur).clamp(-1.0, 1.0);
                            let mut angle = dot.acos() * cross.dot(axis_dir).signum();
                            if let Some(ref snap) = snapping_settings {
                                angle = snap.snap_angle(angle);
                            }
                            entity_tf.rotation = Quat::from_axis_angle(axis_dir, angle) * drag_state.initial_transform.rotation;
                        }
                    }
                    TransformGizmoMode::Scale => {
                        let delta = current_pt - drag_state.drag_start_world;
                        let factor = (1.0 + delta.dot(axis_dir) / length).max(0.05);

                        // Scale along local object axes
                        match axis {
                            GizmoAxis::X => entity_tf.scale = drag_state.initial_transform.scale * Vec3::new(factor, 1.0, 1.0),
                            GizmoAxis::Y => entity_tf.scale = drag_state.initial_transform.scale * Vec3::new(1.0, factor, 1.0),
                            GizmoAxis::Z => entity_tf.scale = drag_state.initial_transform.scale * Vec3::new(1.0, 1.0, factor),
                            GizmoAxis::Center => entity_tf.scale = drag_state.initial_transform.scale * factor,
                        }
                    }
                }
            }
        }
    }

    // 3. Stop dragging on mouse release and record undo command
    if drag_state.is_dragging && !mouse.pressed(MouseButton::Left) {
        if let Ok((entity_tf, _)) = transforms.get(selected_entity) {
            let final_tf = *entity_tf;
            if final_tf.translation != drag_state.initial_transform.translation
                || final_tf.rotation != drag_state.initial_transform.rotation
                || final_tf.scale != drag_state.initial_transform.scale
            {
                command_queue.push(Box::new(TransformCommand::new(
                    selected_entity,
                    drag_state.initial_transform,
                    final_tf,
                    match mode {
                        TransformGizmoMode::Translate => "Translate Gizmo",
                        TransformGizmoMode::Rotate => "Rotate Gizmo",
                        TransformGizmoMode::Scale => "Scale Gizmo",
                    },
                )));
            }
        }

        drag_state.is_dragging = false;
        drag_state.axis = None;
    }
}

/// Visualizes the interactive 3D Transform Gizmo and selection highlight over the selected entity.
#[allow(clippy::too_many_arguments)]
fn draw_editor_transform_gizmos(
    selected: Res<SelectedEntity>,
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    camera_mode: Option<Res<EditorCameraMode>>,
    coord_space: Res<GizmoCoordinateSpace>,
    gizmo_settings: Option<Res<TransformGizmoSettings>>,
    drag_state: Res<ActiveGizmoDrag>,
    transforms: Query<(&GlobalTransform, Option<&Aabb>)>,
    camera_query: Query<&GlobalTransform, With<EditorViewportCamera>>,
    mut gizmos: Gizmos,
) {
    let is_locked_play = sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play)
        && camera_mode.as_ref().is_some_and(|c| **c == EditorCameraMode::GameCamera);

    if is_locked_play {
        return;
    }

    let Some(entity) = selected.0 else { return };
    let Ok((global_transform, aabb_opt)) = transforms.get(entity) else { return };

    let pos = global_transform.translation();
    let (scale, rot_quat, _) = global_transform.to_scale_rotation_translation();

    let mode = gizmo_settings.map(|s| s.mode).unwrap_or(TransformGizmoMode::Translate);

    // Scale mode always visualizes in local space to match the object's local scaling axes
    let rot = if mode == TransformGizmoMode::Scale {
        rot_quat
    } else {
        match *coord_space {
            GizmoCoordinateSpace::World => Quat::IDENTITY,
            GizmoCoordinateSpace::Local => rot_quat,
        }
    };

    // 1. Compute exact bounding box and center from Aabb
    let (box_center, box_half_extents) = if let Some(aabb) = aabb_opt {
        let raw_center = Vec3::from(aabb.center);
        let center_offset = rot_quat * (raw_center * scale);
        let center = pos + center_offset;
        let half = Vec3::from(aabb.half_extents) * scale;
        (center, half)
    } else {
        (pos, scale.max(Vec3::splat(0.5)) * 0.5)
    };

    // Draw tight cyan selection bounding box around the exact mesh geometry
    let full_size = (box_half_extents * 2.0 * 1.02).max(Vec3::splat(0.2));
    gizmos.primitive_3d(
        &Cuboid::new(full_size.x, full_size.y, full_size.z),
        Isometry3d::new(box_center, rot_quat),
        Color::srgba(0.2, 0.8, 1.0, 0.85),
    );

    // 2. Constant screen-space gizmo handle sizing
    let cam_dist = if let Ok(cam_gt) = camera_query.single() {
        (cam_gt.translation() - pos).length()
    } else {
        15.0
    };
    let length = (cam_dist * 0.14).max(0.05);

    let x_dir = rot * Vec3::X;
    let y_dir = rot * Vec3::Y;
    let z_dir = rot * Vec3::Z;

    // Highlight colors when dragged
    let col_x = if drag_state.axis == Some(GizmoAxis::X) { Color::srgb(1.0, 1.0, 0.2) } else { Color::srgb(1.0, 0.25, 0.25) };
    let col_y = if drag_state.axis == Some(GizmoAxis::Y) { Color::srgb(1.0, 1.0, 0.2) } else { Color::srgb(0.25, 0.95, 0.25) };
    let col_z = if drag_state.axis == Some(GizmoAxis::Z) { Color::srgb(1.0, 1.0, 0.2) } else { Color::srgb(0.25, 0.45, 1.0) };
    let col_center = if drag_state.axis == Some(GizmoAxis::Center) { Color::srgb(1.0, 1.0, 1.0) } else { Color::srgb(1.0, 0.9, 0.2) };

    match mode {
        TransformGizmoMode::Translate => {
            // X Axis - Red Arrow
            gizmos.arrow(pos, pos + x_dir * length, col_x);
            // Y Axis - Green Arrow
            gizmos.arrow(pos, pos + y_dir * length, col_y);
            // Z Axis - Blue Arrow
            gizmos.arrow(pos, pos + z_dir * length, col_z);
            // Center Anchor Sphere
            gizmos.sphere(Isometry3d::new(pos, Quat::IDENTITY), length * 0.05, col_center);
        }
        TransformGizmoMode::Rotate => {
            let ring_radius = length * 0.8;
            // X Rotation Ring - Red
            gizmos.circle(Isometry3d::new(pos, Quat::from_rotation_arc(Vec3::Z, x_dir)), ring_radius, col_x);
            // Y Rotation Ring - Green
            gizmos.circle(Isometry3d::new(pos, Quat::from_rotation_arc(Vec3::Z, y_dir)), ring_radius, col_y);
            // Z Rotation Ring - Blue
            gizmos.circle(Isometry3d::new(pos, Quat::from_rotation_arc(Vec3::Z, z_dir)), ring_radius, col_z);
        }
        TransformGizmoMode::Scale => {
            let cube_size = length * 0.09;
            // X Axis - Red
            gizmos.line(pos, pos + x_dir * length, col_x);
            gizmos.primitive_3d(&Cuboid::new(cube_size, cube_size, cube_size), Isometry3d::new(pos + x_dir * length, rot), col_x);
            // Y Axis - Green
            gizmos.line(pos, pos + y_dir * length, col_y);
            gizmos.primitive_3d(&Cuboid::new(cube_size, cube_size, cube_size), Isometry3d::new(pos + y_dir * length, rot), col_y);
            // Z Axis - Blue
            gizmos.line(pos, pos + z_dir * length, col_z);
            gizmos.primitive_3d(&Cuboid::new(cube_size, cube_size, cube_size), Isometry3d::new(pos + z_dir * length, rot), col_z);
        }
    }
}

// ------------------------- MATHEMATICAL HELPERS -------------------------

fn intersect_ray_plane(ray: &Ray3d, plane_pt: Vec3, plane_normal: Vec3) -> Option<Vec3> {
    let denom = ray.direction.dot(plane_normal);
    if denom.abs() > 1e-5 {
        let t = (plane_pt - ray.origin).dot(plane_normal) / denom;
        if t >= 0.0 {
            return Some(ray.origin + Vec3::from(ray.direction) * t);
        }
    }
    None
}

fn distance_ray_to_point(ray: &Ray3d, point: Vec3) -> (f32, f32) {
    let w = point - ray.origin;
    let t = w.dot(Vec3::from(ray.direction)).max(0.0);
    let closest = ray.origin + Vec3::from(ray.direction) * t;
    ((point - closest).length(), t)
}

fn distance_ray_to_segment(ray: &Ray3d, seg_a: Vec3, seg_b: Vec3) -> (f32, f32) {
    let u = seg_b - seg_a;
    let v = Vec3::from(ray.direction);
    let w0 = seg_a - ray.origin;

    let a = u.dot(u);
    let b = u.dot(v);
    let c = v.dot(v);
    let d = u.dot(w0);
    let e = v.dot(w0);

    let denom = a * c - b * b;
    let (s, t) = if denom < 1e-6 {
        (0.0, (e / c).max(0.0))
    } else {
        let s_val = ((b * e - c * d) / denom).clamp(0.0, 1.0);
        let t_val = ((a * e - b * d) / denom).max(0.0);
        (s_val, t_val)
    };

    let pt_seg = seg_a + u * s;
    let pt_ray = ray.origin + v * t;
    ((pt_seg - pt_ray).length(), s)
}

fn distance_ray_to_ring(ray: &Ray3d, center: Vec3, normal: Vec3, radius: f32) -> (f32, Option<Vec3>) {
    let plane_normal = normal.normalize_or_zero();
    if let Some(hit_pt) = intersect_ray_plane(ray, center, plane_normal) {
        let dist_from_center = (hit_pt - center).length();
        let dist_from_ring = (dist_from_center - radius).abs();
        (dist_from_ring, Some(hit_pt))
    } else {
        (f32::MAX, None)
    }
}
