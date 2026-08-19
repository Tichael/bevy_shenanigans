use std::collections::HashSet;
use bevy::gizmos::prelude::TransformGizmoFocus;
use bevy::prelude::*;
use game_core::SourceEntityRef;

use crate::selection::SelectedEntity;
use crate::ui::theme::EditorTheme;
use crate::vcs::{VcsLockState, VcsManager};

/// Marker component for the hierarchy list container node.
#[derive(Component)]
pub struct HierarchyListContainer;

/// Marker component for an item in the hierarchy list.
#[derive(Component)]
pub struct HierarchyItem(pub Entity);

/// Marker component for the foldout toggle button on parent entities.
#[derive(Component)]
pub struct HierarchyFoldoutButton(pub Entity);

/// Resource tracking which parent entities are folded / collapsed in the hierarchy tree.
#[derive(Resource, Default, Debug, Clone)]
pub struct FoldedEntities(pub HashSet<Entity>);

/// Resource storing the current search filter query for the scene hierarchy.
#[derive(Resource, Default, Debug, Clone)]
pub struct HierarchySearchFilter(pub String);

pub struct HierarchyPlugin;

impl Plugin for HierarchyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FoldedEntities>()
            .init_resource::<HierarchySearchFilter>()
            .add_systems(
                Update,
                (
                    update_hierarchy_list,
                    handle_hierarchy_item_clicks,
                    handle_foldout_clicks,
                ),
            );
    }
}

type SceneEntitiesQuery<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        Option<&'static Name>,
        Option<&'static Transform>,
        Option<&'static ChildOf>,
        Option<&'static Children>,
        Option<&'static SourceEntityRef>,
    ),
    (With<Transform>, Without<Node>, Without<Camera>),
>;

type HierarchyInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static HierarchyItem),
    (Changed<Interaction>, With<Button>),
>;

type FoldoutInteractionQuery<'w, 's> = Query<
    'w,
    's,
    (&'static Interaction, &'static HierarchyFoldoutButton),
    (Changed<Interaction>, With<Button>),
>;

/// Rebuilds the hierarchy tree respecting parent-child relationships, folded states, and search queries.
fn update_hierarchy_list(
    mut commands: Commands,
    selected: Res<SelectedEntity>,
    folded: Res<FoldedEntities>,
    filter: Res<HierarchySearchFilter>,
    vcs: Option<Res<VcsManager>>,
    entities_query: SceneEntitiesQuery,
    list_query: Query<Entity, With<HierarchyListContainer>>,
    children_query: Query<&Children>,
) {
    let Ok(list_entity) = list_query.single() else { return };

    let vcs_changed = vcs.as_ref().is_some_and(|v| v.is_changed());
    if !selected.is_changed() && !folded.is_changed() && !filter.is_changed() && !vcs_changed && !entities_query.is_empty() {
        // Only rebuild when selection, foldouts, search query, or VCS status changes
    }

    // Clear existing list children
    if let Ok(children) = children_query.get(list_entity) {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    // Collect root entities (entities without a ChildOf relation)
    let search_query = filter.0.trim().to_lowercase();

    commands.entity(list_entity).with_children(|list| {
        let mut roots: Vec<Entity> = Vec::new();
        for (entity, _, _, child_of_opt, _, _) in &entities_query {
            if child_of_opt.is_none() {
                roots.push(entity);
            }
        }

        // Sort roots by name or ID for deterministic rendering
        roots.sort_by_key(|e| e.index());

        for root in roots {
            render_hierarchy_node(
                list,
                root,
                0,
                &entities_query,
                &selected,
                &folded,
                &search_query,
                vcs.as_deref(),
            );
        }
    });
}

/// Recursively renders a hierarchy item node with proper indentation and foldouts.
#[allow(clippy::too_many_arguments)]
fn render_hierarchy_node(
    parent_ui: &mut ChildSpawnerCommands,
    entity: Entity,
    depth: usize,
    entities_query: &SceneEntitiesQuery,
    selected: &SelectedEntity,
    folded: &FoldedEntities,
    search_query: &str,
    vcs: Option<&VcsManager>,
) {
    let Ok((_, name_opt, transform_opt, _, children_opt, source_ref_opt)) = entities_query.get(entity) else {
        return;
    };

    let display_name = if let Some(n) = name_opt {
        n.to_string()
    } else if let Some(t) = transform_opt {
        format!("Actor [{:.1}, {:.1}, {:.1}]", t.translation.x, t.translation.y, t.translation.z)
    } else {
        format!("Entity ({:?})", entity)
    };


    // Filter check
    let matches_search = search_query.is_empty()
        || display_name.to_lowercase().contains(search_query)
        || format!("{:?}", entity).to_lowercase().contains(search_query);

    let is_selected = selected.0 == Some(entity);
    let is_folded = folded.0.contains(&entity);
    let has_children = children_opt.is_some_and(|c| !c.is_empty());

    if matches_search {
        let bg = if is_selected {
            EditorTheme::BG_BUTTON_ACTIVE
        } else {
            EditorTheme::BG_BUTTON
        };
        let text_color = if is_selected {
            EditorTheme::TEXT_PRIMARY
        } else {
            EditorTheme::TEXT_SECONDARY
        };

        parent_ui
            .spawn((
                Node {
                    width: Val::Percent(100.0),
                    height: Val::Px(24.0),
                    border_radius: BorderRadius::all(Val::Px(3.0)),
                    align_items: AlignItems::Center,
                    padding: UiRect {
                        left: Val::Px(8.0 + (depth as f32 * 14.0)),
                        right: Val::Px(8.0),
                        top: Val::Px(2.0),
                        bottom: Val::Px(2.0),
                    },
                    column_gap: Val::Px(4.0),
                    ..default()
                },
                BackgroundColor(bg),
                Button,
                HierarchyItem(entity),
            ))
            .with_children(|item| {
                // Foldout arrow or leaf bullet
                if has_children {
                    let arrow_str = if is_folded { "▶" } else { "▼" };
                    item.spawn((
                        Node {
                            width: Val::Px(16.0),
                            height: Val::Px(16.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        Button,
                        HierarchyFoldoutButton(entity),
                    ))
                    .with_children(|btn| {
                        btn.spawn((
                            Text::new(arrow_str),
                            TextFont {
                                font_size: FontSize::Px(9.0),
                                ..default()
                            },
                            TextColor(EditorTheme::TEXT_ACCENT),
                        ));
                    });
                } else {
                    item.spawn((
                        Text::new("•"),
                        TextFont {
                            font_size: FontSize::Px(10.0),
                            ..default()
                        },
                        TextColor(EditorTheme::TEXT_SECONDARY),
                    ));
                }

                // Entity display label
                item.spawn((
                    Text::new(display_name.clone()),
                    TextFont {
                        font_size: FontSize::Px(11.0),
                        ..default()
                    },
                    TextColor(text_color),
                ));

                // If entity references a Source Entity (.entity.bsn), display its VCS lock state
                if let (Some(source_ref), Some(vcs_mgr)) = (source_ref_opt, vcs) {
                    let lock_state = vcs_mgr.get_file_lock_state(&source_ref.0);
                    let (lock_color, lock_icon) = match lock_state {
                        VcsLockState::CheckedOutByYou => (EditorTheme::VCS_LOCKED_YOU, "🟢"),
                        VcsLockState::CheckedOutByOther(_) => (EditorTheme::VCS_LOCKED_OTHER, "🔴"),
                        VcsLockState::Hijacked => (EditorTheme::VCS_HIJACKED, "🟡"),
                        VcsLockState::Outdated => (EditorTheme::VCS_OUTDATED, "⚠️"),
                        VcsLockState::Unlocked => (EditorTheme::VCS_UNLOCKED, "⚪"),
                    };

                    item.spawn((
                        Text::new(lock_icon),
                        TextFont {
                            font_size: FontSize::Px(8.5),
                            ..default()
                        },
                        TextColor(lock_color),
                    ));
                }
            });
    }

    // Recursively render children if not folded
    if has_children && !is_folded
        && let Some(children) = children_opt
    {
        for child in children.iter() {
            render_hierarchy_node(
                parent_ui,
                child,
                depth + 1,
                entities_query,
                selected,
                folded,
                search_query,
                vcs,
            );
        }
    }
}


/// Allows clicking an item in the hierarchy list to select the corresponding 3D entity.
fn handle_hierarchy_item_clicks(
    mut commands: Commands,
    mut selected: ResMut<SelectedEntity>,
    interaction_query: HierarchyInteractionQuery,
) {
    for (interaction, item) in &interaction_query {
        if *interaction == Interaction::Pressed {
            if let Some(old_entity) = selected.0 {
                commands.entity(old_entity).remove::<TransformGizmoFocus>();
            }
            selected.0 = Some(item.0);
            commands.entity(item.0).insert(TransformGizmoFocus);
        }
    }
}

/// Handles toggling foldout arrows on parent entities.
fn handle_foldout_clicks(
    mut folded: ResMut<FoldedEntities>,
    foldout_query: FoldoutInteractionQuery,
) {
    for (interaction, btn) in &foldout_query {
        if *interaction == Interaction::Pressed {
            if folded.0.contains(&btn.0) {
                folded.0.remove(&btn.0);
            } else {
                folded.0.insert(btn.0);
            }
        }
    }
}
