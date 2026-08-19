pub mod drag_drop;
pub mod view;

use std::fs;
use std::path::{Path, PathBuf};
use bevy::prelude::*;
use crate::vcs::VcsManager;

pub use drag_drop::{DraggedAsset, DragDropPlugin};
pub use view::{
    AssetBrowserBreadcrumbsText, AssetBrowserContainer, AssetBrowserFolderListContainer,
    AssetBrowserItemListContainer, AssetBrowserToolbarButton, AssetBrowserViewPlugin,
};

/// Categories of assets supported in the editor browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Default)]
pub enum AssetType {
    EntityTemplate,
    Mesh3d,
    Texture,
    Audio,
    Level,
    Layer,
    Directory,
    #[default]
    Unknown,
}


impl AssetType {
    pub fn from_path(path: &Path) -> Self {
        if path.is_dir() {
            return AssetType::Directory;
        }

        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or("").to_lowercase();
        if file_name.ends_with(".entity.bsn") {
            AssetType::EntityTemplate
        } else if file_name.ends_with(".level.bsn") {
            AssetType::Level
        } else if file_name.ends_with(".layer.bsn") {
            AssetType::Layer
        } else if file_name.ends_with(".glb") || file_name.ends_with(".gltf") || file_name.ends_with(".obj") {
            AssetType::Mesh3d
        } else if file_name.ends_with(".png") || file_name.ends_with(".jpg") || file_name.ends_with(".jpeg") || file_name.ends_with(".ktx2") {
            AssetType::Texture
        } else if file_name.ends_with(".ogg") || file_name.ends_with(".wav") || file_name.ends_with(".mp3") {
            AssetType::Audio
        } else {
            AssetType::Unknown
        }
    }

    pub fn badge_str(&self) -> &'static str {
        match self {
            AssetType::EntityTemplate => "[PREFAB]",
            AssetType::Mesh3d => "[MESH]",
            AssetType::Texture => "[TEX]",
            AssetType::Audio => "[AUDIO]",
            AssetType::Level => "[LEVEL]",
            AssetType::Layer => "[LAYER]",
            AssetType::Directory => "[DIR]",
            AssetType::Unknown => "[FILE]",
        }
    }

    pub fn badge_color(&self) -> Color {
        match self {
            AssetType::EntityTemplate => Color::srgb(0.35, 0.75, 1.0), // Cyan-blue
            AssetType::Mesh3d => Color::srgb(0.9, 0.6, 0.25),          // Orange
            AssetType::Texture => Color::srgb(0.8, 0.4, 0.85),         // Purple
            AssetType::Audio => Color::srgb(0.3, 0.85, 0.5),           // Green
            AssetType::Level => Color::srgb(1.0, 0.8, 0.2),            // Gold
            AssetType::Layer => Color::srgb(0.7, 0.7, 0.9),            // Lavender
            AssetType::Directory => Color::srgb(0.85, 0.85, 0.85),      // Light gray
            AssetType::Unknown => Color::srgb(0.5, 0.55, 0.6),         // Muted
        }
    }
}

/// Representation of an asset file or folder in the Asset Browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetItem {
    pub name: String,
    pub relative_path: String,
    pub asset_type: AssetType,
    pub size_bytes: u64,
    pub is_dir: bool,
}

/// Display presentation mode for the asset browser item list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetBrowserViewMode {
    #[default]
    Grid,
    List,
}

/// Global state for the Asset Browser panel.
#[derive(Resource, Debug, Clone)]
pub struct AssetBrowserState {
    pub root_directory: String,
    pub current_directory: String,
    pub selected_asset: Option<String>,
    pub search_query: String,
    pub view_mode: AssetBrowserViewMode,
    pub is_collapsed: bool,
    pub items: Vec<AssetItem>,
    pub folders: Vec<String>,
    pub needs_rescan: bool,
}

impl Default for AssetBrowserState {
    fn default() -> Self {
        Self {
            root_directory: "assets".to_string(),
            current_directory: "assets".to_string(),
            selected_asset: None,
            search_query: String::new(),
            view_mode: AssetBrowserViewMode::Grid,
            is_collapsed: false,
            items: Vec::new(),
            folders: Vec::new(),
            needs_rescan: true,
        }
    }
}

pub struct AssetBrowserPlugin;

impl Plugin for AssetBrowserPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AssetBrowserState>()
            .add_plugins((AssetBrowserViewPlugin, DragDropPlugin))
            .add_systems(Update, scan_asset_directory_system);
    }
}

/// Scans the filesystem `assets/` directory when requested and populates `AssetBrowserState`.
fn scan_asset_directory_system(
    mut browser: ResMut<AssetBrowserState>,
    vcs: Res<VcsManager>,
) {
    if !browser.needs_rescan && !vcs.is_changed() {
        return;
    }

    browser.needs_rescan = false;

    let root_path = PathBuf::from(&browser.root_directory);
    if !root_path.exists() {
        let _ = fs::create_dir_all(&root_path);
    }

    // 1. Discover all subfolders recursively for the folder tree
    let mut discovered_folders = Vec::new();
    discovered_folders.push(browser.root_directory.clone());
    collect_folders_recursive(&root_path, &mut discovered_folders);
    discovered_folders.sort();
    browser.folders = discovered_folders;

    // 2. Scan items inside current_directory
    let current_path = PathBuf::from(&browser.current_directory);
    let mut items = Vec::new();

    if let Ok(entries) = fs::read_dir(&current_path) {
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().to_string();
            let is_dir = path.is_dir();
            let asset_type = AssetType::from_path(&path);

            let rel_path = path.to_string_lossy().replace('\\', "/");
            let size = if is_dir { 0 } else { entry.metadata().map(|m| m.len()).unwrap_or(0) };

            items.push(AssetItem {
                name: file_name,
                relative_path: rel_path,
                asset_type,
                size_bytes: size,
                is_dir,
            });
        }
    }

    // Sort: directories first, then alphabetically
    items.sort_by(|a, b| match (a.is_dir, b.is_dir) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    });

    browser.items = items;
}

fn collect_folders_recursive(dir: &Path, folders: &mut Vec<String>) {
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let norm = path.to_string_lossy().replace('\\', "/");
                folders.push(norm);
                collect_folders_recursive(&path, folders);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_asset_type_detection() {
        assert_eq!(
            AssetType::from_path(Path::new("assets/entities/player_spawn.entity.bsn")),
            AssetType::EntityTemplate
        );
        assert_eq!(
            AssetType::from_path(Path::new("assets/levels/sandbox.level.bsn")),
            AssetType::Level
        );
        assert_eq!(
            AssetType::from_path(Path::new("assets/models/character.glb")),
            AssetType::Mesh3d
        );
        assert_eq!(
            AssetType::from_path(Path::new("assets/textures/stone_albedo.png")),
            AssetType::Texture
        );
        assert_eq!(
            AssetType::from_path(Path::new("assets/audio/cave_wind.ogg")),
            AssetType::Audio
        );
    }
}
