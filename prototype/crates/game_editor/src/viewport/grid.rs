use bevy::camera::visibility::RenderLayers;
use bevy::dev_tools::infinite_grid::{InfiniteGrid, InfiniteGridPlugin, InfiniteGridSettings};
use bevy::prelude::*;

pub struct GridPlugin;

impl Plugin for GridPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<InfiniteGridPlugin>() {
            app.add_plugins(InfiniteGridPlugin);
        }
        app.add_systems(Startup, setup_infinite_grid);
    }
}

fn setup_infinite_grid(mut commands: Commands) {
    commands.spawn((
        InfiniteGrid,
        InfiniteGridSettings {
            x_axis_color: Color::srgb(0.9, 0.25, 0.25),
            z_axis_color: Color::srgb(0.25, 0.45, 0.9),
            major_line_color: Color::srgba(0.35, 0.38, 0.45, 0.4),
            minor_line_color: Color::srgba(0.25, 0.28, 0.32, 0.2),
            fadeout_distance: 120.0,
            ..default()
        },
        RenderLayers::layer(1),
    ));
}
