use bevy::prelude::*;
use bevy_enhanced_input::prelude::*;

use crate::camera::ThirdPersonCamera;
use crate::world::StaticObstacle;
use crate::GameSimulationState;

pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_input_context::<Player>()
            .add_observer(apply_player_move.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(stop_player_move.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_jump.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_sprint_start.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_observer(on_sprint_end.run_if(|sim: Res<GameSimulationState>| sim.0))
            .add_systems(Startup, spawn_player)
            .add_systems(
                Update,
                (character_rotation, character_movement)
                    .chain()
                    .run_if(|sim: Res<GameSimulationState>| sim.0),
            );
    }
}

/// Tag & Input Context component identifying the player entity.
#[derive(Component, Debug, Default, Clone, Copy, Reflect)]
#[reflect(Component)]
pub struct Player;

// --- Enhanced Input Actions ---

#[derive(InputAction)]
#[action_output(Vec2)]
pub struct MoveAction;

#[derive(InputAction)]
#[action_output(bool)]
pub struct JumpAction;

#[derive(InputAction)]
#[action_output(bool)]
pub struct SprintAction;

// --- Gameplay & Physics Components ---

/// Generic intent to move in a world-space direction.
/// Shared across Player and future NPC AI agents.
#[derive(Component, Default, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct MovementIntent {
    pub direction: Vec3,
    pub is_sprinting: bool,
}

/// Kinematic character controller data with responsive jumping and step-up support.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct CharacterController {
    pub velocity: Vec3,
    pub walk_speed: f32,
    pub sprint_speed: f32,
    pub acceleration: f32,
    pub jump_impulse: f32,
    pub gravity: f32,
    pub is_grounded: bool,
    pub radius: f32,
    pub height: f32,
    pub rotation_speed: f32,
    pub max_step_height: f32,
    pub jump_buffer_timer: f32,
    pub coyote_timer: f32,
}

impl Default for CharacterController {
    fn default() -> Self {
        Self {
            velocity: Vec3::ZERO,
            walk_speed: 6.5,
            sprint_speed: 11.5,
            acceleration: 35.0,
            jump_impulse: 8.5,
            gravity: 24.0,
            is_grounded: false,
            radius: 0.4,
            height: 1.8,
            rotation_speed: 12.0,
            max_step_height: 0.55,
            jump_buffer_timer: 0.0,
            coyote_timer: 0.0,
        }
    }
}

fn spawn_player(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let capsule_mesh = meshes.add(Capsule3d::new(0.4, 1.0));
    let player_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.25, 0.25), // Vibrant Coral Red
        perceptual_roughness: 0.4,
        metallic: 0.1,
        ..default()
    });

    let visor_mesh = meshes.add(Cuboid::new(0.45, 0.2, 0.25));
    let visor_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.1, 0.12, 0.15), // Dark Visor
        perceptual_roughness: 0.2,
        ..default()
    });

    // Spawn player entity with Name, Enhanced Input Context, Actions, and Bindings
    commands
        .spawn((
            Name::new("Player Character"),
            Mesh3d(capsule_mesh),
            MeshMaterial3d(player_material),
            Transform::from_xyz(0.0, 2.0, 0.0),
            Player,
            MovementIntent::default(),
            CharacterController::default(),
            actions!(Player[
                (
                    Action::<MoveAction>::new(),
                    bindings![
                        // WASD
                        (KeyCode::KeyW, SwizzleAxis::YXZ),
                        (KeyCode::KeyS, SwizzleAxis::YXZ, Negate::all()),
                        (KeyCode::KeyD,),
                        (KeyCode::KeyA, Negate::all()),
                        // Arrow keys
                        (KeyCode::ArrowUp, SwizzleAxis::YXZ),
                        (KeyCode::ArrowDown, SwizzleAxis::YXZ, Negate::all()),
                        (KeyCode::ArrowRight,),
                        (KeyCode::ArrowLeft, Negate::all()),
                        // Gamepad Left Stick
                        (GamepadAxis::LeftStickX, DeadZone::default()),
                        (GamepadAxis::LeftStickY, SwizzleAxis::YXZ, DeadZone::default()),
                    ],
                ),
                (
                    Action::<JumpAction>::new(),
                    bindings![KeyCode::Space, GamepadButton::South],
                ),
                (
                    Action::<SprintAction>::new(),
                    bindings![
                        KeyCode::ShiftLeft,
                        KeyCode::ShiftRight,
                        GamepadButton::LeftTrigger2,
                    ],
                ),
            ]),
        ))
        .with_children(|parent| {
            // Front visor / "eyes" so player orientation is obvious
            parent.spawn((
                Name::new("Player Visor"),
                Mesh3d(visor_mesh),
                MeshMaterial3d(visor_material),
                Transform::from_xyz(0.0, 0.45, 0.3),
            ));
        });
}

// --- Enhanced Input Observers ---

fn apply_player_move(
    movement: On<Fire<MoveAction>>,
    camera_query: Query<&ThirdPersonCamera>,
    mut player_query: Query<&mut MovementIntent>,
) {
    let Ok(mut intent) = player_query.get_mut(movement.context) else { return };
    let Ok(camera) = camera_query.single() else { return };

    let input_vec = movement.value;
    if input_vec.length_squared() > 0.001 {
        let yaw_rot = Quat::from_rotation_y(camera.yaw);
        let world_dir = yaw_rot * Vec3::new(input_vec.x, 0.0, -input_vec.y);
        intent.direction = world_dir.normalize();
    } else {
        intent.direction = Vec3::ZERO;
    }
}

fn stop_player_move(
    movement: On<Complete<MoveAction>>,
    mut player_query: Query<&mut MovementIntent>,
) {
    if let Ok(mut intent) = player_query.get_mut(movement.context) {
        intent.direction = Vec3::ZERO;
    }
}

fn on_jump(
    jump: On<Start<JumpAction>>,
    mut player_query: Query<&mut CharacterController>,
) {
    if let Ok(mut controller) = player_query.get_mut(jump.context) {
        // Buffer the jump input so pressing slightly early or on step edges always triggers
        controller.jump_buffer_timer = 0.16;
    }
}

fn on_sprint_start(
    sprint: On<Start<SprintAction>>,
    mut player_query: Query<&mut MovementIntent>,
) {
    if let Ok(mut intent) = player_query.get_mut(sprint.context) {
        intent.is_sprinting = true;
    }
}

fn on_sprint_end(
    sprint: On<Complete<SprintAction>>,
    mut player_query: Query<&mut MovementIntent>,
) {
    if let Ok(mut intent) = player_query.get_mut(sprint.context) {
        intent.is_sprinting = false;
    }
}

// --- Movement & Physics Systems ---

fn character_rotation(
    time: Res<Time>,
    mut query: Query<(&MovementIntent, &CharacterController, &mut Transform)>,
) {
    let dt = time.delta_secs();

    for (intent, controller, mut transform) in &mut query {
        let horizontal_dir = Vec3::new(intent.direction.x, 0.0, intent.direction.z);
        if horizontal_dir.length_squared() > 0.001 {
            let target_angle = horizontal_dir.x.atan2(horizontal_dir.z);
            let target_rot = Quat::from_rotation_y(target_angle);
            transform.rotation = transform
                .rotation
                .slerp(target_rot, (controller.rotation_speed * dt).clamp(0.0, 1.0));
        }
    }
}

fn character_movement(
    time: Res<Time>,
    obstacles: Query<(&Transform, &StaticObstacle), Without<CharacterController>>,
    mut characters: Query<(&mut Transform, &MovementIntent, &mut CharacterController)>,
) {
    let dt = time.delta_secs().min(0.05);

    for (mut transform, intent, mut controller) in &mut characters {
        // Update jump buffer & coyote timers
        if controller.is_grounded {
            controller.coyote_timer = 0.12;
        } else {
            controller.coyote_timer = (controller.coyote_timer - dt).max(0.0);
        }

        if controller.jump_buffer_timer > 0.0 {
            controller.jump_buffer_timer = (controller.jump_buffer_timer - dt).max(0.0);
            // Execute jump if buffered and within coyote/ground window
            if controller.coyote_timer > 0.0 {
                controller.velocity.y = controller.jump_impulse;
                controller.is_grounded = false;
                controller.jump_buffer_timer = 0.0;
                controller.coyote_timer = 0.0;
            }
        }

        // Horizontal velocity with acceleration/deceleration
        let speed = if intent.is_sprinting {
            controller.sprint_speed
        } else {
            controller.walk_speed
        };
        let target_horiz = Vec3::new(intent.direction.x, 0.0, intent.direction.z) * speed;
        let current_horiz = Vec3::new(controller.velocity.x, 0.0, controller.velocity.z);
        let updated_horiz = current_horiz.move_towards(target_horiz, controller.acceleration * dt);
        controller.velocity.x = updated_horiz.x;
        controller.velocity.z = updated_horiz.z;

        // Apply gravity
        if !controller.is_grounded {
            controller.velocity.y -= controller.gravity * dt;
        }

        let half_height = controller.height / 2.0;
        let radius = controller.radius;

        // 1. Horizontal movement with Step-Up support
        let move_delta = Vec3::new(controller.velocity.x * dt, 0.0, controller.velocity.z * dt);
        if move_delta.length_squared() > 0.00001 {
            move_and_slide_horizontal(
                &mut transform.translation,
                move_delta,
                radius,
                half_height,
                controller.max_step_height,
                controller.is_grounded,
                &obstacles,
            );
        }

        // 2. Vertical movement & grounding check
        transform.translation.y += controller.velocity.y * dt;
        controller.is_grounded = false;

        let foot_y = transform.translation.y - half_height;
        let head_y = transform.translation.y + half_height;

        for (obs_trans, obs) in &obstacles {
            let obs_pos = obs_trans.translation;
            let obs_min_x = obs_pos.x - obs.half_extents.x;
            let obs_max_x = obs_pos.x + obs.half_extents.x;
            let obs_min_z = obs_pos.z - obs.half_extents.z;
            let obs_max_z = obs_pos.z + obs.half_extents.z;
            let obs_top = obs_pos.y + obs.half_extents.y;
            let obs_bottom = obs_pos.y - obs.half_extents.y;

            // Check if player's horizontal bounds overlap the obstacle
            let x_overlap = (transform.translation.x + radius) > obs_min_x
                && (transform.translation.x - radius) < obs_max_x;
            let z_overlap = (transform.translation.z + radius) > obs_min_z
                && (transform.translation.z - radius) < obs_max_z;

            if x_overlap && z_overlap {
                // Falling / Landing on floor
                if controller.velocity.y <= 0.0
                    && foot_y <= obs_top
                    && (transform.translation.y >= obs_pos.y || foot_y >= obs_bottom)
                {
                    transform.translation.y = obs_top + half_height;
                    controller.velocity.y = 0.0;
                    controller.is_grounded = true;
                }
                // Hitting ceiling while jumping
                else if controller.velocity.y > 0.0
                    && head_y >= obs_bottom
                    && transform.translation.y < obs_pos.y
                {
                    transform.translation.y = obs_bottom - half_height;
                    controller.velocity.y = 0.0;
                }
            }
        }

        // 3. Fallback respawn if falling into void
        if transform.translation.y < -25.0 {
            transform.translation = Vec3::new(0.0, 5.0, 0.0);
            controller.velocity = Vec3::ZERO;
        }
    }
}

fn move_and_slide_horizontal(
    pos: &mut Vec3,
    delta: Vec3,
    radius: f32,
    half_height: f32,
    max_step_height: f32,
    was_grounded: bool,
    obstacles: &Query<(&Transform, &StaticObstacle), Without<CharacterController>>,
) {
    let target_x = pos.x + delta.x;
    let target_z = pos.z + delta.z;
    let foot_y = pos.y - half_height;

    let mut highest_step = 0.0f32;
    let mut step_needed = false;

    for (obs_trans, obs) in obstacles {
        let obs_pos = obs_trans.translation;
        let obs_top = obs_pos.y + obs.half_extents.y;
        let obs_min_x = obs_pos.x - obs.half_extents.x;
        let obs_max_x = obs_pos.x + obs.half_extents.x;
        let obs_min_z = obs_pos.z - obs.half_extents.z;
        let obs_max_z = obs_pos.z + obs.half_extents.z;

        let x_overlap = (target_x + radius) > obs_min_x && (target_x - radius) < obs_max_x;
        let z_overlap = (target_z + radius) > obs_min_z && (target_z - radius) < obs_max_z;

        if x_overlap && z_overlap {
            let step_height = obs_top - foot_y;
            if was_grounded && step_height > 0.001 && step_height <= max_step_height {
                step_needed = true;
                highest_step = highest_step.max(step_height);
            }
        }
    }

    if step_needed {
        pos.y += highest_step;
        pos.x = target_x;
        pos.z = target_z;
        return;
    }

    // Move X
    pos.x = target_x;
    for (obs_trans, obs) in obstacles {
        let obs_pos = obs_trans.translation;
        let obs_top = obs_pos.y + obs.half_extents.y;
        let obs_bottom = obs_pos.y - obs.half_extents.y;

        if (pos.y + half_height) > obs_bottom && (pos.y - half_height) < obs_top - 0.05 {
            let obs_min_x = obs_pos.x - obs.half_extents.x;
            let obs_max_x = obs_pos.x + obs.half_extents.x;
            let obs_min_z = obs_pos.z - obs.half_extents.z;
            let obs_max_z = obs_pos.z + obs.half_extents.z;

            if (pos.z + radius) > obs_min_z && (pos.z - radius) < obs_max_z {
                if (pos.x + radius) > obs_min_x && pos.x < obs_pos.x {
                    pos.x = obs_min_x - radius;
                } else if (pos.x - radius) < obs_max_x && pos.x > obs_pos.x {
                    pos.x = obs_max_x + radius;
                }
            }
        }
    }

    // Move Z
    pos.z = target_z;
    for (obs_trans, obs) in obstacles {
        let obs_pos = obs_trans.translation;
        let obs_top = obs_pos.y + obs.half_extents.y;
        let obs_bottom = obs_pos.y - obs.half_extents.y;

        if (pos.y + half_height) > obs_bottom && (pos.y - half_height) < obs_top - 0.05 {
            let obs_min_x = obs_pos.x - obs.half_extents.x;
            let obs_max_x = obs_pos.x + obs.half_extents.x;
            let obs_min_z = obs_pos.z - obs.half_extents.z;
            let obs_max_z = obs_pos.z + obs.half_extents.z;

            if (pos.x + radius) > obs_min_x && (pos.x - radius) < obs_max_x {
                if (pos.z + radius) > obs_min_z && pos.z < obs_pos.z {
                    pos.z = obs_min_z - radius;
                } else if (pos.z - radius) < obs_max_z && pos.z > obs_pos.z {
                    pos.z = obs_max_z + radius;
                }
            }
        }
    }
}
