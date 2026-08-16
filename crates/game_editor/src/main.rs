use bevy::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy Shenanigans Editor".into(),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Startup, setup_editor_placeholder)
        .run();
}

fn setup_editor_placeholder(mut commands: Commands) {
    commands.spawn(Camera2d);
    commands.spawn((
        Text::new("Bevy Shenanigans Editor (Phase 0 Skeleton - Ready for Phase 1 Viewport & Feathers UI)"),
        TextFont {
            font_size: FontSize::Px(20.0),
            ..default()
        },
        TextColor(Color::srgb(0.9, 0.9, 0.9)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(20.0),
            left: Val::Px(20.0),
            ..default()
        },
    ));
}
