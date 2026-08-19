use bevy::camera::primitives::Aabb;
use bevy::prelude::*;
use game_core::StaticObstacle;

use crate::commands::{CommandQueue, TransformCommand};
use crate::pie::EditorSimulationMode;
use crate::selection::SelectedEntity;
use crate::viewport::EditorViewportCamera;

/// Snapping configuration for transform gizmos and level authoring.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Default)]
pub struct EditorSnappingSettings {
    pub grid_snap: Option<f32>,
    pub angle_snap: Option<f32>,
}

impl EditorSnappingSettings {
    pub fn cycle_grid_snap(&mut self) {
        self.grid_snap = match self.grid_snap {
            None => Some(0.25),
            Some(0.25) => Some(0.5),
            Some(0.5) => Some(1.0),
            Some(1.0) => Some(2.0),
            Some(_) => None,
        };
    }

    #[allow(dead_code)]
    pub fn cycle_angle_snap(&mut self) {
        self.angle_snap = match self.angle_snap {
            None => Some(15.0),
            Some(15.0) => Some(45.0),
            Some(45.0) => Some(90.0),
            Some(_) => None,
        };
    }

    pub fn snap_translation(&self, pos: Vec3) -> Vec3 {
        if let Some(grid) = self.grid_snap {
            Vec3::new(
                (pos.x / grid).round() * grid,
                (pos.y / grid).round() * grid,
                (pos.z / grid).round() * grid,
            )
        } else {
            pos
        }
    }

    pub fn snap_angle(&self, angle_rad: f32) -> f32 {
        if let Some(deg) = self.angle_snap {
            let snap_rad = deg.to_radians();
            (angle_rad / snap_rad).round() * snap_rad
        } else {
            angle_rad
        }
    }
}

pub struct SnappingPlugin;

impl Plugin for SnappingPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorSnappingSettings>()
            .add_systems(
                Update,
                handle_surface_snapping.run_if(in_state(EditorSimulationMode::Edit)),
            );
    }
}

type SnappableEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Transform,
        Option<&'static Aabb>,
        Option<&'static StaticObstacle>,
    ),
    Without<EditorViewportCamera>,
>;

/// Allows pressing 'End' key to drop and snap the selected entity flush onto the nearest surface below it.
fn handle_surface_snapping(
    keyboard: Res<ButtonInput<KeyCode>>,
    selected: Res<SelectedEntity>,
    active_edit: Option<Res<crate::ui::inspector::ActiveFieldEdit>>,
    mut entities_query: SnappableEntitiesQuery,
    mut command_queue: ResMut<CommandQueue>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }

    if !keyboard.just_pressed(KeyCode::End) {
        return;
    }

    let Some(entity) = selected.0 else { return };
    let Ok((_, selected_tf, aabb_opt, _)) = entities_query.get(entity) else { return };

    let current_pos = selected_tf.translation;
    let old_transform = *selected_tf;

    // Calculate entity half-height
    let half_height = if let Some(aabb) = aabb_opt {
        aabb.half_extents.y * selected_tf.scale.y
    } else {
        0.5 * selected_tf.scale.y
    };

    // Find highest contact surface below entity
    let mut highest_surface_y: Option<f32> = None;

    for (other_entity, other_tf, _, obstacle_opt) in entities_query.iter() {
        if other_entity == entity {
            continue;
        }

        if let Some(obstacle) = obstacle_opt {
            let other_pos = other_tf.translation;
            let extents = obstacle.half_extents * other_tf.scale;

            // Check if within XZ bounding box of the obstacle
            let min_x = other_pos.x - extents.x;
            let max_x = other_pos.x + extents.x;
            let min_z = other_pos.z - extents.z;
            let max_z = other_pos.z + extents.z;

            if current_pos.x >= min_x && current_pos.x <= max_x && current_pos.z >= min_z && current_pos.z <= max_z {
                let top_y = other_pos.y + extents.y;
                // Must be below current entity position
                if top_y <= current_pos.y + 0.1 {
                    highest_surface_y = Some(highest_surface_y.map_or(top_y, |prev| prev.max(top_y)));
                }
            }
        }
    }

    // Default to ground plane Y=0.0 if nothing else is hit
    let target_floor_y = highest_surface_y.unwrap_or(0.0);
    let target_y = target_floor_y + half_height;

    if (target_y - current_pos.y).abs() > 0.001 {
        let mut new_transform = old_transform;
        new_transform.translation.y = target_y;

        if let Ok((_, mut tf, _, _)) = entities_query.get_mut(entity) {
            *tf = new_transform;
        }

        command_queue.push(Box::new(TransformCommand::new(
            entity,
            old_transform,
            new_transform,
            "Surface Snap (End)",
        )));

        log::info!("[Snapping] Snapped {:?} to surface Y={:.2}", entity, target_y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_snapping() {
        let mut settings = EditorSnappingSettings {
            grid_snap: Some(0.5),
            angle_snap: None,
        };

        let raw_pos = Vec3::new(1.23, 2.76, -0.49);
        let snapped = settings.snap_translation(raw_pos);
        assert_eq!(snapped, Vec3::new(1.0, 3.0, -0.5));

        settings.cycle_grid_snap();
        assert_eq!(settings.grid_snap, Some(1.0));
        let snapped_1m = settings.snap_translation(raw_pos);
        assert_eq!(snapped_1m, Vec3::new(1.0, 3.0, -0.0));
    }

    #[test]
    fn test_angle_snapping() {
        let settings = EditorSnappingSettings {
            grid_snap: None,
            angle_snap: Some(45.0),
        };

        let raw_angle = 42.0_f32.to_radians();
        let snapped = settings.snap_angle(raw_angle);
        assert_eq!(snapped, 45.0_f32.to_radians());
    }
}
