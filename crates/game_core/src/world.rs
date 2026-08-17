use bevy::prelude::*;

pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, setup_world);
    }
}

/// Tag component for collidable static blocks in the blocked map.
#[derive(Component, Debug, Clone, Reflect)]
#[reflect(Component)]
pub struct StaticObstacle {
    pub half_extents: Vec3,
}

fn setup_world(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // 1. Ambient & Directional Lighting
    commands.spawn((
        Name::new("Directional Sun Light"),
        DirectionalLight {
            shadow_maps_enabled: true,
            illuminance: 10_000.0,
            ..default()
        },
        Transform::from_xyz(15.0, 30.0, 15.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Materials
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.25, 0.28, 0.32),
        perceptual_roughness: 0.9,
        ..default()
    });

    let block_materials = [
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.85, 0.45, 0.25), // Warm Orange
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.65, 0.85), // Cyan / Blue
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.45, 0.75, 0.45), // Sage Green
            perceptual_roughness: 0.7,
            ..default()
        }),
        materials.add(StandardMaterial {
            base_color: Color::srgb(0.75, 0.65, 0.35), // Sand / Yellow
            perceptual_roughness: 0.7,
            ..default()
        }),
    ];

    // 2. Main Ground Plane (60x60)
    let ground_size = 60.0;
    let ground_thickness = 1.0;
    commands.spawn((
        Name::new("Ground Plane (60x60)"),
        Mesh3d(meshes.add(Cuboid::new(ground_size, ground_thickness, ground_size))),
        MeshMaterial3d(ground_material),
        Transform::from_xyz(0.0, -ground_thickness / 2.0, 0.0),
        StaticObstacle {
            half_extents: Vec3::new(ground_size / 2.0, ground_thickness / 2.0, ground_size / 2.0),
        },
    ));

    // 3. Blocked structures for testing movement, climbing, jumping, and line of sight
    let block_configs = [
        // Stepped staircase / platforms
        ("Staircase Step 1", Vec3::new(6.0, 0.5, 6.0), Vec3::new(4.0, 1.0, 4.0), 0),
        ("Staircase Step 2", Vec3::new(6.0, 1.5, 10.0), Vec3::new(4.0, 3.0, 4.0), 1),
        ("Staircase Step 3", Vec3::new(6.0, 3.0, 14.0), Vec3::new(4.0, 6.0, 4.0), 2),
        ("Staircase Step 4", Vec3::new(6.0, 4.5, 18.0), Vec3::new(4.0, 9.0, 4.0), 3),
        
        // Tall pillars / obstacles to weave through
        ("Obstacle Pillar A", Vec3::new(-8.0, 3.0, -8.0), Vec3::new(2.0, 6.0, 2.0), 0),
        ("Obstacle Pillar B", Vec3::new(-12.0, 4.0, -5.0), Vec3::new(2.0, 8.0, 2.0), 1),
        ("Obstacle Pillar C", Vec3::new(-5.0, 2.5, -12.0), Vec3::new(2.0, 5.0, 2.0), 2),
        
        // Low parkour blocks & hurdles
        ("Parkour Hurdle 1", Vec3::new(-10.0, 0.5, 8.0), Vec3::new(6.0, 1.0, 2.0), 3),
        ("Parkour Hurdle 2", Vec3::new(-10.0, 1.0, 12.0), Vec3::new(6.0, 2.0, 2.0), 0),
        ("Parkour Hurdle 3", Vec3::new(-10.0, 1.5, 16.0), Vec3::new(6.0, 3.0, 2.0), 1),

        // Large raised arena / overlook
        ("Overlook Arena Platform", Vec3::new(16.0, 2.0, -10.0), Vec3::new(12.0, 4.0, 12.0), 2),

        // Perimeter barrier walls
        ("Barrier Wall North", Vec3::new(0.0, 1.5, 30.0), Vec3::new(60.0, 3.0, 1.0), 0),
        ("Barrier Wall South", Vec3::new(0.0, 1.5, -30.0), Vec3::new(60.0, 3.0, 1.0), 0),
        ("Barrier Wall East", Vec3::new(30.0, 1.5, 0.0), Vec3::new(1.0, 3.0, 60.0), 0),
        ("Barrier Wall West", Vec3::new(-30.0, 1.5, 0.0), Vec3::new(1.0, 3.0, 60.0), 0),
    ];

    for (name, pos, size, mat_idx) in block_configs {
        commands.spawn((
            Name::new(name),
            Mesh3d(meshes.add(Cuboid::new(size.x, size.y, size.z))),
            MeshMaterial3d(block_materials[mat_idx % block_materials.len()].clone()),
            Transform::from_translation(pos),
            StaticObstacle {
                half_extents: size / 2.0,
            },
        ));
    }
}
