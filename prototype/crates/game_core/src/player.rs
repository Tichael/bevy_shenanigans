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
                (
                    update_player_movement_direction,
                    character_rotation,
                    character_movement,
                )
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
    pub raw_input: Vec2,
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
        base_color: Color::srgb(0.2, 0.65, 0.95),
        metallic: 0.2,
        perceptual_roughness: 0.4,
        ..default()
    });

    // Sleek forward-facing headset visor on the character's face (-Z local forward)
    let visor_mesh = meshes.add(Cuboid::new(0.52, 0.16, 0.24));
    let visor_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.75, 0.18),
        metallic: 0.8,
        perceptual_roughness: 0.2,
        ..default()
    });

    commands
        .spawn((
            Name::new("Player"),
            Player,
            Mesh3d(capsule_mesh),
            MeshMaterial3d(player_material),
            Transform::from_xyz(0.0, 1.0, 0.0),
            CharacterController::default(),
            MovementIntent::default(),
            actions!(Player[
                (
                    Action::<MoveAction>::new(),
                    Bindings::spawn((
                        Cardinal::wasd_keys(),
                        Axial::left_stick(),
                    )),
                ),
                (
                    Action::<JumpAction>::new(),
                    bindings![KeyCode::Space, GamepadButton::South],
                ),
                (
                    Action::<SprintAction>::new(),
                    bindings![KeyCode::ShiftLeft, GamepadButton::LeftTrigger],
                ),
            ]),
        ))
        .with_children(|parent| {
            parent.spawn((
                Name::new("Player Headset Visor"),
                Mesh3d(visor_mesh),
                MeshMaterial3d(visor_material),
                Transform::from_xyz(0.0, 0.45, -0.32),
            ));
        });
}

// --- Enhanced Input Observers ---

fn apply_player_move(
    movement: On<Fire<MoveAction>>,
    mut player_query: Query<&mut MovementIntent>,
) {
    let Ok(mut intent) = player_query.get_mut(movement.context) else { return };
    intent.raw_input = movement.value;
}

fn stop_player_move(
    movement: On<Complete<MoveAction>>,
    mut player_query: Query<&mut MovementIntent>,
) {
    if let Ok(mut intent) = player_query.get_mut(movement.context) {
        intent.raw_input = Vec2::ZERO;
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

type Active3dCameraQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Transform, Option<&'static ThirdPersonCamera>),
    (With<Camera3d>, Without<Camera2d>),
>;

/// Continuously projects the player's raw 2D input into 3D world space relative to the active 3D camera's yaw.
fn update_player_movement_direction(
    keyboard: Res<ButtonInput<KeyCode>>,
    mouse_button: Res<ButtonInput<MouseButton>>,
    camera_query: Active3dCameraQuery,
    mut player_query: Query<&mut MovementIntent, With<Player>>,
) {
    // When holding RMB to fly/navigate the free camera, suppress character WASD movement
    if mouse_button.pressed(MouseButton::Right) {
        for mut intent in &mut player_query {
            intent.raw_input = Vec2::ZERO;
            intent.direction = Vec3::ZERO;
        }
        return;
    }

    let Some((cam_tf, tpc_opt)) = camera_query.iter().find(|(_, tpc)| tpc.is_some()).or_else(|| camera_query.iter().next()) else { return };
    let yaw = tpc_opt.map(|c| c.yaw).unwrap_or_else(|| {
        let (y, _, _) = cam_tf.rotation.to_euler(EulerRot::YXZ);
        y
    });
    let yaw_rot = Quat::from_rotation_y(yaw);

    // Compute raw 2D input directly from keyboard (WASD & Arrows) or fallback
    let mut kb_input = Vec2::ZERO;
    if keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp) {
        kb_input.y += 1.0;
    }
    if keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown) {
        kb_input.y -= 1.0;
    }
    if keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight) {
        kb_input.x += 1.0;
    }
    if keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft) {
        kb_input.x -= 1.0;
    }

    for mut intent in &mut player_query {
        let active_input = if kb_input.length_squared() > 0.001 {
            kb_input.normalize()
        } else {
            intent.raw_input
        };

        if active_input.length_squared() > 0.001 {
            // raw_input.x is right (+X) / left (-X), raw_input.y is forward (-Z) / backward (+Z)
            let world_dir = yaw_rot * Vec3::new(active_input.x, 0.0, -active_input.y);
            intent.direction = world_dir.normalize();
        } else {
            intent.direction = Vec3::ZERO;
        }
    }
}

/// Rotates character smoothly toward its movement heading (local -Z aligned) using looking_to.
fn character_rotation(
    time: Res<Time>,
    mut query: Query<(&MovementIntent, &CharacterController, &mut Transform)>,
) {
    let dt = time.delta_secs();

    for (intent, controller, mut transform) in &mut query {
        let horizontal_dir = Vec3::new(intent.direction.x, 0.0, intent.direction.z);
        if horizontal_dir.length_squared() > 0.001 {
            let target_rot = Transform::IDENTITY
                .looking_to(horizontal_dir.normalize(), Vec3::Y)
                .rotation;
            transform.rotation = transform
                .rotation
                .slerp(target_rot, (controller.rotation_speed * dt).clamp(0.0, 1.0));
        }
    }
}

fn character_movement(
    time: Res<Time>,
    obstacles: Query<(&Transform, &StaticObstacle), Without<CharacterController>>,
    mut query: Query<(&MovementIntent, &mut CharacterController, &mut Transform)>,
) {
    let dt = time.delta_secs();

    for (intent, mut controller, mut transform) in &mut query {
        // --- 1. Horizontal Velocity Integration & Deceleration ---
        let target_speed = if intent.is_sprinting {
            controller.sprint_speed
        } else {
            controller.walk_speed
        };

        let target_velocity_h = intent.direction * target_speed;
        let mut current_velocity_h = Vec3::new(controller.velocity.x, 0.0, controller.velocity.z);

        current_velocity_h = current_velocity_h.move_towards(
            target_velocity_h,
            controller.acceleration * dt,
        );

        controller.velocity.x = current_velocity_h.x;
        controller.velocity.z = current_velocity_h.z;

        // --- 2. Ground & Stepping Detection via Proximity Sweeps ---
        let feet_y = transform.translation.y - (controller.height * 0.5);
        let mut highest_walkable_ground_y = 0.0;
        let mut standing_on_obstacle = false;

        for (obs_tf, obs) in &obstacles {
            let obs_min = obs_tf.translation - obs.half_extents;
            let obs_max = obs_tf.translation + obs.half_extents;

            // Only check elevated obstacles (y > 0.05), ground plane is floor level 0.0
            if obs_max.y > 0.05 {
                let closest_x = transform.translation.x.clamp(obs_min.x, obs_max.x);
                let closest_z = transform.translation.z.clamp(obs_min.z, obs_max.z);
                let dist_sq = (transform.translation.x - closest_x).powi(2)
                    + (transform.translation.z - closest_z).powi(2);

                if dist_sq <= (controller.radius * 0.95).powi(2) {
                    let top_surface_y = obs_max.y;
                    let step_diff = top_surface_y - feet_y;

                    if step_diff >= -0.15 && step_diff <= controller.max_step_height
                        && top_surface_y > highest_walkable_ground_y
                    {
                        highest_walkable_ground_y = top_surface_y;
                        standing_on_obstacle = true;
                    }
                }
            }
        }

        let target_ground_y = highest_walkable_ground_y + (controller.height * 0.5);

        // --- 3. Grounding & Coyote State ---
        if transform.translation.y <= target_ground_y + 0.05 && controller.velocity.y <= 0.0 {
            controller.is_grounded = true;
            controller.coyote_timer = 0.12;
            controller.velocity.y = 0.0;
            // Smooth step-up snap
            transform.translation.y = transform.translation.y.max(target_ground_y);
        } else {
            controller.is_grounded = false;
            controller.coyote_timer = (controller.coyote_timer - dt).max(0.0);
        }

        // --- 4. Responsive Jump Buffer Execution ---
        controller.jump_buffer_timer = (controller.jump_buffer_timer - dt).max(0.0);
        if controller.jump_buffer_timer > 0.0 && (controller.is_grounded || controller.coyote_timer > 0.0) {
            controller.velocity.y = controller.jump_impulse;
            controller.is_grounded = false;
            controller.coyote_timer = 0.0;
            controller.jump_buffer_timer = 0.0;
        }

        // --- 5. Gravity Application ---
        if !controller.is_grounded {
            controller.velocity.y -= controller.gravity * dt;
        }

        // --- 6. Horizontal Capsule-to-Box AABB Obstacle Collision Resolution ---
        let mut new_pos = transform.translation + controller.velocity * dt;

        for (obs_tf, obs) in &obstacles {
            let obs_min = obs_tf.translation - obs.half_extents;
            let obs_max = obs_tf.translation + obs.half_extents;

            // Only collide horizontally with obstacles above floor level
            if obs_max.y > 0.1 {
                let char_bottom = new_pos.y - (controller.height * 0.5) + controller.max_step_height;
                let char_top = new_pos.y + (controller.height * 0.5);

                if char_bottom < obs_max.y && char_top > obs_min.y {
                    let closest_x = new_pos.x.clamp(obs_min.x, obs_max.x);
                    let closest_z = new_pos.z.clamp(obs_min.z, obs_max.z);

                    let diff_x = new_pos.x - closest_x;
                    let diff_z = new_pos.z - closest_z;
                    let dist_sq = diff_x * diff_x + diff_z * diff_z;

                    if dist_sq < (controller.radius * controller.radius) && dist_sq > 1e-6 {
                        let dist = dist_sq.sqrt();
                        let overlap = controller.radius - dist;
                        let normal = Vec3::new(diff_x / dist, 0.0, diff_z / dist);

                        new_pos += normal * overlap;

                        let normal_dot_vel = controller.velocity.dot(normal);
                        if normal_dot_vel < 0.0 {
                            controller.velocity -= normal * normal_dot_vel;
                        }
                    }
                }
            }
        }

        // Apply ground floor floor constraint
        if new_pos.y < (controller.height * 0.5) && !standing_on_obstacle {
            new_pos.y = controller.height * 0.5;
            controller.velocity.y = 0.0;
            controller.is_grounded = true;
        }

        transform.translation = new_pos;
    }
}
