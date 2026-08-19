pub mod dialog;

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::{Arc, Mutex};
use bevy::prelude::*;
use bevy::tasks::IoTaskPool;
use serde::{Deserialize, Serialize};

pub use dialog::SavePromptPlugin;

/// High-level VCS file lock and modification state.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VcsLockState {
    /// 🟢 File is locked on server by the active user and writable locally.
    CheckedOutByYou,
    /// 🔴 File is locked on server by another team member and read-only.
    CheckedOutByOther(String),
    /// 🟡 File was modified locally without a server lock (gated from accidental commits).
    Hijacked,
    /// ⚠️ File has newer modifications on remote repository.
    Outdated,
    /// ⚪ File is not locked by anyone and matches repository head.
    Unlocked,
}

impl VcsLockState {
    #[allow(dead_code)]
    pub fn badge_str(&self) -> &'static str {

        match self {
            VcsLockState::CheckedOutByYou => "[YOU]",
            VcsLockState::CheckedOutByOther(_) => "[LOCKED]",
            VcsLockState::Hijacked => "[HIJACKED]",
            VcsLockState::Outdated => "[OUTDATED]",
            VcsLockState::Unlocked => "[UNLOCKED]",
        }
    }

    pub fn icon_str(&self) -> &'static str {
        match self {
            VcsLockState::CheckedOutByYou => "🟢",
            VcsLockState::CheckedOutByOther(_) => "🔴",
            VcsLockState::Hijacked => "🟡",
            VcsLockState::Outdated => "⚠️",
            VcsLockState::Unlocked => "⚪",
        }
    }
}

/// Git LFS Lock entry parsed from `git lfs locks --json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GitLfsLock {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub locked_at: String,
    pub owner: GitLfsOwner,
}

/// Owner information for a Git LFS lock.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GitLfsOwner {
    pub name: String,
}

/// Incoming result from background VCS query tasks.
#[derive(Debug, Clone)]
pub enum VcsTaskResult {
    RefreshDone {
        current_user: String,
        locks: Vec<GitLfsLock>,
        modified_files: Vec<String>,
        error: Option<String>,
    },
    LockDone {
        path: String,
        success: bool,
        message: String,
    },
    UnlockDone {
        path: String,
        success: bool,
        message: String,
    },
}

/// Central manager tracking Git LFS lock state and background worker tasks.
#[derive(Resource, Clone)]
pub struct VcsManager {
    pub current_user: String,
    pub locks: HashMap<String, GitLfsLock>,
    pub modified_files: HashSet<String>,
    pub hijacked_files: HashSet<String>,
    pub is_busy: bool,
    pub last_status_message: String,
    pub last_error: Option<String>,
    pub results: Arc<Mutex<Vec<VcsTaskResult>>>,
}

impl Default for VcsManager {
    fn default() -> Self {
        Self {
            current_user: "Tichael".to_string(),
            locks: HashMap::new(),
            modified_files: HashSet::new(),
            hijacked_files: HashSet::new(),
            is_busy: false,
            last_status_message: "VCS Ready".to_string(),
            last_error: None,
            results: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl VcsManager {
    /// Normalizes path separators to forward slashes and trims leading relative dots.
    pub fn normalize_path(path: &str) -> String {
        let normalized = path.replace('\\', "/");
        if let Some(stripped) = normalized.strip_prefix("./") {
            stripped.to_string()
        } else {
            normalized
        }
    }

    /// Evaluates the VCS lock status of a given file path.
    pub fn get_file_lock_state(&self, path: &str) -> VcsLockState {
        let norm_path = Self::normalize_path(path);

        // 1. Check if file is in Hijacked set
        if self.hijacked_files.contains(&norm_path) {
            return VcsLockState::Hijacked;
        }

        // 2. Check Git LFS server locks
        if let Some(lock) = self.locks.get(&norm_path) {
            if lock.owner.name.eq_ignore_ascii_case(&self.current_user) {
                return VcsLockState::CheckedOutByYou;
            } else {
                return VcsLockState::CheckedOutByOther(lock.owner.name.clone());
            }
        }

        // Check substring/basename match in case lock path is stored relative to repo root
        for (lock_path, lock) in &self.locks {
            if norm_path.ends_with(lock_path) || lock_path.ends_with(&norm_path) {
                if lock.owner.name.eq_ignore_ascii_case(&self.current_user) {
                    return VcsLockState::CheckedOutByYou;
                } else {
                    return VcsLockState::CheckedOutByOther(lock.owner.name.clone());
                }
            }
        }

        // 3. Check if locally modified without lock
        for mod_file in &self.modified_files {
            if norm_path.ends_with(mod_file) || mod_file.ends_with(&norm_path) {
                return VcsLockState::Hijacked;
            }
        }

        VcsLockState::Unlocked
    }

    /// Spawns a background worker to query `git lfs locks --json` and `git status`.
    pub fn request_refresh(&mut self) {
        if self.is_busy {
            return;
        }
        self.is_busy = true;
        self.last_status_message = "Querying Git LFS status...".to_string();

        let queue = self.results.clone();
        let pool = IoTaskPool::get();

        pool.spawn(async move {
            let user = get_git_user_name();
            let (locks, lock_err) = query_git_lfs_locks();
            let modified = query_git_status();

            let error = lock_err;
            if let Ok(mut lock_guard) = queue.lock() {
                lock_guard.push(VcsTaskResult::RefreshDone {
                    current_user: user,
                    locks,
                    modified_files: modified,
                    error,
                });
            }
        })
        .detach();
    }

    /// Spawns a background task to acquire a Git LFS lock on a file.
    pub fn request_lock(&mut self, path: &str) {
        let norm_path = Self::normalize_path(path);
        self.is_busy = true;
        self.last_status_message = format!("Acquiring Git LFS lock for '{}'...", norm_path);

        let queue = self.results.clone();
        let pool = IoTaskPool::get();
        let path_clone = norm_path.clone();

        pool.spawn(async move {
            let output = Command::new("git")
                .args(["lfs", "lock", &path_clone])
                .output();

            let result = match output {
                Ok(out) if out.status.success() => {
                    let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
                    VcsTaskResult::LockDone {
                        path: path_clone,
                        success: true,
                        message: if msg.is_empty() { "Locked successfully".to_string() } else { msg },
                    }
                }
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    VcsTaskResult::LockDone {
                        path: path_clone,
                        success: false,
                        message: err,
                    }
                }
                Err(e) => VcsTaskResult::LockDone {
                    path: path_clone,
                    success: false,
                    message: e.to_string(),
                },
            };

            if let Ok(mut lock_guard) = queue.lock() {
                lock_guard.push(result);
            }
        })
        .detach();
    }

    /// Spawns a background task to release a Git LFS lock on a file.
    pub fn request_unlock(&mut self, path: &str) {
        let norm_path = Self::normalize_path(path);
        self.is_busy = true;
        self.last_status_message = format!("Releasing Git LFS lock for '{}'...", norm_path);

        let queue = self.results.clone();
        let pool = IoTaskPool::get();
        let path_clone = norm_path.clone();

        pool.spawn(async move {
            let output = Command::new("git")
                .args(["lfs", "unlock", &path_clone])
                .output();

            let result = match output {
                Ok(out) if out.status.success() => VcsTaskResult::UnlockDone {
                    path: path_clone,
                    success: true,
                    message: "Unlocked successfully".to_string(),
                },
                Ok(out) => {
                    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
                    VcsTaskResult::UnlockDone {
                        path: path_clone,
                        success: false,
                        message: err,
                    }
                }
                Err(e) => VcsTaskResult::UnlockDone {
                    path: path_clone,
                    success: false,
                    message: e.to_string(),
                },
            };

            if let Ok(mut lock_guard) = queue.lock() {
                lock_guard.push(result);
            }
        })
        .detach();
    }

    /// Marks a file as locally Hijacked without acquiring a server lock.
    pub fn mark_hijacked(&mut self, path: &str) {
        let norm_path = Self::normalize_path(path);
        self.hijacked_files.insert(norm_path.clone());
        self.last_status_message = format!("Saved '{}' as Hijacked (no server lock)", norm_path);
        log::warn!("[VCS] File marked as Hijacked: {}", norm_path);
    }
}

pub struct VcsPlugin;

impl Plugin for VcsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<VcsManager>()
            .add_plugins(SavePromptPlugin)
            .add_systems(Startup, initial_vcs_refresh)
            .add_systems(Update, process_vcs_background_results);
    }
}

fn initial_vcs_refresh(mut vcs: ResMut<VcsManager>) {
    vcs.request_refresh();
}

/// Drains background async results and updates the VcsManager state.
fn process_vcs_background_results(mut vcs: ResMut<VcsManager>) {
    let results: Vec<VcsTaskResult> = {
        if let Ok(mut lock_guard) = vcs.results.lock() {
            std::mem::take(&mut *lock_guard)
        } else {
            Vec::new()
        }
    };

    for res in results {
        vcs.is_busy = false;
        match res {
            VcsTaskResult::RefreshDone {
                current_user,
                locks,
                modified_files,
                error,
            } => {
                if !current_user.is_empty() {
                    vcs.current_user = current_user;
                }

                vcs.locks.clear();
                for lock in locks {
                    let norm = VcsManager::normalize_path(&lock.path);
                    vcs.locks.insert(norm, lock);
                }

                vcs.modified_files = modified_files.into_iter().map(|p| VcsManager::normalize_path(&p)).collect();
                vcs.last_error = error.clone();

                if let Some(err) = error {
                    vcs.last_status_message = format!("VCS: {}", err);
                    log::debug!("[VCS] Refresh completed with note: {}", err);
                } else {
                    let count = vcs.locks.len();
                    vcs.last_status_message = format!("VCS: Connected (User: {}, {} active locks)", vcs.current_user, count);
                    log::info!("[VCS] Refresh successful. User: {}, Locks: {}", vcs.current_user, count);
                }
            }

            VcsTaskResult::LockDone { path, success, message } => {
                if success {
                    let norm = VcsManager::normalize_path(&path);
                    let user_name = vcs.current_user.clone();
                    vcs.locks.insert(
                        norm.clone(),
                        GitLfsLock {
                            id: "local_session".to_string(),
                            path: norm.clone(),
                            locked_at: "now".to_string(),
                            owner: GitLfsOwner {
                                name: user_name,
                            },
                        },
                    );

                    vcs.hijacked_files.remove(&norm);
                    vcs.last_status_message = format!("Locked '{}'", norm);
                    log::info!("[VCS] Acquired lock for '{}'", norm);
                } else {
                    vcs.last_error = Some(message.clone());
                    vcs.last_status_message = format!("Lock failed: {}", message);
                    log::warn!("[VCS] Lock failed for '{}': {}", path, message);
                }
            }

            VcsTaskResult::UnlockDone { path, success, message } => {
                if success {
                    let norm = VcsManager::normalize_path(&path);
                    vcs.locks.remove(&norm);
                    vcs.last_status_message = format!("Unlocked '{}'", norm);
                    log::info!("[VCS] Released lock for '{}'", norm);
                } else {
                    vcs.last_error = Some(message.clone());
                    vcs.last_status_message = format!("Unlock failed: {}", message);
                    log::warn!("[VCS] Unlock failed for '{}': {}", path, message);
                }
            }
        }
    }
}

/// Helper function querying `git config user.name`.
fn get_git_user_name() -> String {
    let output = Command::new("git").args(["config", "user.name"]).output();
    if let Ok(out) = output
        && out.status.success()
    {
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !name.is_empty() {
            return name;
        }
    }
    "Tichael".to_string()
}

/// Helper function querying `git lfs locks --json`.
pub fn query_git_lfs_locks() -> (Vec<GitLfsLock>, Option<String>) {
    let output = Command::new("git").args(["lfs", "locks", "--json"]).output();
    match output {
        Ok(out) if out.status.success() => {
            let json_str = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<Vec<GitLfsLock>>(&json_str) {
                Ok(locks) => (locks, None),
                Err(e) => (Vec::new(), Some(format!("JSON parse error: {}", e))),
            }
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            (Vec::new(), Some(if err.is_empty() { "Git LFS offline/no remote".into() } else { err }))
        }
        Err(e) => (Vec::new(), Some(format!("Git CLI unavailable: {}", e))),
    }
}

/// Helper function querying `git status --porcelain`.
fn query_git_status() -> Vec<String> {
    let mut modified = Vec::new();
    let output = Command::new("git").args(["status", "--porcelain"]).output();
    if let Ok(out) = output
        && out.status.success()
    {
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            if line.len() >= 4 {
                let path = line[3..].trim();
                if !path.is_empty() {
                    modified.push(path.to_string());
                }
            }
        }
    }
    modified
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vcs_lock_json_parsing() {
        let sample_json = r#"[
            {
                "id": "101",
                "path": "assets/entities/player_spawn.entity.bsn",
                "locked_at": "2026-08-19T17:00:00Z",
                "owner": {
                    "name": "Tichael"
                }
            },
            {
                "id": "102",
                "path": "assets/models/character.glb",
                "locked_at": "2026-08-19T17:05:00Z",
                "owner": {
                    "name": "Alice"
                }
            }
        ]"#;

        let locks: Vec<GitLfsLock> = serde_json::from_str(sample_json).unwrap();
        assert_eq!(locks.len(), 2);
        assert_eq!(locks[0].owner.name, "Tichael");
        assert_eq!(locks[1].owner.name, "Alice");
    }

    #[test]
    fn test_vcs_manager_lock_state_evaluation() {
        let mut vcs = VcsManager::default();
        vcs.current_user = "Tichael".to_string();

        vcs.locks.insert(
            "assets/entities/player_spawn.entity.bsn".to_string(),
            GitLfsLock {
                id: "1".into(),
                path: "assets/entities/player_spawn.entity.bsn".into(),
                locked_at: "2026-08-19".into(),
                owner: GitLfsOwner { name: "Tichael".into() },
            },
        );

        vcs.locks.insert(
            "assets/models/character.glb".to_string(),
            GitLfsLock {
                id: "2".into(),
                path: "assets/models/character.glb".into(),
                locked_at: "2026-08-19".into(),
                owner: GitLfsOwner { name: "Bob".into() },
            },
        );

        vcs.modified_files.insert("assets/textures/stone_albedo.png".to_string());
        vcs.hijacked_files.insert("assets/audio/cave_wind.ogg".to_string());

        // 1. Checked out by current user
        assert_eq!(
            vcs.get_file_lock_state("assets/entities/player_spawn.entity.bsn"),
            VcsLockState::CheckedOutByYou
        );

        // 2. Checked out by other user
        assert_eq!(
            vcs.get_file_lock_state("assets/models/character.glb"),
            VcsLockState::CheckedOutByOther("Bob".to_string())
        );

        // 3. Modified locally without lock
        assert_eq!(
            vcs.get_file_lock_state("assets/textures/stone_albedo.png"),
            VcsLockState::Hijacked
        );

        // 4. Explicitly marked Hijacked
        assert_eq!(
            vcs.get_file_lock_state("assets/audio/cave_wind.ogg"),
            VcsLockState::Hijacked
        );

        // 5. Normal / Unlocked
        assert_eq!(
            vcs.get_file_lock_state("assets/levels/sandbox.level.bsn"),
            VcsLockState::Unlocked
        );
    }
}
