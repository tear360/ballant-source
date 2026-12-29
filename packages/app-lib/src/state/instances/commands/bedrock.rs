//! Automatic Minecraft Bedrock instance management.
//!
//! On Windows, the launcher detects an installed copy of Minecraft Bedrock
//! (Microsoft Store / Xbox app installs) and creates a read-only instance
//! that launches the game directly instead of Java.

use std::sync::Arc;

use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use tracing::{info, warn};

use crate::ErrorKind;
use crate::event::InstancePayloadType;
use crate::event::emit::emit_instance;
use crate::state::instances::adapters::sqlite::instance_rows;
use crate::state::instances::commands::CreateInstance;
use crate::state::{
    InstanceInstallStage, InstanceLink, ModLoader, ProcessMetadata, State,
};

pub const BEDROCK_GAME_VERSION: &str = "bedrock";
pub const BEDROCK_INSTANCE_NAME: &str = "Minecraft Bedrock";
const BEDROCK_ICON: &[u8] = include_bytes!("../../../../assets/bedrock.png");

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BedrockInstallation {
    /// Path to `Minecraft.Windows.exe` when the game is installed through the
    /// Xbox app / Minecraft Launcher under `XboxGames`.
    pub executable: Option<String>,
    /// Application user model ID for `shell:AppsFolder` launches.
    pub aumid: String,
}

/// Detects a Minecraft Bedrock installation on this computer.
pub fn detect_bedrock_installation() -> Option<BedrockInstallation> {
    #[cfg(target_os = "windows")]
    {
        for candidate in bedrock_executable_candidates() {
            if candidate.is_file() {
                return Some(BedrockInstallation {
                    executable: Some(candidate.to_string_lossy().to_string()),
                    aumid: "Microsoft.MinecraftUWP_8wekyb3d8bbwe!App".to_string(),
                });
            }
        }

        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA") {
            let packages = std::path::PathBuf::from(local_app_data)
                .join("Packages");
            for (folder, aumid) in [
                (
                    "Microsoft.MinecraftUWP_8wekyb3d8bbwe",
                    "Microsoft.MinecraftUWP_8wekyb3d8bbwe!App",
                ),
                (
                    "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe",
                    "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe!App",
                ),
            ] {
                if packages.join(folder).is_dir() {
                    return Some(BedrockInstallation {
                        executable: None,
                        aumid: aumid.to_string(),
                    });
                }
            }
        }

        None
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

#[cfg(target_os = "windows")]
fn bedrock_executable_candidates() -> Vec<std::path::PathBuf> {
    let mut roots = Vec::new();
    if let Some(xbox_games) = std::env::var_os("XBOX_GAMES") {
        roots.push(std::path::PathBuf::from(xbox_games));
    }
    if let Some(system_drive) = std::env::var_os("SystemDrive") {
        roots.push(std::path::PathBuf::from(format!(
            "{}\\XboxGames",
            system_drive.to_string_lossy()
        )));
    }
    roots.push(std::path::PathBuf::from(r"C:\XboxGames"));

    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    for root in roots {
        for folder in ["Minecraft for Windows", "Minecraft for Windows Preview"]
        {
            let candidate = root
                .join(folder)
                .join("Content")
                .join("Minecraft.Windows.exe");
            if !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }
    }
    candidates
}

/// Returns `true` when the instance is the managed Minecraft Bedrock instance.
pub(crate) async fn is_bedrock_instance(
    instance_id: &str,
    pool: &SqlitePool,
) -> crate::Result<bool> {
    let game_version = sqlx::query_scalar::<_, String>(
        "SELECT cs.game_version \
         FROM instances i \
         INNER JOIN instance_content_sets cs \
             ON cs.id = i.applied_content_set_id \
         WHERE i.id = ?",
    )
    .bind(instance_id)
    .fetch_optional(pool)
    .await?;

    Ok(game_version.as_deref() == Some(BEDROCK_GAME_VERSION))
}

async fn list_bedrock_instance_ids(
    pool: &SqlitePool,
) -> crate::Result<Vec<String>> {
    let ids = sqlx::query_scalar::<_, String>(
        "SELECT i.id \
         FROM instances i \
         INNER JOIN instance_content_sets cs \
             ON cs.id = i.applied_content_set_id \
         WHERE cs.game_version = ?",
    )
    .bind(BEDROCK_GAME_VERSION)
    .fetch_all(pool)
    .await?;

    Ok(ids)
}

/// Creates the managed Minecraft Bedrock instance when Bedrock is installed,
/// and removes it when Bedrock is no longer installed.
pub(crate) async fn ensure_bedrock_instance() -> crate::Result<()> {
    let state = State::get().await?;
    let installation = detect_bedrock_installation();
    let existing_ids = list_bedrock_instance_ids(&state.pool).await?;

    if installation.is_some() {
        if existing_ids.is_empty() {
            info!("Minecraft Bedrock detected; creating managed instance");
            let instance = super::create_instance::create_instance(
                CreateInstance {
                    name: BEDROCK_INSTANCE_NAME.to_string(),
                    path: Some("Minecraft Bedrock".to_string()),
                    game_version: BEDROCK_GAME_VERSION.to_string(),
                    loader: ModLoader::Vanilla,
                    loader_version: None,
                    icon_path: None,
                    icon_config: None,
                    link: InstanceLink::Unmanaged,
                },
                &state,
            )
            .await?;

            let modified = Utc::now().timestamp();
            sqlx::query(
                "UPDATE instances SET install_stage = ?, modified = ? WHERE id = ?",
            )
            .bind(InstanceInstallStage::Installed.as_str())
            .bind(modified)
            .bind(&instance.id)
            .execute(&state.pool)
            .await?;

            emit_instance(&instance.id, InstancePayloadType::Created).await?;
        }
        let ids = list_bedrock_instance_ids(&state.pool).await?;
        for instance_id in ids {
            if let Err(error) =
                ensure_bedrock_icon(&instance_id, &state).await
            {
                warn!(
                    %instance_id,
                    %error,
                    "Failed to set managed Minecraft Bedrock instance icon"
                );
            }
        }
    } else if !existing_ids.is_empty() {
        info!(
            "Minecraft Bedrock is no longer installed; removing managed instance"
        );
        for instance_id in existing_ids {
            if let Err(error) =
                crate::api::instance::remove_bedrock_instance(&instance_id)
                    .await
            {
                warn!(
                    %instance_id,
                    %error,
                    "Failed to remove managed Minecraft Bedrock instance"
                );
            }
        }
    }

    Ok(())
}

async fn ensure_bedrock_icon(
    instance_id: &str,
    state: &State,
) -> crate::Result<()> {
    let current: Option<String> = sqlx::query_scalar(
        "SELECT icon_path FROM instances WHERE id = ?",
    )
    .bind(instance_id)
    .fetch_optional(&state.pool)
    .await?
    .flatten();
    let icon_path =
        crate::api::instance::cache_icon_bytes(BEDROCK_ICON.to_vec()).await?;
    if current.as_deref() == Some(icon_path.as_str()) {
        return Ok(());
    }
    let modified = Utc::now().timestamp();
    sqlx::query(
        "UPDATE instances SET icon_path = ?, icon_config = NULL, modified = ? WHERE id = ?",
    )
    .bind(&icon_path)
    .bind(modified)
    .bind(instance_id)
    .execute(&state.pool)
    .await?;
    emit_instance(instance_id, InstancePayloadType::Edited).await?;
    Ok(())
}

/// Launches the installed Minecraft Bedrock game for the managed instance.
pub(crate) async fn launch_bedrock_instance(
    instance_id: &str,
    state: &Arc<State>,
) -> crate::Result<ProcessMetadata> {
    let instance =
        instance_rows::get_instance_by_id(instance_id, &state.pool)
            .await?
            .ok_or_else(|| {
                ErrorKind::InputError("unknown instance".to_string())
            })?;
    let installation = detect_bedrock_installation().ok_or_else(|| {
        ErrorKind::LauncherError(
            "Minecraft Bedrock is not installed on this computer".to_string(),
        )
    })?;

    if crate::state::instance_has_running_process(instance_id, state).await?
    {
        anyhow::bail!(ErrorKind::LauncherError(format!(
            "instance {} is already running",
            instance.id
        )));
    }

    #[cfg(target_os = "windows")]
    let pid = spawn_bedrock(&installation).await?;

    #[cfg(not(target_os = "windows"))]
    let pid: Option<u32> = {
        let _ = &installation;
        return Err(ErrorKind::LauncherError(
            "Minecraft Bedrock is only supported on Windows".to_string(),
        )
        .into());
    };

    let metadata = state
        .process_manager
        .insert_bedrock_process(
            &instance.id,
            &instance.path,
            &instance.name,
            pid,
            state,
        )
        .await?;

    let _ = super::launch_context::set_instance_last_played(
        instance_id,
        Utc::now(),
        &state.pool,
    )
    .await;

    Ok(metadata)
}

#[cfg(target_os = "windows")]
async fn spawn_bedrock(
    installation: &BedrockInstallation,
) -> crate::Result<Option<u32>> {
    use std::process::Stdio;

    if let Some(executable) = installation.executable.as_deref() {
        let exe = std::path::PathBuf::from(executable);
        let mut command = tokio::process::Command::new(&exe);
        if let Some(parent) = exe.parent() {
            command.current_dir(parent);
        }
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match command.spawn() {
            Ok(child) => return Ok(child.id()),
            Err(error) => {
                warn!(
                    ?error,
                    "Failed to start Minecraft Bedrock executable directly; falling back to app URI"
                );
            }
        }
    }

    tokio::process::Command::new("explorer.exe")
        .arg(format!("shell:AppsFolder\\{}", installation.aumid))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| {
            ErrorKind::LauncherError(format!(
                "Failed to start Minecraft Bedrock: {error}"
            ))
        })?;

    Ok(None)
}
