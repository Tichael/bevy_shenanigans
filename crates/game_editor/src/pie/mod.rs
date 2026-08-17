use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use game_core::{CharacterController, GameSimulationState, MovementIntent, ThirdPersonCamera};

use crate::selection::SelectedEntity;
use crate::viewport::{EditorCameraMode, EditorFlyCamera, EditorViewportCamera, EditorViewportPanel};

/// High-level Editor Simulation Mode state machine.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Reflect)]
pub enum EditorSimulationMode {
    #[default]
    Edit,
    Play,
    Paused,
}

/// In-memory snapshot of an authored entity before entering Play mode.
#[derive(Clone, Debug)]
#[allow(dead_code)]
pub struct EntitySnapshot {
    pub entity: Entity,
    pub name: Option<Name>,
    pub transform: Transform,
    pub character_controller: Option<CharacterController>,
    pub movement_intent: Option<MovementIntent>,
}

/// Resource holding the pre-play level snapshot for zero-disk sub-millisecond instant reset.
#[derive(Resource, Default, Debug, Clone)]
pub struct SceneSnapshot {
    pub entities: Vec<EntitySnapshot>,
    pub editor_camera_transform: Transform,
    pub editor_camera_yaw: f32,
    pub editor_camera_pitch: f32,
    pub is_captured: bool,
}

/// Lifecycle state for single-frame simulation step requests during Paused mode.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepSimulationRequest {
    #[default]
    Idle,
    Requested,
    Executing,
}

impl StepSimulationRequest {
    pub fn request(&mut self) {
        *self = Self::Requested;
    }
}

type AuthoredEntitiesSnapshotQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static Name>,
        &'static Transform,
        Option<&'static CharacterController>,
        Option<&'static MovementIntent>,
    ),
    (With<Transform>, Without<Node>, Without<Camera>),
>;

type RestoreEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Transform,
        Option<&'static mut CharacterController>,
        Option<&'static mut MovementIntent>,
    ),
    Without<EditorViewportCamera>,
>;

type AllSceneEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    Entity,
    (With<Transform>, Without<Node>, Without<Camera>),
>;

pub struct PiePlugin;

impl Plugin for PiePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<EditorSimulationMode>()
            .init_resource::<SceneSnapshot>()
            .init_resource::<StepSimulationRequest>()
            .add_systems(
                PreUpdate,
                start_single_step.run_if(in_state(EditorSimulationMode::Paused)),
            )
            .add_systems(
                Update,
                (
                    handle_pie_hotkeys,
                    handle_pie_cursor_interaction,
                ),
            )
            .add_systems(
                PostUpdate,
                finish_single_step.run_if(in_state(EditorSimulationMode::Paused)),
            )
            .add_systems(OnEnter(EditorSimulationMode::Play), on_enter_play_mode)
            .add_systems(OnEnter(EditorSimulationMode::Paused), on_enter_paused_mode)
            .add_systems(OnEnter(EditorSimulationMode::Edit), on_enter_edit_mode);
    }
}

/// Hotkeys for Play-In-Editor state machine:
/// - F5: Toggle Play / Stop
/// - F6: Toggle Pause / Resume
/// - F7: Step 1 simulation frame while Paused
fn handle_pie_hotkeys(
    keyboard: Res<ButtonInput<KeyCode>>,
    sim_mode: Res<State<EditorSimulationMode>>,
    mut next_sim_mode: ResMut<NextState<EditorSimulationMode>>,
    mut step_request: ResMut<StepSimulationRequest>,
    mut window_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut camera_query: Query<&mut ThirdPersonCamera, With<EditorViewportCamera>>,
) {
    if keyboard.just_pressed(KeyCode::F5) {
        match sim_mode.get() {
            EditorSimulationMode::Edit => {
                next_sim_mode.set(EditorSimulationMode::Play);
                if let Ok(mut cursor_options) = window_query.single_mut() {
                    cursor_options.grab_mode = CursorGrabMode::Locked;
                    cursor_options.visible = false;
                }
                if let Ok(mut tpc) = camera_query.single_mut() {
                    tpc.cursor_locked = true;
                }
            }
            EditorSimulationMode::Play | EditorSimulationMode::Paused => {
                next_sim_mode.set(EditorSimulationMode::Edit);
                if let Ok(mut cursor_options) = window_query.single_mut() {
                    cursor_options.grab_mode = CursorGrabMode::None;
                    cursor_options.visible = true;
                }
                if let Ok(mut tpc) = camera_query.single_mut() {
                    tpc.cursor_locked = false;
                }
            }
        }
    }

    if keyboard.just_pressed(KeyCode::F6) {
        match sim_mode.get() {
            EditorSimulationMode::Play => {
                next_sim_mode.set(EditorSimulationMode::Paused);
            }
            EditorSimulationMode::Paused => {
                next_sim_mode.set(EditorSimulationMode::Play);
            }
            EditorSimulationMode::Edit => {}
        }
    }

    if keyboard.just_pressed(KeyCode::F7) && *sim_mode.get() == EditorSimulationMode::Paused {
        step_request.request();
    }
}

/// Handles cursor locking on viewport click and releasing on Escape during Play mode.
fn handle_pie_cursor_interaction(
    sim_mode: Res<State<EditorSimulationMode>>,
    camera_mode: Res<EditorCameraMode>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    panel_query: Query<&RelativeCursorPosition, With<EditorViewportPanel>>,
    mut window_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut camera_query: Query<&mut ThirdPersonCamera, With<EditorViewportCamera>>,
) {
    if *sim_mode.get() != EditorSimulationMode::Play {
        return;
    }

    let Ok(mut cursor_options) = window_query.single_mut() else { return };
    let Ok(rel_pos) = panel_query.single() else { return };

    // Escape releases cursor so user can interact with UI toolbar
    if keyboard.just_pressed(KeyCode::Escape) {
        cursor_options.grab_mode = CursorGrabMode::None;
        cursor_options.visible = true;
        for mut tpc in &mut camera_query {
            tpc.cursor_locked = false;
        }
    }

    // Clicking inside the viewport re-locks cursor for gameplay when in GameCamera mode
    if *camera_mode == EditorCameraMode::GameCamera
        && rel_pos.cursor_over
        && mouse_button.just_pressed(MouseButton::Left)
        && cursor_options.grab_mode != CursorGrabMode::Locked
    {
        cursor_options.grab_mode = CursorGrabMode::Locked;
        cursor_options.visible = false;
        for mut tpc in &mut camera_query {
            tpc.cursor_locked = true;
        }
    }
}

/// Enables simulation when entering or resuming Play mode. Captures pristine snapshot if starting fresh.
#[allow(clippy::too_many_arguments)]
fn on_enter_play_mode(
    mut sim_state: ResMut<GameSimulationState>,
    mut snapshot: ResMut<SceneSnapshot>,
    mut selected: ResMut<SelectedEntity>,
    mut camera_mode: ResMut<EditorCameraMode>,
    mut camera_query: Query<(&Transform, &mut ThirdPersonCamera, &EditorFlyCamera), With<EditorViewportCamera>>,
    entities_query: AuthoredEntitiesSnapshotQuery,
) {
    // 1. Enable real-time gameplay physics & player inputs in game_core
    sim_state.0 = true;

    // 2. Deselect any active entity so gizmos are hidden during play
    selected.0 = None;

    // 3. Lock camera to third-person follow mode by default
    *camera_mode = EditorCameraMode::GameCamera;

    // 4. Activate ThirdPersonCamera follow logic
    if let Ok((cam_tf, mut tpc, fly_cam)) = camera_query.single_mut() {
        tpc.is_active = true;
        let (yaw, pitch, _) = cam_tf.rotation.to_euler(EulerRot::YXZ);
        tpc.yaw = yaw;
        tpc.pitch = pitch;

        if !snapshot.is_captured {
            snapshot.editor_camera_transform = *cam_tf;
            snapshot.editor_camera_yaw = fly_cam.yaw;
            snapshot.editor_camera_pitch = fly_cam.pitch;
        }
    }

    // 5. Capture all authored scene entities into in-memory snapshot if starting from Edit mode
    if !snapshot.is_captured {
        snapshot.entities.clear();
        for (entity, name, transform, cc, mi) in &entities_query {
            snapshot.entities.push(EntitySnapshot {
                entity,
                name: name.cloned(),
                transform: *transform,
                character_controller: cc.cloned(),
                movement_intent: mi.cloned(),
            });
        }
        snapshot.is_captured = true;
    }
}

/// Freezes simulation mid-frame without restoring world state.
fn on_enter_paused_mode(
    mut sim_state: ResMut<GameSimulationState>,
    mut window_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut camera_query: Query<&mut ThirdPersonCamera, With<EditorViewportCamera>>,
) {
    sim_state.0 = false;
    if let Ok(mut cursor_options) = window_query.single_mut() {
        cursor_options.grab_mode = CursorGrabMode::None;
        cursor_options.visible = true;
    }
    if let Ok(mut tpc) = camera_query.single_mut() {
        tpc.cursor_locked = false;
    }
}

/// Stops simulation completely and restores pristine world state back to Edit mode.
#[allow(clippy::too_many_arguments)]
fn on_enter_edit_mode(
    mut sim_state: ResMut<GameSimulationState>,
    mut snapshot: ResMut<SceneSnapshot>,
    mut camera_mode: ResMut<EditorCameraMode>,
    mut camera_query: Query<(&mut Transform, &mut ThirdPersonCamera, &mut EditorFlyCamera), With<EditorViewportCamera>>,
    mut window_query: Query<&mut CursorOptions, With<PrimaryWindow>>,
    mut entities_query: RestoreEntitiesQuery,
    mut commands: Commands,
    all_scene_entities: AllSceneEntitiesQuery,
) {
    // 1. Pause gameplay physics and character controllers
    sim_state.0 = false;

    // 2. Restore Free Flight Camera mode
    *camera_mode = EditorCameraMode::FreeCamera;

    // 3. Deactivate ThirdPersonCamera follow & restore Editor Camera transform
    if let Ok((mut cam_tf, mut tpc, mut fly_cam)) = camera_query.single_mut() {
        tpc.is_active = false;
        tpc.cursor_locked = false;

        if snapshot.is_captured {
            *cam_tf = snapshot.editor_camera_transform;
            fly_cam.yaw = snapshot.editor_camera_yaw;
            fly_cam.pitch = snapshot.editor_camera_pitch;
            fly_cam.is_flying = false;
        }
    }

    // 4. Unlock cursor
    if let Ok(mut cursor_options) = window_query.single_mut() {
        cursor_options.grab_mode = CursorGrabMode::None;
        cursor_options.visible = true;
    }

    // 5. Restore pristine pre-play snapshot to all authored entities
    if snapshot.is_captured {
        let snapshot_entity_set: std::collections::HashSet<Entity> =
            snapshot.entities.iter().map(|e| e.entity).collect();

        for snap in &snapshot.entities {
            if let Ok((_, mut transform, mut cc_opt, mut mi_opt)) = entities_query.get_mut(snap.entity) {
                *transform = snap.transform;
                if let (Some(cc), Some(snap_cc)) = (cc_opt.as_deref_mut(), &snap.character_controller) {
                    *cc = snap_cc.clone();
                }
                if let (Some(mi), Some(snap_mi)) = (mi_opt.as_deref_mut(), &snap.movement_intent) {
                    *mi = snap_mi.clone();
                }
            }
        }

        // 6. Despawn any dynamic entities that were spawned during Play mode
        for entity in &all_scene_entities {
            if !snapshot_entity_set.contains(&entity) {
                commands.entity(entity).despawn();
            }
        }

        snapshot.is_captured = false;
    }
}

/// Runs at PreUpdate when Paused: activates simulation for exactly this 1 tick.
fn start_single_step(
    mut step_request: ResMut<StepSimulationRequest>,
    mut sim_state: ResMut<GameSimulationState>,
) {
    if *step_request == StepSimulationRequest::Requested {
        sim_state.0 = true;
        *step_request = StepSimulationRequest::Executing;
    }
}

/// Runs at PostUpdate when Paused: freezes simulation again after the 1 tick has executed.
fn finish_single_step(
    mut step_request: ResMut<StepSimulationRequest>,
    mut sim_state: ResMut<GameSimulationState>,
) {
    if *step_request == StepSimulationRequest::Executing {
        sim_state.0 = false;
        *step_request = StepSimulationRequest::Idle;
    }
}
