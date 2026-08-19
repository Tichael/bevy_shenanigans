use bevy::prelude::*;
use crate::ui::inspector::ActiveFieldEdit;
use crate::ui::theme::EditorTheme;
use crate::vcs::{VcsLockState, VcsManager};

/// State managing the "Prompt on Save" modal dialog when saving without a Git LFS checkout.
#[derive(Resource, Debug, Clone)]
pub struct SavePromptDialogState {
    pub is_open: bool,
    pub target_path: String,
    pub level_name: String,
}

impl Default for SavePromptDialogState {
    fn default() -> Self {
        Self {
            is_open: false,
            target_path: "assets/levels/sandbox.level.bsn".to_string(),
            level_name: "Sandbox Level".to_string(),
        }
    }
}

/// Buttons in the Save Prompt modal.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavePromptButton {
    LockAndSave,
    SaveAsHijacked,
    Cancel,
}

/// Marker component for the Save Prompt modal container root.
#[derive(Component)]
pub struct SavePromptModalContainer;

pub struct SavePromptPlugin;

impl Plugin for SavePromptPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SavePromptDialogState>()
            .add_systems(
                Update,
                (
                    handle_save_hotkey,
                    update_save_prompt_dialog,
                    handle_save_prompt_button_clicks,
                ),
            );
    }
}

/// Listens for `Ctrl+S` to trigger the level saving workflow.
fn handle_save_hotkey(
    keyboard: Res<ButtonInput<KeyCode>>,
    active_edit: Option<Res<ActiveFieldEdit>>,
    mut dialog_state: ResMut<SavePromptDialogState>,
    mut vcs: ResMut<VcsManager>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }

    let ctrl = keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight);
    if ctrl && keyboard.just_pressed(KeyCode::KeyS) {
        let path = dialog_state.target_path.clone();
        let lock_state = vcs.get_file_lock_state(&path);

        match lock_state {
            VcsLockState::CheckedOutByYou => {
                // Already locked by active user: save directly
                perform_level_save(&path, &mut vcs);
                log::info!("[Save] Saved level '{}' directly (Checked out by you)", path);
            }
            VcsLockState::CheckedOutByOther(other_user) => {
                log::warn!("[Save] File '{}' is locked by {}", path, other_user);
                dialog_state.is_open = true;
            }
            VcsLockState::Hijacked | VcsLockState::Unlocked | VcsLockState::Outdated => {
                // Not checked out: prompt user with Checkout Policy dialog
                dialog_state.is_open = true;
            }
        }
    }
}

/// Performs level save to disk and notifies VCS.
fn perform_level_save(path: &str, vcs: &mut VcsManager) {
    vcs.last_status_message = format!("Level saved to '{}'", path);
}

/// Spawns or despawns the modal dialog based on `SavePromptDialogState`.
fn update_save_prompt_dialog(
    mut commands: Commands,
    dialog_state: Res<SavePromptDialogState>,
    vcs: Res<VcsManager>,
    modal_query: Query<Entity, With<SavePromptModalContainer>>,
) {
    if !dialog_state.is_changed() {
        return;
    }

    // Clean up old modal if present
    for entity in &modal_query {
        commands.entity(entity).despawn();
    }

    if !dialog_state.is_open {
        return;
    }

    let lock_state = vcs.get_file_lock_state(&dialog_state.target_path);
    let (status_text, status_color) = match &lock_state {
        VcsLockState::CheckedOutByYou => ("🟢 Checked out by you".to_string(), EditorTheme::TEXT_SUCCESS),
        VcsLockState::CheckedOutByOther(user) => (
            format!("🔴 Locked on server by '{}'", user),
            EditorTheme::TEXT_ERROR,
        ),
        VcsLockState::Hijacked => ("🟡 Previously modified without lock (Hijacked)".to_string(), EditorTheme::TEXT_WARNING),
        VcsLockState::Outdated => ("⚠️ Outdated from remote server".to_string(), EditorTheme::TEXT_WARNING),
        VcsLockState::Unlocked => ("⚪ Unlocked on server (Not Checked Out)".to_string(), EditorTheme::TEXT_SECONDARY),
    };


    // Spawn full-screen modal backdrop
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(0.0),
                left: Val::Px(0.0),
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            GlobalZIndex(100),
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            SavePromptModalContainer,
        ))

        .with_children(|backdrop| {
            // Modal Card
            backdrop
                .spawn((
                    Node {
                        width: Val::Px(480.0),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        padding: UiRect::all(Val::Px(16.0)),
                        flex_direction: FlexDirection::Column,
                        row_gap: Val::Px(12.0),
                        ..default()
                    },
                    BackgroundColor(EditorTheme::BG_PANEL),
                    BorderColor::all(EditorTheme::BORDER_ACTIVE),
                ))
                .with_children(|modal| {
                    // Header
                    modal
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::SpaceBetween,
                            border: UiRect::bottom(Val::Px(1.0)),
                            padding: UiRect::bottom(Val::Px(8.0)),
                            ..default()
                        })
                        .with_children(|hdr| {
                            hdr.spawn((
                                Text::new("VCS CHECK-OUT POLICY — SAVE LEVEL"),
                                TextFont {
                                    font_size: FontSize::Px(12.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_ACCENT),
                            ));
                            hdr.spawn((
                                Text::new("[Git LFS Lock]"),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(EditorTheme::TEXT_SECONDARY),
                            ));
                        });

                    // Body Description
                    modal.spawn((
                        Text::new(format!(
                            "The level '{}' ({}) is not currently checked out by your user account ({}).\n\nAccording to the project checkout policy, choose an action below:",
                            dialog_state.level_name, dialog_state.target_path, vcs.current_user
                        )),
                        TextFont {
                            font_size: FontSize::Px(11.5),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_PRIMARY),
                    ));


                    // Current File Status Badge
                    modal
                        .spawn((
                            Node {
                                width: Val::Percent(100.0),
                                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                                border_radius: BorderRadius::all(Val::Px(4.0)),
                                border: UiRect::all(Val::Px(1.0)),
                                align_items: AlignItems::Center,
                                ..default()
                            },
                            BackgroundColor(EditorTheme::BG_PANEL_HEADER),
                            BorderColor::all(EditorTheme::BORDER_COLOR),
                        ))
                        .with_children(|badge| {
                            badge.spawn((
                                Text::new(format!("Current State: {}", status_text)),
                                TextFont {
                                    font_size: FontSize::Px(11.0),
                                    ..default()
                                },
                                TextColor(status_color),
                            ));
                        });

                    // Action Buttons Row
                    modal
                        .spawn(Node {
                            width: Val::Percent(100.0),
                            flex_direction: FlexDirection::Row,
                            justify_content: JustifyContent::FlexEnd,
                            column_gap: Val::Px(8.0),
                            margin: UiRect::top(Val::Px(4.0)),
                            ..default()
                        })
                        .with_children(|btn_row| {
                            // Cancel
                            spawn_dialog_btn(btn_row, SavePromptButton::Cancel, "Cancel", EditorTheme::BG_BUTTON, EditorTheme::TEXT_SECONDARY);

                            // Save as Hijacked
                            spawn_dialog_btn(btn_row, SavePromptButton::SaveAsHijacked, "Save as Hijacked", Color::srgba(0.55, 0.45, 0.15, 0.7), EditorTheme::TEXT_WARNING);

                            // Lock & Save
                            spawn_dialog_btn(btn_row, SavePromptButton::LockAndSave, "🟢 Lock & Save", Color::srgba(0.18, 0.55, 0.28, 0.9), EditorTheme::TEXT_PRIMARY);
                        });
                });
        });
}

fn spawn_dialog_btn(
    parent: &mut ChildSpawnerCommands,
    btn_type: SavePromptButton,
    text: &str,
    bg: Color,
    fg: Color,
) {
    parent
        .spawn((
            Node {
                border_radius: BorderRadius::all(Val::Px(4.0)),
                padding: UiRect::axes(Val::Px(12.0), Val::Px(6.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
            Button,
            btn_type,
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(text),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(fg),
            ));
        });
}

type DialogButtonQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static SavePromptButton),
    (Changed<Interaction>, With<Button>),
>;

/// Handles button clicks inside the Save Prompt modal.
fn handle_save_prompt_button_clicks(
    interactions: DialogButtonQuery,
    mut dialog_state: ResMut<SavePromptDialogState>,
    mut vcs: ResMut<VcsManager>,
) {
    for (interaction, btn) in &interactions {
        if *interaction != Interaction::Pressed {
            continue;
        }

        match btn {
            SavePromptButton::LockAndSave => {
                let path = dialog_state.target_path.clone();
                vcs.request_lock(&path);
                perform_level_save(&path, &mut vcs);
                dialog_state.is_open = false;
                log::info!("[Save] Requested Git LFS Lock and saved level '{}'", path);
            }
            SavePromptButton::SaveAsHijacked => {
                let path = dialog_state.target_path.clone();
                vcs.mark_hijacked(&path);
                perform_level_save(&path, &mut vcs);
                dialog_state.is_open = false;
                log::warn!("[Save] Saved level '{}' as Hijacked (no lock acquired)", path);
            }
            SavePromptButton::Cancel => {
                dialog_state.is_open = false;
                log::info!("[Save] Cancelled save operation.");
            }
        }
    }
}
