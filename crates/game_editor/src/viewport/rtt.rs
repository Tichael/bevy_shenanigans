use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDescriptor, TextureDimension, TextureFormat, TextureUsages,
};
use bevy::window::PrimaryWindow;

/// Resource storing the handle to the offscreen RTT viewport texture.
#[derive(Resource, Clone, Debug)]
pub struct EditorViewportImage {
    pub handle: Handle<Image>,
    pub current_size: UVec2,
}

/// Marker component attached to the UI ImageNode displaying the offscreen viewport texture.
#[derive(Component)]
pub struct EditorViewportDisplay;

/// Marker component attached to the UI container panel bounding the 3D viewport.
#[derive(Component)]
pub struct EditorViewportPanel;

pub struct RttPlugin;

impl Plugin for RttPlugin {
    fn build(&self, app: &mut App) {
        // Initialize default offscreen texture (1280x720)
        let initial_size = UVec2::new(1280, 720);
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();

        let size = Extent3d {
            width: initial_size.x,
            height: initial_size.y,
            depth_or_array_layers: 1,
        };

        let mut image = Image {
            texture_descriptor: TextureDescriptor {
                label: Some("EditorOffscreenViewportTexture"),
                size,
                dimension: TextureDimension::D2,
                format: TextureFormat::Bgra8UnormSrgb,
                mip_level_count: 1,
                sample_count: 1,
                usage: TextureUsages::TEXTURE_BINDING
                    | TextureUsages::RENDER_ATTACHMENT
                    | TextureUsages::COPY_DST,
                view_formats: &[],
            },
            ..default()
        };
        image.resize(size);
        let handle = images.add(image);

        app.insert_resource(EditorViewportImage {
            handle,
            current_size: initial_size,
        });

        app.add_systems(Update, resize_viewport_texture);
    }
}

/// Dynamically resizes the offscreen texture whenever the UI viewport panel dimensions change.
/// Ensures 1:1 physical pixel mapping without stretch, blurriness, or aspect ratio distortion.
fn resize_viewport_texture(
    window_query: Query<&Window, With<PrimaryWindow>>,
    panel_query: Query<&ComputedNode, With<EditorViewportPanel>>,
    mut viewport_image: ResMut<EditorViewportImage>,
    mut images: ResMut<Assets<Image>>,
) {
    let Ok(window) = window_query.single() else { return };
    let Ok(computed_node) = panel_query.single() else { return };

    let logical_size = computed_node.size();
    if logical_size.x <= 16.0 || logical_size.y <= 16.0 {
        return;
    }

    let scale_factor = window.scale_factor();
    let physical_w = ((logical_size.x * scale_factor).round() as u32).max(64);
    let physical_h = ((logical_size.y * scale_factor).round() as u32).max(64);

    let target_size = UVec2::new(physical_w, physical_h);
    if target_size != viewport_image.current_size
        && let Some(mut image) = images.get_mut(&viewport_image.handle)
    {
        let new_extent = Extent3d {
            width: physical_w,
            height: physical_h,
            depth_or_array_layers: 1,
        };
        image.resize(new_extent);
        viewport_image.current_size = target_size;
    }
}
