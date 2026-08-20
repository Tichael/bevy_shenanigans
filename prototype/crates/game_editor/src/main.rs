use bevy::feathers::FeathersPlugins;
use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_enhanced_input::prelude::*;
use game_core::{GameCorePlugin, GameSimulationState};

mod commands;
mod pie;
mod selection;
mod tools;
mod ui;
mod vcs;
mod viewport;

use commands::CommandsPlugin;
use pie::PiePlugin;
use selection::SelectionPlugin;
use tools::ToolsPlugin;
use ui::EditorUiPlugin;
use vcs::VcsPlugin;
use viewport::ViewportPlugin;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Bevy Editor - Level Authoring Environment".into(),
                resolution: WindowResolution::new(1440, 900),
                ..default()
            }),
            ..default()
        }))
        // In Editor Mode, gameplay physics and character input simulation are paused by default
        .insert_resource(GameSimulationState(false))
        .add_plugins((
            EnhancedInputPlugin,
            FeathersPlugins,
            GameCorePlugin,
            ViewportPlugin,
            PiePlugin,
            SelectionPlugin,
            CommandsPlugin,
            ToolsPlugin,
            VcsPlugin,
            EditorUiPlugin,
        ))
        .run();
}

