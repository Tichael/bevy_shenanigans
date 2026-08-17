use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bevy_enhanced_input::prelude::*;

use crate::player::Player;
use crate::GameSimulationState;

pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.add_input_context::<ThirdPersonCamera>()
            .add_observer(on_camera_look.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_camera_zoom.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_cursor_release.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_cursor_lock.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_systems(Startup, setup_camera)
            .add_systems(Update, (update_camera_transform, sync_camera_active));
    }
}

// --- Enhanced Input Actions for Camera ---

#[derive(InputAction)]
#[action_output(Vec2)]
pub struct CameraLookAction;

#[derive(InputAction)]
#[action_output(f32)]
pub struct CameraZoomAction;

#[derive(InputAction)]
#[action_output(bool)]
pub struct CursorReleaseAction;

#[derive(InputAction)]
#[action_output(bool)]
pub struct CursorLockAction;

// --- Third Person Camera Component & Context ---

#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct ThirdPersonCamera {
    pub distance: f32,
    pub pitch: f32,
    pub yaw: f32,
    pub min_distance: f32,
    pub max_distance: f32,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub sensitivity: f32,
    pub zoom_speed: f32,
    pub target_offset: Vec3,
    pub cursor_locked: bool,
}

impl Default for ThirdPersonCamera {
    fn default() -> Self {
        Self {
            distance: 8.0,
            pitch: -0.35, // looking slightly down
            yaw: 0.0,
            min_distance: 2.0,
            max_distance: 20.0,
            min_pitch: -1.4, // ~ -80 degrees
            max_pitch: 0.6,  // ~ 35 degrees
            sensitivity: 0.003,
            zoom_speed: 0.8,
            target_offset: Vec3::new(0.0, 1.4, 0.0),
            cursor_locked: true,
        }
    }
}

fn setup_camera(mut commands: Commands, sim_state: Option<Res<GameSimulationState>>) {
    let is_active = sim_state.map(|s| s.0).unwrap_or(true);
    commands.spawn((
        Name::new("Gameplay 3rd Person Camera"),
        Camera3d::default(),
        Camera {
            is_active,
            ..default()
        },
        Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
        ThirdPersonCamera::default(),
        actions!(ThirdPersonCamera[
            (
                Action::<CameraLookAction>::new(),
                bindings![
                    (Binding::mouse_motion(),),
                    (GamepadAxis::RightStickX, Scale::splat(15.0), DeadZone::default()),
                    (GamepadAxis::RightStickY, SwizzleAxis::YXZ, Scale::splat(15.0), DeadZone::default()),
                ],
            ),
            (
                Action::<CameraZoomAction>::new(),
                bindings![(Binding::mouse_wheel(), SwizzleAxis::YXZ)],
            ),
            (
                Action::<CursorReleaseAction>::new(),
                bindings![KeyCode::Escape],
            ),
            (
                Action::<CursorLockAction>::new(),
                bindings![MouseButton::Left],
            ),
        ]),
    ));
}

/// Syncs the gameplay camera's `is_active` status with `GameSimulationState`.
fn sync_camera_active(
    sim_state: Res<GameSimulationState>,
    mut camera_query: Query<&mut Camera, With<ThirdPersonCamera>>,
) {
    if sim_state.is_changed() {
        for mut camera in &mut camera_query {
            camera.is_active = sim_state.0;
        }
    }
}

// --- Observers for Camera & Cursor Actions ---

fn on_camera_look(
    look: On<Fire<CameraLookAction>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
) {
    let Ok(mut camera) = camera_query.get_mut(look.context) else { return };
    if camera.cursor_locked {
        let delta = look.value;
        camera.yaw -= delta.x * camera.sensitivity;
        camera.pitch -= delta.y * camera.sensitivity;
        camera.pitch = camera.pitch.clamp(camera.min_pitch, camera.max_pitch);
    }
}

fn on_camera_zoom(
    zoom: On<Fire<CameraZoomAction>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
) {
    let Ok(mut camera) = camera_query.get_mut(zoom.context) else { return };
    let scroll = zoom.value;
    if scroll.abs() > 0.001 {
        camera.distance -= scroll * camera.zoom_speed;
        camera.distance = camera.distance.clamp(camera.min_distance, camera.max_distance);
    }
}

fn on_cursor_release(
    _release: On<Start<CursorReleaseAction>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
    mut cursor_options_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut camera) = camera_query.single_mut() else { return };
    let Ok(mut cursor_options) = cursor_options_query.single_mut() else { return };

    camera.cursor_locked = false;
    cursor_options.grab_mode = CursorGrabMode::None;
    cursor_options.visible = true;
}

fn on_cursor_lock(
    _lock: On<Start<CursorLockAction>>,
    mut camera_query: Query<&mut ThirdPersonCamera>,
    mut cursor_options_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut camera) = camera_query.single_mut() else { return };
    let Ok(mut cursor_options) = cursor_options_query.single_mut() else { return };

    if !camera.cursor_locked {
        camera.cursor_locked = true;
        cursor_options.grab_mode = CursorGrabMode::Locked;
        cursor_options.visible = false;
    }
}

fn update_camera_transform(
    sim_state: Res<GameSimulationState>,
    player_query: Query<&Transform, (With<Player>, Without<ThirdPersonCamera>)>,
    mut camera_query: Query<(&ThirdPersonCamera, &mut Transform)>,
) {
    if !sim_state.0 {
        return;
    }
    let Ok(player_transform) = player_query.single() else { return };
    let Ok((camera, mut cam_transform)) = camera_query.single_mut() else { return };

    let target = player_transform.translation + camera.target_offset;
    let rotation = Quat::from_euler(EulerRot::YXZ, camera.yaw, camera.pitch, 0.0);
    let offset = rotation * Vec3::new(0.0, 0.0, camera.distance);

    cam_transform.translation = target + offset;
    cam_transform.look_at(target, Vec3::Y);
}
