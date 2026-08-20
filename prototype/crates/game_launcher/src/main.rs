use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_enhanced_input::prelude::*;
use game_core::camera::gameplay_camera_bundle;
use game_core::{GameCorePlugin, GameSimulationState};

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Third-Person Action Sandbox".into(),
                resolution: WindowResolution::new(1280, 720),
                ..default()
            }),
            ..default()
        }))
        // In Game Launcher (Standalone release), gameplay simulation is active immediately
        .insert_resource(GameSimulationState(true))
        .add_plugins((EnhancedInputPlugin, GameCorePlugin))
        .add_systems(Startup, (setup_camera, setup_gameplay_hud))
        .run();
}

fn setup_camera(mut commands: Commands) {
    commands.spawn(gameplay_camera_bundle(
        Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));
}

fn setup_gameplay_hud(mut commands: Commands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(16.0),
                left: Val::Px(16.0),
                padding: UiRect::all(Val::Px(12.0)),
                border_radius: BorderRadius::all(Val::Px(6.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(4.0),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.09, 0.11, 0.85)),
            BorderColor::all(Color::srgba(0.3, 0.35, 0.45, 0.5)),
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("CONTROLS"),
                TextFont {
                    font_size: FontSize::Px(14.0),
                    ..default()
                },
                TextColor(Color::srgb(0.9, 0.92, 0.95)),
            ));
            parent.spawn((
                Text::new("• Move: WASD / Left Stick\n• Jump: Space / Gamepad South\n• Sprint: Left Shift / Left Trigger\n• Look: Mouse / Right Stick\n• Zoom: Scroll Wheel\n• Unlock Cursor: Escape\n• Lock Cursor: Left Click"),
                TextFont {
                    font_size: FontSize::Px(12.0),
                    ..default()
                },
                TextColor(Color::srgb(0.65, 0.70, 0.75)),
            ));
        });
}
