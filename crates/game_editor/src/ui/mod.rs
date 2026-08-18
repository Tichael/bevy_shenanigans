pub mod hierarchy;
pub mod inspector;
pub mod shell;
pub mod theme;

use bevy::prelude::*;

pub use hierarchy::HierarchyPlugin;
pub use inspector::InspectorPlugin;
pub use shell::ShellPlugin;

pub struct EditorUiPlugin;

impl Plugin for EditorUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ShellPlugin, HierarchyPlugin, InspectorPlugin));
    }
}
