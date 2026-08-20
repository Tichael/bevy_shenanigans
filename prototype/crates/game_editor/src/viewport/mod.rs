pub mod camera;
pub mod grid;
pub mod rtt;

use bevy::prelude::*;

pub use camera::{CameraControlPlugin, EditorCameraMode, EditorFlyCamera, EditorViewportCamera};
pub use grid::GridPlugin;
pub use rtt::{EditorViewportDisplay, EditorViewportImage, EditorViewportPanel, RttPlugin};

pub struct ViewportPlugin;

impl Plugin for ViewportPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((RttPlugin, GridPlugin, CameraControlPlugin));
    }
}
