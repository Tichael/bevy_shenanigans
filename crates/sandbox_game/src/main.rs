use bevy::prelude::*;
use atelier_engine::{AtelierApp, GameplaySet};

fn main() {
    AtelierApp::new()
        .add_plugin(SandboxGamePlugin)
        .run();
}

pub struct SandboxGamePlugin;

impl Plugin for SandboxGamePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_game);
        app.add_systems(Update, move_cube.in_set(GameplaySet));
    }
}

#[derive(Component)]
struct Cube {
    lifetime: f32,
}

#[derive(Resource)]
struct Score(u32);

fn setup_game(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    println!("--- SETUP GAME CALLED! ---");
    // Reset or initialize score
    commands.insert_resource(Score(0));

    // Spawn 3D camera
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-2.0, 2.5, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Spawn light
    commands.spawn((
        PointLight {
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));

    // Spawn moving cube
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(1.0, 1.0, 1.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.8, 0.7, 0.6))),
        Transform::from_xyz(0.0, 0.5, 0.0),
        Cube { lifetime: 0.0 },
    ));
    
    // Spawn floor
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(5.0, 5.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.3, 0.5, 0.3))),
    ));
}

fn move_cube(
    time: Res<Time>,
    mut query: Query<(&mut Transform, &mut Cube)>,
    mut score: ResMut<Score>,
) {
    for (mut transform, mut cube) in &mut query {
        cube.lifetime += time.delta_secs();
        transform.translation.x = cube.lifetime.sin() * 2.0;
        
        // Print score every 60 frames roughly
        score.0 += 1;
        if score.0 % 60 == 0 {
            println!("Score (frames): {}", score.0);
        }
    }
}
