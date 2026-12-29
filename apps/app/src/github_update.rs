use crate::api::Result;
use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tauri_plugin_http::reqwest;
use tokio::io::AsyncWriteExt;

const GITHUB_LATEST_RELEASE: &str =
    "https://api.github.com/repos/tear360/ballant-source/releases/latest";
const GITHUB_INSTALLER_PREFIX: &str =
    "https://github.com/tear360/ballant-source/releases/download/";

fn user_agent() -> String {
    format!("Ballant/{} (https://github.com/tear360/ballant-source)", env!("CARGO_PKG_VERSION"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubUpdate {
    pub version: String,
    pub current_version: String,
    pub asset_name: String,
    pub asset_url: String,
    pub size: u64,
    pub digest: Option<String>,
    pub notes: Option<String>,
    pub html_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubUpdateProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: f64,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    html_url: String,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

fn parse_version(version: &str) -> Vec<u64> {
    version
        .trim_start_matches(|character| character == 'v' || character == 'V')
        .split(|character| character == '.' || character == '-' || character == '+')
        .take_while(|part| {
            !part.is_empty() && part.chars().all(|character| character.is_ascii_digit())
        })
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    let mut latest_parts = parse_version(latest);
    let mut current_parts = parse_version(current);
    if latest_parts.is_empty() || current_parts.is_empty() {
        return latest.trim_start_matches(|character| character == 'v' || character == 'V')
            != current.trim_start_matches(|character| character == 'v' || character == 'V');
    }
    let length = latest_parts.len().max(current_parts.len());
    latest_parts.resize(length, 0);
    current_parts.resize(length, 0);
    latest_parts > current_parts
}

fn client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder().user_agent(user_agent()).build()?)
}

fn update_dir() -> PathBuf {
    std::env::temp_dir().join("ballant-updates")
}

fn is_installer_asset(name: &str) -> bool {
    let lower = name.to_lowercase();
    let supported = if cfg!(target_os = "linux") {
        lower.ends_with(".deb")
    } else {
        lower.ends_with(".exe") && lower.contains("setup")
    };
    lower.starts_with("ballant_") && supported
}

#[cfg(target_os = "linux")]
fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn valid_installer_url(url: &str) -> bool {
    url.starts_with(GITHUB_INSTALLER_PREFIX)
}

#[tauri::command]
pub async fn github_check_update(app: tauri::AppHandle) -> Result<Option<GithubUpdate>> {
    let current_version = app.package_info().version.to_string();
    let response = client()?
        .get(GITHUB_LATEST_RELEASE)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .context("impossible de contacter GitHub pour vérifier les mises à jour")?;
    let status = response.status();
    if status.as_u16() == 404 {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(anyhow!(
            "GitHub a répondu {} lors de la vérification des mises à jour",
            status
        )
        .into());
    }
    let text = response
        .text()
        .await
        .context("réponse GitHub illisible")?;
    let release: GithubRelease =
        serde_json::from_str(&text).context("réponse GitHub invalide")?;
    let version = release
        .tag_name
        .trim()
        .trim_start_matches(|character| character == 'v' || character == 'V')
        .to_string();
    if version.is_empty() || !is_newer_version(&version, &current_version) {
        return Ok(None);
    }

    let asset = release
        .assets
        .into_iter()
        .filter(|asset| is_installer_asset(&asset.name))
        .max_by_key(|asset| asset.name.contains(&version))
        .ok_or_else(|| {
            anyhow!("La dernière release GitHub ne contient pas d'installateur Windows")
        })?;

    if !valid_installer_url(&asset.browser_download_url) {
        return Err(anyhow!("URL d'installateur GitHub invalide").into());
    }

    Ok(Some(GithubUpdate {
        version,
        current_version,
        asset_name: asset.name,
        asset_url: asset.browser_download_url,
        size: asset.size,
        digest: asset.digest,
        notes: release.body,
        html_url: release.html_url,
    }))
}

#[tauri::command]
pub async fn github_download_update(
    asset_url: String,
    asset_name: String,
    digest: Option<String>,
    on_progress: Channel<GithubUpdateProgress>,
) -> Result<String> {
    if !valid_installer_url(&asset_url) {
        return Err(anyhow!("URL d'installateur GitHub invalide").into());
    }
    let Some(file_name) = Path::new(&asset_name)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| *name == asset_name)
    else {
        return Err(anyhow!("Nom d'installateur invalide").into());
    };
    let lower_name = file_name.to_lowercase();
    let expected_extension = if cfg!(target_os = "linux") {
        ".deb"
    } else {
        ".exe"
    };
    if !lower_name.ends_with(expected_extension) || !is_installer_asset(file_name) {
        return Err(anyhow!("Nom d'installateur invalide").into());
    }

    let dir = update_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(file_name);
    if target.exists() {
        let _ = tokio::fs::remove_file(&target).await;
    }

    let response = client()?
        .get(&asset_url)
        .header("Accept", "application/octet-stream")
        .send()
        .await
        .context("téléchargement de la mise à jour impossible")?;
    let status = response.status();
    if !status.is_success() {
        return Err(anyhow!(
            "GitHub a répondu {} lors du téléchargement de la mise à jour",
            status
        )
        .into());
    }
    let total = response.content_length();
    let mut response = response;
    let mut file = tokio::fs::File::create(&target)
        .await
        .context("impossible de créer le fichier de mise à jour")?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;
    let _ = on_progress.send(GithubUpdateProgress {
        downloaded,
        total,
        percent: 0.0,
    });

    while let Some(chunk) = response
        .chunk()
        .await
        .context("téléchargement de la mise à jour interrompu")?
    {
        file.write_all(&chunk)
            .await
            .context("impossible d'écrire l'installateur de mise à jour")?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        let percent = total
            .filter(|total| *total > 0)
            .map(|total| (downloaded as f64 / total as f64 * 100.0).min(100.0))
            .unwrap_or(0.0);
        let _ = on_progress.send(GithubUpdateProgress {
            downloaded,
            total,
            percent,
        });
    }
    file.flush().await?;
    drop(file);

    let actual_digest: String = hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if let Some(expected) = digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
    {
        if !actual_digest.eq_ignore_ascii_case(expected.trim()) {
            let _ = tokio::fs::remove_file(&target).await;
            return Err(anyhow!(
                "L'installateur téléchargé est corrompu (empreinte différente)"
            )
            .into());
        }
    }

    let _ = on_progress.send(GithubUpdateProgress {
        downloaded,
        total: total.or(Some(downloaded)),
        percent: 100.0,
    });
    Ok(target.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn github_install_update(app: tauri::AppHandle, installer_path: String) -> Result<()> {
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        let _ = (app, installer_path);
        Err(anyhow!("Mise à jour automatique indisponible sur ce système").into())
    }

    #[cfg(target_os = "linux")]
    {
        let path = PathBuf::from(&installer_path);
        let expected_dir = update_dir();
        let canonical = tokio::fs::canonicalize(&path)
            .await
            .context("installateur de mise à jour introuvable")?;
        let canonical_dir = tokio::fs::canonicalize(&expected_dir)
            .await
            .context("dossier de mise à jour introuvable")?;
        if !canonical.starts_with(&canonical_dir)
            || canonical
                .extension()
                .and_then(|extension| extension.to_str())
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("deb"))
        {
            return Err(anyhow!("Installateur de mise à jour invalide").into());
        }

        let pkexec = find_in_path("pkexec").ok_or_else(|| {
            anyhow!(
                "pkexec est introuvable. Installe la mise à jour avec : sudo apt install \"{}\"",
                canonical.to_string_lossy()
            )
        })?;
        let mut command = std::process::Command::new(pkexec);
        if let Some(apt_get) = find_in_path("apt-get") {
            command
                .arg(apt_get)
                .arg("install")
                .arg("-y")
                .arg(&canonical);
        } else {
            command.arg("dpkg").arg("-i").arg(&canonical);
        }
        command
            .spawn()
            .context("impossible de lancer l'installation de la mise à jour")?;

        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(600)).await;
            app_handle.exit(0);
        });
        Ok(())
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;

        let path = PathBuf::from(&installer_path);
        let expected_dir = update_dir();
        let canonical = tokio::fs::canonicalize(&path)
            .await
            .context("installateur de mise à jour introuvable")?;
        let canonical_dir = tokio::fs::canonicalize(&expected_dir)
            .await
            .context("dossier de mise à jour introuvable")?;
        if !canonical.starts_with(&canonical_dir)
            || !canonical
                .extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
        {
            return Err(anyhow!("Installateur de mise à jour invalide").into());
        }

        let mut command = std::process::Command::new(&canonical);
        command.args([
            "/VERYSILENT",
            "/SUPPRESSMSGBOXES",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/FORCECLOSEAPPLICATIONS",
        ]);
        command.creation_flags(0x08000000);
        command
            .spawn()
            .context("impossible de lancer l'installateur de mise à jour")?;

        let app_handle = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(800)).await;
            app_handle.exit(0);
        });
        Ok(())
    }
}
