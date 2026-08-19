use bevy::gizmos::prelude::*;
use bevy::prelude::*;
use game_core::{AudioAmbienceZone, KillPlane, TriggerZone};

use crate::pie::EditorSimulationMode;
use crate::viewport::EditorCameraMode;

pub struct VolumesPlugin;

impl Plugin for VolumesPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            draw_spatial_volume_gizmos,
        );
    }
}

/// Visualizes wireframe bounds and diagnostic outlines for TriggerZone, AudioAmbienceZone, and KillPlane.
fn draw_spatial_volume_gizmos(
    sim_mode: Option<Res<State<EditorSimulationMode>>>,
    camera_mode: Option<Res<EditorCameraMode>>,
    trigger_zones: Query<(&GlobalTransform, &TriggerZone)>,
    audio_zones: Query<(&GlobalTransform, &AudioAmbienceZone)>,
    kill_planes: Query<(&GlobalTransform, &KillPlane)>,
    mut gizmos: Gizmos,
) {
    let is_locked_play = sim_mode.as_ref().is_some_and(|m| *m.get() == EditorSimulationMode::Play)
        && camera_mode.as_ref().is_some_and(|c| **c == EditorCameraMode::GameCamera);

    if is_locked_play {
        return;
    }

    // 1. Draw Trigger Zones (Amber / Warm Yellow wireframe)
    for (gt, zone) in &trigger_zones {
        let pos = gt.translation();
        let (_scale, rot, _) = gt.to_scale_rotation_translation();
        let size = zone.half_extents * 2.0;

        let color = if zone.is_triggered {
            Color::srgba(0.3, 1.0, 0.4, 0.9) // Bright green when actively triggered
        } else {
            Color::srgba(1.0, 0.75, 0.15, 0.85) // Amber
        };

        gizmos.primitive_3d(
            &Cuboid::new(size.x, size.y, size.z),
            Isometry3d::new(pos, rot),
            color,
        );

        // Center cross indicator
        gizmos.line(pos - Vec3::X * 0.3, pos + Vec3::X * 0.3, color);
        gizmos.line(pos - Vec3::Y * 0.3, pos + Vec3::Y * 0.3, color);
        gizmos.line(pos - Vec3::Z * 0.3, pos + Vec3::Z * 0.3, color);
    }

    // 2. Draw Audio Ambience Zones (Cyan wireframe sphere and ground circle)
    for (gt, audio) in &audio_zones {
        let pos = gt.translation();
        let (_scale, rot, _) = gt.to_scale_rotation_translation();
        let col = Color::srgba(0.2, 0.8, 1.0, 0.75);

        // 3D Wireframe Sphere
        gizmos.sphere(Isometry3d::new(pos, rot), audio.radius, col);

        // Horizontal Ground Plane Circle
        let horizontal_rot = Quat::from_rotation_arc(Vec3::Z, Vec3::Y);
        gizmos.circle(Isometry3d::new(pos, horizontal_rot), audio.radius, Color::srgba(0.2, 0.8, 1.0, 0.9));

        // Center speaker beacon
        gizmos.sphere(Isometry3d::new(pos, Quat::IDENTITY), 0.25, Color::srgb(0.9, 0.9, 1.0));
    }

    // 3. Draw Kill Planes (Hazard Red outline and cross)
    for (gt, kill_plane) in &kill_planes {
        let pos = gt.translation();
        let (_scale, rot, _) = gt.to_scale_rotation_translation();
        let half = kill_plane.half_size;
        let col = Color::srgba(1.0, 0.2, 0.2, 0.9);

        // Boundary Rectangle
        gizmos.primitive_3d(
            &Cuboid::new(half.x * 2.0, 0.1, half.y * 2.0),
            Isometry3d::new(pos, rot),
            col,
        );

        // Diagonal Hazard Lines
        let corner_a = pos + rot * Vec3::new(-half.x, 0.05, -half.y);
        let corner_b = pos + rot * Vec3::new(half.x, 0.05, half.y);
        let corner_c = pos + rot * Vec3::new(half.x, 0.05, -half.y);
        let corner_d = pos + rot * Vec3::new(-half.x, 0.05, half.y);

        gizmos.line(corner_a, corner_b, Color::srgba(1.0, 0.2, 0.2, 0.5));
        gizmos.line(corner_c, corner_d, Color::srgba(1.0, 0.2, 0.2, 0.5));

        // Respawn Target Beacon & Arrow
        let respawn_pos = kill_plane.respawn_point;
        gizmos.arrow(respawn_pos + Vec3::Y * 2.5, respawn_pos, Color::srgb(0.2, 1.0, 0.4));
        gizmos.circle(Isometry3d::new(respawn_pos, Quat::from_rotation_arc(Vec3::Z, Vec3::Y)), 0.6, Color::srgb(0.2, 1.0, 0.4));
    }
}
