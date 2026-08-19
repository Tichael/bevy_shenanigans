pub mod property;
pub mod spawn_despawn;
pub mod transform;

use bevy::prelude::*;

pub use property::{PropertyEditCommand, PropertyValue};
pub use spawn_despawn::{DespawnEntityCommand, EntityFullSnapshot, SpawnEntityCommand};
pub use transform::TransformCommand;

use crate::pie::EditorSimulationMode;

/// Base trait for reversible editor commands.
pub trait EditorCommand: Send + Sync + 'static {
    fn name(&self) -> &str;
    fn execute(&mut self, world: &mut World) -> Result<(), String>;
    fn undo(&mut self, world: &mut World) -> Result<(), String>;
}

/// Central undo/redo history tracking reversible editor actions.
#[derive(Resource)]
pub struct UndoRedoHistory {
    pub undo_stack: Vec<Box<dyn EditorCommand>>,
    pub redo_stack: Vec<Box<dyn EditorCommand>>,
    pub max_capacity: usize,
    pub last_action_label: Option<String>,
}

impl Default for UndoRedoHistory {
    fn default() -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_capacity: 100,
            last_action_label: None,
        }
    }
}

impl UndoRedoHistory {
    pub fn push(&mut self, command: Box<dyn EditorCommand>) {
        self.last_action_label = Some(command.name().to_string());
        self.undo_stack.push(command);
        self.redo_stack.clear();
        if self.undo_stack.len() > self.max_capacity {
            self.undo_stack.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[allow(dead_code)]
    pub fn last_undo_name(&self) -> Option<&str> {
        self.undo_stack.last().map(|c| c.name())
    }

    #[allow(dead_code)]
    pub fn last_redo_name(&self) -> Option<&str> {
        self.redo_stack.last().map(|c| c.name())
    }
}

/// Resource queue for pushing commands and requesting undo/redo operations.
#[derive(Resource, Default)]
pub struct CommandQueue {
    pub pending_pushes: Vec<Box<dyn EditorCommand>>,
    pub undo_requested: usize,
    pub redo_requested: usize,
}

impl CommandQueue {
    pub fn push(&mut self, cmd: Box<dyn EditorCommand>) {
        self.pending_pushes.push(cmd);
    }

    pub fn request_undo(&mut self) {
        self.undo_requested += 1;
    }

    pub fn request_redo(&mut self) {
        self.redo_requested += 1;
    }
}

pub struct CommandsPlugin;

impl Plugin for CommandsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UndoRedoHistory>()
            .init_resource::<CommandQueue>()
            .add_systems(
                Update,
                handle_undo_redo_hotkeys.run_if(in_state(EditorSimulationMode::Edit)),
            )
            .add_systems(
                PostUpdate,
                apply_undo_redo_system.run_if(in_state(EditorSimulationMode::Edit)),
            );
    }
}

/// Hotkey listener for Ctrl+Z (Undo) and Ctrl+Y / Ctrl+Shift+Z (Redo).
fn handle_undo_redo_hotkeys(
    keyboard: Res<ButtonInput<KeyCode>>,
    active_edit: Option<Res<crate::ui::inspector::ActiveFieldEdit>>,
    mut command_queue: ResMut<CommandQueue>,
) {
    if active_edit.as_ref().is_some_and(|e| e.target_field.is_some()) {
        return;
    }

    let ctrl = keyboard.pressed(KeyCode::ControlLeft) || keyboard.pressed(KeyCode::ControlRight);
    let shift = keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight);

    if ctrl && keyboard.just_pressed(KeyCode::KeyZ) {
        if shift {
            command_queue.request_redo();
        } else {
            command_queue.request_undo();
        }
    } else if ctrl && keyboard.just_pressed(KeyCode::KeyY) {
        command_queue.request_redo();
    }
}

/// Exclusive system that processes queued PushCommand, Undo, and Redo operations safely with &mut World access.
pub fn apply_undo_redo_system(world: &mut World) {
    // 1. Drain CommandQueue
    let (pushes, undos, redos) = {
        if let Some(mut queue) = world.get_resource_mut::<CommandQueue>() {
            let pushes = std::mem::take(&mut queue.pending_pushes);
            let undos = std::mem::take(&mut queue.undo_requested);
            let redos = std::mem::take(&mut queue.redo_requested);
            (pushes, undos, redos)
        } else {
            (Vec::new(), 0, 0)
        }
    };

    // 2. Process pushes
    if !pushes.is_empty()
        && let Some(mut history) = world.get_resource_mut::<UndoRedoHistory>()
    {
        for cmd in pushes {
            history.push(cmd);
        }
    }

    // 3. Process undos
    for _ in 0..undos {
        let mut popped_cmd = {
            if let Some(mut history) = world.get_resource_mut::<UndoRedoHistory>() {
                history.undo_stack.pop()
            } else {
                None
            }
        };

        if let Some(mut cmd) = popped_cmd.take() {
            if let Err(e) = cmd.undo(world) {
                log::warn!("[UndoRedo] Undo failed for '{}': {}", cmd.name(), e);
            } else {
                log::info!("[UndoRedo] Undid action: {}", cmd.name());
                if let Some(mut history) = world.get_resource_mut::<UndoRedoHistory>() {
                    history.last_action_label = Some(format!("Undo: {}", cmd.name()));
                    history.redo_stack.push(cmd);
                }
            }
        }
    }

    // 4. Process redos
    for _ in 0..redos {
        let mut popped_cmd = {
            if let Some(mut history) = world.get_resource_mut::<UndoRedoHistory>() {
                history.redo_stack.pop()
            } else {
                None
            }
        };

        if let Some(mut cmd) = popped_cmd.take() {
            if let Err(e) = cmd.execute(world) {
                log::warn!("[UndoRedo] Redo failed for '{}': {}", cmd.name(), e);
            } else {
                log::info!("[UndoRedo] Redid action: {}", cmd.name());
                if let Some(mut history) = world.get_resource_mut::<UndoRedoHistory>() {
                    history.last_action_label = Some(format!("Redo: {}", cmd.name()));
                    history.undo_stack.push(cmd);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_undo_redo_history_capacity() {
        let mut history = UndoRedoHistory {
            max_capacity: 3,
            ..default()
        };

        assert!(!history.can_undo());
        assert!(!history.can_redo());

        let entity = Entity::PLACEHOLDER;
        for i in 0..5 {
            let cmd = Box::new(TransformCommand::new(
                entity,
                Transform::from_xyz(i as f32, 0.0, 0.0),
                Transform::from_xyz(i as f32 + 1.0, 0.0, 0.0),
                "Move",
            ));
            history.push(cmd);
        }

        assert_eq!(history.undo_stack.len(), 3);
        assert!(history.can_undo());
        assert!(!history.can_redo());
    }

    #[test]
    fn test_transform_command_execution() {
        let mut world = World::new();
        let entity = world.spawn(Transform::from_xyz(0.0, 0.0, 0.0)).id();

        let mut cmd = TransformCommand::new(
            entity,
            Transform::from_xyz(0.0, 0.0, 0.0),
            Transform::from_xyz(10.0, 5.0, -2.0),
            "Move Entity",
        );

        // Execute
        assert!(cmd.execute(&mut world).is_ok());
        let tf = world.get::<Transform>(entity).unwrap();
        assert_eq!(tf.translation, Vec3::new(10.0, 5.0, -2.0));

        // Undo
        assert!(cmd.undo(&mut world).is_ok());
        let tf = world.get::<Transform>(entity).unwrap();
        assert_eq!(tf.translation, Vec3::new(0.0, 0.0, 0.0));
    }

    #[test]
    fn test_property_edit_command() {
        let mut world = World::new();
        let entity = world.spawn(Name::new("Initial Name")).id();

        let mut cmd = PropertyEditCommand::new(
            entity,
            crate::ui::inspector::EditablePropertyField::EntityName(entity),
            PropertyValue::String("Initial Name".into()),
            PropertyValue::String("Renamed Actor".into()),
            "Rename",
        );

        assert!(cmd.execute(&mut world).is_ok());
        assert_eq!(world.get::<Name>(entity).unwrap().as_str(), "Renamed Actor");

        assert!(cmd.undo(&mut world).is_ok());
        assert_eq!(world.get::<Name>(entity).unwrap().as_str(), "Initial Name");
    }

    #[test]
    fn test_apply_undo_redo_system() {
        let mut world = World::new();
        world.init_resource::<UndoRedoHistory>();
        world.init_resource::<CommandQueue>();

        let entity = world.spawn(Transform::from_xyz(1.0, 1.0, 1.0)).id();

        // Push command
        {
            let mut queue = world.get_resource_mut::<CommandQueue>().unwrap();
            queue.push(Box::new(TransformCommand::new(
                entity,
                Transform::from_xyz(1.0, 1.0, 1.0),
                Transform::from_xyz(5.0, 5.0, 5.0),
                "Move",
            )));
        }

        apply_undo_redo_system(&mut world);
        assert!(world.get_resource::<UndoRedoHistory>().unwrap().can_undo());

        // Request undo
        {
            let mut queue = world.get_resource_mut::<CommandQueue>().unwrap();
            queue.request_undo();
        }

        apply_undo_redo_system(&mut world);
        let tf = world.get::<Transform>(entity).unwrap();
        assert_eq!(tf.translation, Vec3::new(1.0, 1.0, 1.0));
        assert!(world.get_resource::<UndoRedoHistory>().unwrap().can_redo());

        // Request redo
        {
            let mut queue = world.get_resource_mut::<CommandQueue>().unwrap();
            queue.request_redo();
        }

        apply_undo_redo_system(&mut world);
        let tf = world.get::<Transform>(entity).unwrap();
        assert_eq!(tf.translation, Vec3::new(5.0, 5.0, 5.0));
    }
}
