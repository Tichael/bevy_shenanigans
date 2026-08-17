use bevy::camera::visibility::RenderLayers;
use bevy::camera::RenderTarget;
use bevy::gizmos::prelude::*;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseButton};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use super::rtt::{EditorViewportImage, EditorViewportPanel};

/// Marker component for the primary 3D Editor Viewport Camera.
#[derive(Component)]
pub struct EditorViewportCamera;

/// Component storing editor flycam state, speeds, and orientation angles.
#[derive(Component)]
pub struct EditorFlyCamera {
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub sensitivity: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub is_flying: bool,
}

impl Default for EditorFlyCamera {
    fn default() -> Self {
        Self {
            walk_speed: 14.0,
            sprint_speed: 35.0,
            sensitivity: 0.003,
            yaw: 0.0,
            pitch: -0.4,
            is_flying: false,
        }
    }
}

/// Active Camera Mode in the Editor.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorCameraMode {
    #[default]
    FreeCamera,
    GameCamera,
}

pub struct CameraControlPlugin;

impl Plugin for CameraControlPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EditorCameraMode>()
            .add_systems(Startup, setup_editor_camera)
            .add_systems(Update, (editor_flycam_controller, toggle_camera_mode));
    }
}

fn setup_editor_camera(mut commands: Commands, viewport_image: Res<EditorViewportImage>) {
    let initial_pos = Vec3::new(0.0, 14.0, 24.0);
    let target = Vec3::new(0.0, 2.0, 0.0);
    let initial_rot = Transform::from_translation(initial_pos)
        .looking_at(target, Vec3::Y)
        .rotation;
    let (yaw, pitch, _) = initial_rot.to_euler(EulerRot::YXZ);

    commands.spawn((
        Name::new("Editor 3D RTT Viewport Camera"),
        Camera3d::default(),
        RenderTarget::Image(viewport_image.handle.clone().into()),
        Camera {
            order: 0,
            ..default()
        },
        Transform::from_translation(initial_pos).with_rotation(initial_rot),
        EditorFlyCamera {
            yaw,
            pitch,
            ..default()
        },
        TransformGizmoCamera,
        RenderLayers::layer(0).with(1),
        EditorViewportCamera,
    ));
}

/// Robust Unreal/Unity-style editor flycam and zoom controller:
/// - Scrolling mouse wheel in viewport: Dollies/zooms camera forward and backward.
/// - Holding Right Mouse Button inside viewport: Locks cursor and activates mouse look + WASD / Shift flight.
/// - Scrolling mouse wheel while flying: Scales flight speed exponentially.
/// - Releasing Right Mouse Button: Unlocks cursor, leaving WASD/Q/E/R available for gizmo shortcuts.
#[allow(clippy::too_many_arguments)]
fn editor_flycam_controller(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    mouse_motion: Res<AccumulatedMouseMotion>,
    mouse_scroll: Res<AccumulatedMouseScroll>,
    panel_query: Query<&RelativeCursorPosition, With<EditorViewportPanel>>,
    mut window_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut camera_query: Query<(&mut Transform, &mut EditorFlyCamera), With<EditorViewportCamera>>,
) {
    let Ok(mut cursor_options) = window_query.single_mut() else { return };
    let Ok((mut transform, mut cam)) = camera_query.single_mut() else { return };
    let Ok(rel_pos) = panel_query.single() else { return };

    let dt = time.delta_secs();

    // 1. Right Mouse Button Press / Release Handling
    if mouse_button.just_pressed(MouseButton::Right) && rel_pos.cursor_over {
        cam.is_flying = true;
        cursor_options.grab_mode = CursorGrabMode::Locked;
        cursor_options.visible = false;
    }

    if mouse_button.just_released(MouseButton::Right) && cam.is_flying {
        cam.is_flying = false;
        cursor_options.grab_mode = CursorGrabMode::None;
        cursor_options.visible = true;
    }

    // 2. Active Flycam Navigation
    if cam.is_flying {
        // Adjust speed with mouse scroll when flying
        if mouse_scroll.delta.y.abs() > 0.01 {
            let factor = (1.0 + mouse_scroll.delta.y * 0.1).clamp(0.5, 2.0);
            cam.walk_speed = (cam.walk_speed * factor).clamp(1.0, 100.0);
            cam.sprint_speed = (cam.sprint_speed * factor).clamp(2.0, 250.0);
        }

        // Mouse look (Pitch & Yaw)
        let motion = mouse_motion.delta;
        if motion.length_squared() > 0.0001 {
            cam.yaw -= motion.x * cam.sensitivity;
            cam.pitch = (cam.pitch - motion.y * cam.sensitivity).clamp(-1.54, 1.54);
            transform.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
        }

        // Movement Speed
        let speed = if keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight) {
            cam.sprint_speed
        } else {
            cam.walk_speed
        };

        // WASD + Space/Q/E translation
        let forward = transform.forward();
        let right = transform.right();
        let up = Vec3::Y;

        let mut move_dir = Vec3::ZERO;
        if keyboard.pressed(KeyCode::KeyW) {
            move_dir += *forward;
        }
        if keyboard.pressed(KeyCode::KeyS) {
            move_dir -= *forward;
        }
        if keyboard.pressed(KeyCode::KeyD) {
            move_dir += *right;
        }
        if keyboard.pressed(KeyCode::KeyA) {
            move_dir -= *right;
        }
        if keyboard.pressed(KeyCode::Space) || keyboard.pressed(KeyCode::KeyE) {
            move_dir += up;
        }
        if keyboard.pressed(KeyCode::KeyQ) || keyboard.pressed(KeyCode::KeyC) {
            move_dir -= up;
        }

        if move_dir.length_squared() > 0.001 {
            transform.translation += move_dir.normalize() * speed * dt;
        }
    } else if rel_pos.cursor_over && mouse_scroll.delta.y.abs() > 0.01 {
        // 3. Viewport Zoom / Dolly forward & backward when scrolling over viewport
        let zoom_dist = mouse_scroll.delta.y * (cam.walk_speed * 0.15).max(1.5);
        let forward = transform.forward();
        transform.translation += *forward * zoom_dist;
    }
}

/// Allows hotkey toggling between FreeCamera and GameCamera during editing or simulation (hotkey: F8 / Backquote).
fn toggle_camera_mode(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut camera_mode: ResMut<EditorCameraMode>,
) {
    if keyboard.just_pressed(KeyCode::F8) || keyboard.just_pressed(KeyCode::Backquote) {
        *camera_mode = match *camera_mode {
            EditorCameraMode::FreeCamera => EditorCameraMode::GameCamera,
            EditorCameraMode::GameCamera => EditorCameraMode::FreeCamera,
        };
    }
}
