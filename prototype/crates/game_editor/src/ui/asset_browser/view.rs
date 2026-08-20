use bevy::prelude::*;
use crate::ui::asset_browser::{
    AssetBrowserState, AssetBrowserViewMode, AssetItem, AssetType, DraggedAsset,
};

use crate::ui::theme::EditorTheme;
use crate::vcs::{VcsLockState, VcsManager};

/// Marker component for the root Asset Browser container node.
#[derive(Component)]
pub struct AssetBrowserContainer;

/// Marker component for the folder tree container.
#[derive(Component)]
pub struct AssetBrowserFolderListContainer;

/// Marker component for the file items grid/list container.
#[derive(Component)]
pub struct AssetBrowserItemListContainer;

/// Marker component for the breadcrumb text.
#[derive(Component)]
pub struct AssetBrowserBreadcrumbsText;

/// Button selecting/navigating to a directory in the tree.
#[derive(Component, Debug, Clone)]
pub struct AssetFolderButton(pub String);

/// Button selecting / dragging an individual asset item.
#[derive(Component, Debug, Clone)]
pub struct AssetItemButton {
    pub path: String,
    pub name: String,
    pub asset_type: AssetType,
}

/// Button triggering quick in-browser actions.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssetBrowserToolbarButton {
    RefreshVcs,
    ViewGrid,
    ViewList,
    #[allow(dead_code)]
    CollapseToggle,
    LockSelected,
    UnlockSelected,
}


pub struct AssetBrowserViewPlugin;

impl Plugin for AssetBrowserViewPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                update_asset_browser_ui,
                handle_asset_browser_interactions,
            ),
        );
    }
}

/// Rebuilds the folder tree and asset item view whenever the browser state or VCS lock cache changes.
#[allow(clippy::too_many_arguments)]
fn update_asset_browser_ui(
    mut commands: Commands,
    browser: Res<AssetBrowserState>,
    vcs: Res<VcsManager>,
    folder_container_query: Query<Entity, With<AssetBrowserFolderListContainer>>,
    item_container_query: Query<Entity, With<AssetBrowserItemListContainer>>,
    mut breadcrumb_query: Query<&mut Text, With<AssetBrowserBreadcrumbsText>>,
    children_query: Query<&Children>,
) {
    if !browser.is_changed() && !vcs.is_changed() {
        return;
    }

    // 1. Update Breadcrumb Text
    if let Ok(mut text) = breadcrumb_query.single_mut() {
        text.0 = format!("📁 /{}", browser.current_directory);
    }

    // 2. Rebuild Folder Tree Subpane
    if let Ok(folder_container) = folder_container_query.single() {
        if let Ok(children) = children_query.get(folder_container) {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }

        commands.entity(folder_container).with_children(|tree| {
            for folder in &browser.folders {
                let is_active = folder == &browser.current_directory;
                let folder_name = folder.rsplit('/').next().unwrap_or(folder);
                let depth = folder.matches('/').count();

                let bg = if is_active {
                    EditorTheme::BG_BUTTON_ACTIVE
                } else {
                    EditorTheme::BG_BUTTON
                };
                let fg = if is_active {
                    EditorTheme::TEXT_PRIMARY
                } else {
                    EditorTheme::TEXT_SECONDARY
                };

                tree.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(22.0),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
                        padding: UiRect {
                            left: Val::Px(6.0 + (depth as f32 * 10.0)),
                            right: Val::Px(6.0),
                            top: Val::Px(2.0),
                            bottom: Val::Px(2.0),
                        },
                        align_items: AlignItems::Center,
                        column_gap: Val::Px(4.0),
                        ..default()
                    },
                    BackgroundColor(bg),
                    Button,
                    AssetFolderButton(folder.clone()),
                ))
                .with_children(|row| {
                    row.spawn((
                        Text::new("📁"),
                        TextFont {
                            font_size: FontSize::Px(10.0),
                            ..default()
                        },
                    ));
                    row.spawn((
                        Text::new(folder_name.to_string()),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(fg),
                    ));
                });
            }
        });
    }

    // 3. Rebuild Item Grid/List Subpane
    if let Ok(item_container) = item_container_query.single() {
        if let Ok(children) = children_query.get(item_container) {
            for child in children.iter() {
                commands.entity(child).despawn();
            }
        }

        commands.entity(item_container).with_children(|grid| {
            let search_filter = browser.search_query.trim().to_lowercase();

            let filtered_items: Vec<&AssetItem> = browser
                .items
                .iter()
                .filter(|item| {
                    search_filter.is_empty()
                        || item.name.to_lowercase().contains(&search_filter)
                        || item.asset_type.badge_str().to_lowercase().contains(&search_filter)
                })
                .collect();

            if filtered_items.is_empty() {
                grid.spawn((
                    Text::new("No files found in directory."),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_SECONDARY),
                ));
                return;
            }

            for item in filtered_items {
                let lock_state = vcs.get_file_lock_state(&item.relative_path);
                let is_selected = browser.selected_asset.as_deref() == Some(&item.relative_path);

                match browser.view_mode {
                    AssetBrowserViewMode::Grid => {
                        render_grid_item(grid, item, is_selected, &lock_state);
                    }
                    AssetBrowserViewMode::List => {
                        render_list_item(grid, item, is_selected, &lock_state);
                    }
                }
            }
        });
    }
}

/// Renders an asset card in Grid Mode.
fn render_grid_item(
    parent: &mut ChildSpawnerCommands,
    item: &AssetItem,
    is_selected: bool,
    lock_state: &VcsLockState,
) {
    let bg = if is_selected {
        EditorTheme::BG_BUTTON_ACTIVE
    } else {
        EditorTheme::BG_PANEL_HEADER
    };

    let border_color = if is_selected {
        EditorTheme::BORDER_ACTIVE
    } else {
        EditorTheme::BORDER_COLOR
    };

    let (lock_color, lock_label) = match lock_state {
        VcsLockState::CheckedOutByYou => (EditorTheme::VCS_LOCKED_YOU, "[YOU]"),
        VcsLockState::CheckedOutByOther(user) => (EditorTheme::VCS_LOCKED_OTHER, user.as_str()),
        VcsLockState::Hijacked => (EditorTheme::VCS_HIJACKED, "[HIJACK]"),
        VcsLockState::Outdated => (EditorTheme::VCS_OUTDATED, "[OUTDATED]"),
        VcsLockState::Unlocked => (EditorTheme::VCS_UNLOCKED, "[FREE]"),
    };


    parent
        .spawn((
            Node {
                width: Val::Px(130.0),
                height: Val::Px(90.0),
                border: UiRect::all(Val::Px(1.0)),
                border_radius: BorderRadius::all(Val::Px(4.0)),
                padding: UiRect::all(Val::Px(6.0)),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            BackgroundColor(bg),
            BorderColor::all(border_color),
            Button,
            AssetItemButton {
                path: item.relative_path.clone(),
                name: item.name.clone(),
                asset_type: item.asset_type,
            },
        ))
        .with_children(|card| {
            // Top Row: Type Badge + VCS Indicator
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|top| {
                top.spawn((
                    Text::new(item.asset_type.badge_str()),
                    TextFont {
                        font_size: FontSize::Px(9.0),
                        ..default()
                    },
                    TextColor(item.asset_type.badge_color()),
                ));

                top.spawn((
                    Text::new(format!("{} {}", lock_state.icon_str(), lock_label)),
                    TextFont {
                        font_size: FontSize::Px(9.0),
                        ..default()
                    },
                    TextColor(lock_color),
                ));
            });

            // Center: File Name (truncated if long)
            let display_name = if item.name.len() > 16 {
                format!("{}...", &item.name[..14])
            } else {
                item.name.clone()
            };

            card.spawn((
                Text::new(display_name),
                TextFont {
                    font_size: FontSize::Px(11.0),
                    ..default()
                },
                TextColor(EditorTheme::TEXT_PRIMARY),
            ));

            // Bottom: Size & Drag Hint
            card.spawn(Node {
                width: Val::Percent(100.0),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            })
            .with_children(|bot| {
                let size_str = if item.is_dir {
                    "folder".to_string()
                } else if item.size_bytes < 1024 {
                    format!("{} B", item.size_bytes)
                } else {
                    format!("{:.1} KB", item.size_bytes as f32 / 1024.0)
                };

                bot.spawn((
                    Text::new(size_str),
                    TextFont {
                        font_size: FontSize::Px(9.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_SECONDARY),
                ));

                if !item.is_dir {
                    bot.spawn((
                        Text::new("Drag ➔ 3D"),
                        TextFont {
                            font_size: FontSize::Px(8.5),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_ACCENT),
                    ));
                }
            });
        });
}

/// Renders an asset row in List Mode.
fn render_list_item(
    parent: &mut ChildSpawnerCommands,
    item: &AssetItem,
    is_selected: bool,
    lock_state: &VcsLockState,
) {
    let bg = if is_selected {
        EditorTheme::BG_BUTTON_ACTIVE
    } else {
        EditorTheme::BG_BUTTON
    };

    let (lock_color, lock_label) = match lock_state {
        VcsLockState::CheckedOutByYou => (EditorTheme::VCS_LOCKED_YOU, "Checked out by you"),
        VcsLockState::CheckedOutByOther(user) => (EditorTheme::VCS_LOCKED_OTHER, user.as_str()),
        VcsLockState::Hijacked => (EditorTheme::VCS_HIJACKED, "Hijacked"),
        VcsLockState::Outdated => (EditorTheme::VCS_OUTDATED, "Outdated"),
        VcsLockState::Unlocked => (EditorTheme::VCS_UNLOCKED, "Unlocked"),
    };


    parent
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(24.0),
                border_radius: BorderRadius::all(Val::Px(3.0)),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(2.0)),
                flex_direction: FlexDirection::Row,
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(bg),
            Button,
            AssetItemButton {
                path: item.relative_path.clone(),
                name: item.name.clone(),
                asset_type: item.asset_type,
            },
        ))
        .with_children(|row| {
            // Left: Icon + Type + Name
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Text::new(item.asset_type.badge_str()),
                    TextFont {
                        font_size: FontSize::Px(9.5),
                        ..default()
                    },
                    TextColor(item.asset_type.badge_color()),
                ));

                left.spawn((
                    Text::new(item.name.clone()),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_PRIMARY),
                ));
            });

            // Right: VCS Lock Badge + Size
            row.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|right| {
                right.spawn((
                    Text::new(format!("{} {}", lock_state.icon_str(), lock_label)),
                    TextFont {
                        font_size: FontSize::Px(10.0),
                        ..default()
                    },
                    TextColor(lock_color),
                ));

                let size_str = if item.is_dir {
                    "--".to_string()
                } else if item.size_bytes < 1024 {
                    format!("{} B", item.size_bytes)
                } else {
                    format!("{:.1} KB", item.size_bytes as f32 / 1024.0)
                };

                right.spawn((
                    Text::new(size_str),
                    TextFont {
                        font_size: FontSize::Px(10.0),
                        ..default()
                    },
                    TextColor(EditorTheme::TEXT_SECONDARY),
                ));
            });
        });
}

type ItemInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static AssetItemButton),
    (Changed<Interaction>, With<Button>),
>;

type FolderInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static AssetFolderButton),
    (Changed<Interaction>, With<Button>),
>;

type ToolbarInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static AssetBrowserToolbarButton),
    (Changed<Interaction>, With<Button>),
>;

/// Handles clicking folders, selecting asset items, initiating drag & drop, and triggering toolbar actions.
#[allow(clippy::too_many_arguments)]
fn handle_asset_browser_interactions(
    mut browser: ResMut<AssetBrowserState>,
    mut vcs: ResMut<VcsManager>,
    mut dragged_asset: ResMut<DraggedAsset>,
    item_interactions: ItemInteractionQuery,
    folder_interactions: FolderInteractionQuery,
    toolbar_interactions: ToolbarInteractionQuery,
) {
    // 1. Asset Item Clicks & Drag Trigger
    for (interaction, btn) in &item_interactions {
        match *interaction {
            Interaction::Pressed => {
                browser.selected_asset = Some(btn.path.clone());
                if btn.asset_type == AssetType::Directory {
                    browser.current_directory = btn.path.clone();
                    browser.needs_rescan = true;
                } else {
                    // Begin drag into 3D viewport
                    dragged_asset.start_drag(btn.path.clone(), btn.name.clone(), btn.asset_type);
                    log::info!("[AssetBrowser] Started dragging '{}'", btn.name);
                }
            }
            Interaction::Hovered => {}
            Interaction::None => {}
        }
    }

    // 2. Folder Navigation Clicks
    for (interaction, btn) in &folder_interactions {
        if *interaction == Interaction::Pressed {
            browser.current_directory = btn.0.clone();
            browser.needs_rescan = true;
        }
    }

    // 3. Toolbar Button Clicks
    for (interaction, btn) in &toolbar_interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }

        match btn {
            AssetBrowserToolbarButton::RefreshVcs => {
                vcs.request_refresh();
                browser.needs_rescan = true;
            }
            AssetBrowserToolbarButton::ViewGrid => {
                browser.view_mode = AssetBrowserViewMode::Grid;
            }
            AssetBrowserToolbarButton::ViewList => {
                browser.view_mode = AssetBrowserViewMode::List;
            }
            AssetBrowserToolbarButton::CollapseToggle => {
                browser.is_collapsed = !browser.is_collapsed;
            }
            AssetBrowserToolbarButton::LockSelected => {
                if let Some(ref path) = browser.selected_asset {
                    vcs.request_lock(path);
                }
            }
            AssetBrowserToolbarButton::UnlockSelected => {
                if let Some(ref path) = browser.selected_asset {
                    vcs.request_unlock(path);
                }
            }
        }
    }
}
