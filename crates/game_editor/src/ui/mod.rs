pub mod shell;
pub mod theme;

use bevy::prelude::*;

pub use shell::ShellPlugin;

pub struct EditorUiPlugin;

impl Plugin for EditorUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(ShellPlugin);
    }
}
