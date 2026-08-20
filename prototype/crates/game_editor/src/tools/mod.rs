pub mod palette;
pub mod snapping;
pub mod volumes;

use bevy::prelude::*;

pub use palette::{PalettePlugin, PendingPrimitiveSpawns, SpawnPrimitiveEvent};
pub use snapping::{EditorSnappingSettings, SnappingPlugin};
pub use volumes::VolumesPlugin;

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            PalettePlugin,
            SnappingPlugin,
            VolumesPlugin,
        ));
    }
}
