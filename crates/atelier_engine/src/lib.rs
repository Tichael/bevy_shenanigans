use bevy::{app::MainScheduleOrder, prelude::*};

#[derive(States, Default, Debug, Clone, Eq, PartialEq, Hash)]
pub enum EditorState {
    #[default]
    Stopped,
    Playing,
}

#[derive(bevy::ecs::schedule::ScheduleLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameCleanup;

#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct GameplaySet;

pub struct AtelierApp {
    pub app: App,
}

impl AtelierApp {
    pub fn new() -> Self {
        let mut app = App::new();
        app.add_plugins(DefaultPlugins);

        // Editor integration
        #[cfg(feature = "editor")]
        {
            app.init_state::<EditorState>();
            
            // Hijack Startup schedules
            let mut order = app.world_mut().resource_mut::<MainScheduleOrder>();
            order.startup_labels.clear();

            // Configure GameplaySet to only run when Playing
            app.configure_sets(
                Update,
                GameplaySet.run_if(in_state(EditorState::Playing))
            );

            // Add the GameCleanup schedule
            app.add_schedule(Schedule::new(GameCleanup));

            app.add_plugins(EditorPlugin);
        }

        Self { app }
    }

    pub fn add_plugin<T: Plugin>(&mut self, plugin: T) -> &mut Self {
        self.app.add_plugins(plugin);
        self
    }

    pub fn run(&mut self) {
        self.app.run();
    }
}

impl Default for AtelierApp {
    fn default() -> Self {
        Self::new()
    }
}

// Marker component for editor entities so they aren't deleted on game reset
#[derive(Component)]
pub struct EditorEntity;

#[cfg(feature = "editor")]
pub struct EditorPlugin;

#[cfg(feature = "editor")]
impl Plugin for EditorPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(EditorState::Playing), trigger_game_startup);
        app.add_systems(OnExit(EditorState::Playing), trigger_game_cleanup);
        
        app.add_systems(PreUpdate, setup_editor_once);
        app.add_systems(Update, handle_play_button);
        app.add_systems(Update, handle_virtual_time);
    }
}

#[cfg(feature = "editor")]
fn setup_editor_once(mut commands: Commands, mut ran: Local<bool>) {
    if !*ran {
        *ran = true;
        setup_editor_ui(&mut commands);
    }
}

#[cfg(feature = "editor")]
fn mark_default_entities(world: &mut World) {
    let mut entities = Vec::new();
    for archetype in world.archetypes().iter() {
        for entity in archetype.entities() {
            entities.push(entity.id());
        }
    }
    
    for entity in entities {
        if let Ok(mut e) = world.get_entity_mut(entity) {
            e.insert(EditorEntity);
        }
    }
}

#[cfg(feature = "editor")]
fn trigger_game_startup(world: &mut World) {
    mark_default_entities(world);
    
    let _ = world.try_run_schedule(PreStartup);
    let _ = world.try_run_schedule(Startup);
    let _ = world.try_run_schedule(PostStartup);
}

#[cfg(feature = "editor")]
fn trigger_game_cleanup(world: &mut World) {
    let _ = world.try_run_schedule(GameCleanup);
    
    let entities_to_delete: Vec<Entity> = world
        .query_filtered::<
            Entity,
            (
                Without<EditorEntity>,
                Without<bevy::window::Window>,
                Without<bevy::ecs::resource::IsResource>,
            ),
        >()
        .iter(world)
        .collect();
    
    for e in entities_to_delete {
        if let Ok(entity) = world.get_entity_mut(e) {
            entity.despawn();
        }
    }
}

#[cfg(feature = "editor")]
#[derive(Component)]
struct PlayStopButton;

#[cfg(feature = "editor")]
#[derive(Component)]
struct PlayStopText;

#[cfg(feature = "editor")]
fn setup_editor_ui(commands: &mut Commands) {
    commands.spawn((
        Camera2d,
        Camera {
            order: 100,
            ..default()
        },
        EditorEntity
    ));

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Px(50.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.15, 0.15, 0.15)),
            EditorEntity,
        ))
        .with_children(|parent| {
            parent
                .spawn((
                    Button,
                    Node {
                        width: Val::Px(150.0),
                        height: Val::Px(40.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.2, 0.6, 0.2)),
                    PlayStopButton,
                    EditorEntity,
                ))
                .with_children(|parent| {
                    parent.spawn((
                        Text::new("Play"),
                        TextColor(Color::WHITE),
                        PlayStopText,
                        EditorEntity,
                    ));
                });
        });
}

#[cfg(feature = "editor")]
fn handle_play_button(
    mut interaction_query: Query<
        (&Interaction, &mut BackgroundColor),
        (Changed<Interaction>, With<Button>, With<PlayStopButton>),
    >,
    mut text_query: Query<&mut Text, With<PlayStopText>>,
    state: Res<State<EditorState>>,
    mut next_state: ResMut<NextState<EditorState>>,
) {
    for (interaction, mut color) in &mut interaction_query {
        match *interaction {
            Interaction::Pressed => {
                if *state.get() == EditorState::Stopped {
                    next_state.set(EditorState::Playing);
                    for mut text in &mut text_query {
                        text.0 = "Stop".to_string();
                    }
                    *color = BackgroundColor(Color::srgb(0.6, 0.2, 0.2));
                } else {
                    next_state.set(EditorState::Stopped);
                    for mut text in &mut text_query {
                        text.0 = "Play".to_string();
                    }
                    *color = BackgroundColor(Color::srgb(0.2, 0.6, 0.2));
                }
            }
            Interaction::Hovered => {
                if *state.get() == EditorState::Stopped {
                    *color = BackgroundColor(Color::srgb(0.3, 0.7, 0.3));
                } else {
                    *color = BackgroundColor(Color::srgb(0.7, 0.3, 0.3));
                }
            }
            Interaction::None => {
                if *state.get() == EditorState::Stopped {
                    *color = BackgroundColor(Color::srgb(0.2, 0.6, 0.2));
                } else {
                    *color = BackgroundColor(Color::srgb(0.6, 0.2, 0.2));
                }
            }
        }
    }
}

#[cfg(feature = "editor")]
fn handle_virtual_time(mut time: ResMut<Time<Virtual>>, state: Res<State<EditorState>>) {
    if *state.get() == EditorState::Stopped {
        time.pause();
    } else {
        time.unpause();
    }
}
