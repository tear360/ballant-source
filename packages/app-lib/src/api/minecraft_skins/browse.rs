//! Online skin browsing (laby.net) and the local skin library.

use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
    time::Duration,
};

use base64::Engine;
use dashmap::DashMap;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

use super::{MinecraftSkinVariant, UrlOrBlob, offline, png_util};
use crate::{
    ErrorKind, State, state::Credentials,
    util::fetch::INSECURE_REQWEST_CLIENT,
};

const LABY_API_BASE: &str = "https://laby.net";
const LIBRARY_DIR_NAME: &str = "skin-library";
const LIBRARY_INDEX_FILE: &str = "library.json";
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const PREVIEW_CACHE_LIMIT: usize = 256;

static LIBRARY_LOCK: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));
static PREVIEW_CACHE: LazyLock<DashMap<String, String>> =
    LazyLock::new(DashMap::new);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OnlineSkin {
    pub id: String,
    pub name: Option<String>,
    pub tags: Vec<String>,
    pub variant: MinecraftSkinVariant,
    pub use_count: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LibrarySkin {
    pub id: String,
    pub name: Option<String>,
    pub variant: MinecraftSkinVariant,
    /// PNG data URL of the skin texture.
    pub texture: String,
}

#[derive(Debug, Deserialize)]
struct LabySearchResponse {
    #[serde(default)]
    results: Vec<LabySearchResult>,
}

#[derive(Debug, Deserialize)]
struct LabySearchResult {
    image_hash: String,
    #[serde(default)]
    use_count: u64,
    #[serde(default)]
    tags: Option<String>,
    #[serde(default)]
    top_tags: Vec<String>,
    #[serde(default)]
    slim: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct LibraryEntry {
    id: String,
    #[serde(default)]
    name: Option<String>,
    variant: MinecraftSkinVariant,
}

fn validate_image_hash(id: &str) -> crate::Result<()> {
    if id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        Ok(())
    } else {
        Err(ErrorKind::InputError("invalid skin id".to_string()).into())
    }
}

fn validate_order(order: Option<&str>) -> &'static str {
    match order {
        Some("trending_7d") => "trending_7d",
        Some("trending_30d") => "trending_30d",
        Some("most_used") => "most_used",
        Some("latest") => "latest",
        _ => "trending_24h",
    }
}

fn library_dir(state: &State) -> PathBuf {
    state.directories.config_dir.join(LIBRARY_DIR_NAME)
}

async fn read_library_entries(
    dir: &Path,
) -> crate::Result<Vec<LibraryEntry>> {
    let path = dir.join(LIBRARY_INDEX_FILE);
    match tokio::fs::read(&path).await {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            Ok(Vec::new())
        }
        Err(error) => Err(error.into()),
    }
}

async fn write_library_entries(
    dir: &Path,
    entries: &[LibraryEntry],
) -> crate::Result<()> {
    tokio::fs::create_dir_all(dir).await?;
    let data = serde_json::to_vec_pretty(entries)?;
    let path = dir.join(LIBRARY_INDEX_FILE);
    let tmp = dir.join(format!("{LIBRARY_INDEX_FILE}.tmp"));
    tokio::fs::write(&tmp, data).await?;
    tokio::fs::rename(&tmp, &path).await?;
    Ok(())
}

/// Searches skins from laby.net.
pub async fn browse_online_skins(
    order: Option<&str>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> crate::Result<Vec<OnlineSkin>> {
    let order = validate_order(order);
    let offset = offset.unwrap_or(0).min(5000);
    let limit = limit.unwrap_or(24).clamp(1, 48);
    let url = format!(
        "{LABY_API_BASE}/api/v3/search/textures/skin?size={limit}&offset={offset}&order={order}"
    );
    let response = INSECURE_REQWEST_CLIENT
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?
        .json::<LabySearchResponse>()
        .await?;

    Ok(response
        .results
        .into_iter()
        .filter(|result| validate_image_hash(&result.image_hash).is_ok())
        .map(|result| {
            let tags = result
                .top_tags
                .into_iter()
                .filter(|tag| !tag.trim().is_empty())
                .collect::<Vec<_>>();
            let name = result
                .tags
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(ToOwned::to_owned);
            OnlineSkin {
                id: result.image_hash,
                name,
                tags,
                variant: if result.slim {
                    MinecraftSkinVariant::Slim
                } else {
                    MinecraftSkinVariant::Classic
                },
                use_count: result.use_count,
            }
        })
        .collect())
}

/// Returns a rendered full-body preview of an online skin as a PNG data URL.
pub async fn get_online_skin_preview(id: &str) -> crate::Result<String> {
    validate_image_hash(id)?;
    if let Some(cached) = PREVIEW_CACHE.get(id) {
        return Ok(cached.clone());
    }
    let url = format!("{LABY_API_BASE}/api/v3/render/skin/{id}.png");
    let bytes = INSECURE_REQWEST_CLIENT
        .get(url)
        .header("Accept", "image/png")
        .header("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(15))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let data_url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    );
    if PREVIEW_CACHE.len() >= PREVIEW_CACHE_LIMIT {
        PREVIEW_CACHE.clear();
    }
    PREVIEW_CACHE.insert(id.to_string(), data_url.clone());
    Ok(data_url)
}

/// Downloads a skin from laby.net and adds it to the local skin library.
pub async fn import_online_skin(
    id: &str,
    name: Option<&str>,
    variant: MinecraftSkinVariant,
) -> crate::Result<LibrarySkin> {
    validate_image_hash(id)?;
    let state = State::get().await?;
    let _guard = LIBRARY_LOCK.lock().await;
    let dir = library_dir(&state);
    let mut entries = read_library_entries(&dir).await?;

    let existing_variant = entries
        .iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.variant);
    let variant = if variant == MinecraftSkinVariant::Unknown {
        existing_variant.unwrap_or(MinecraftSkinVariant::Classic)
    } else {
        variant
    };

    let texture_path = dir.join(format!("{id}.png"));
    let normalized = if texture_path.is_file() {
        let bytes = tokio::fs::read(&texture_path).await?;
        png_util::normalize_skin_texture(&UrlOrBlob::Blob(bytes.into())).await?
    } else {
        let url = format!("{LABY_API_BASE}/texture/{id}.png");
        let bytes = INSECURE_REQWEST_CLIENT
            .get(url)
            .header("Accept", "image/png")
            .header("User-Agent", USER_AGENT)
            .timeout(Duration::from_secs(20))
            .send()
            .await?
            .error_for_status()?
            .bytes()
            .await?;
        let (width, height) = png_util::dimensions(&bytes)?;
        if width != 64 || ![32, 64].contains(&height) {
            return Err(ErrorKind::InvalidSkinTexture.into());
        }
        let normalized =
            png_util::normalize_skin_texture(&UrlOrBlob::Blob(bytes)).await?;
        tokio::fs::create_dir_all(&dir).await?;
        tokio::fs::write(&texture_path, &normalized).await?;
        normalized
    };

    let name = name
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned);
    if let Some(entry) = entries.iter_mut().find(|entry| entry.id == id) {
        entry.variant = variant;
        if name.is_some() {
            entry.name = name;
        }
    } else {
        entries.insert(
            0,
            LibraryEntry {
                id: id.to_string(),
                name,
                variant,
            },
        );
    }
    write_library_entries(&dir, &entries).await?;

    let texture = png_util::blob_to_data_url(&normalized)
        .or_else(|| {
            png_util::blob_to_data_url(include_bytes!(
                "assets/default/MissingNo.png"
            ))
        })
        .map(|url| url.to_string())
        .unwrap_or_default();

    Ok(LibrarySkin {
        id: id.to_string(),
        name: entries.iter().find(|entry| entry.id == id).and_then(|entry| entry.name.clone()),
        variant,
        texture,
    })
}

/// Returns the skins saved in the local skin library.
pub async fn get_library_skins() -> crate::Result<Vec<LibrarySkin>> {
    let state = State::get().await?;
    let dir = library_dir(&state);
    let entries = read_library_entries(&dir).await?;
    let mut skins = Vec::with_capacity(entries.len());

    for entry in entries {
        let path = dir.join(format!("{}.png", entry.id));
        let Ok(bytes) = tokio::fs::read(&path).await else {
            continue;
        };
        let Some(url) = png_util::blob_to_data_url(&bytes) else {
            continue;
        };
        skins.push(LibrarySkin {
            id: entry.id,
            name: entry.name,
            variant: entry.variant,
            texture: url.to_string(),
        });
    }

    Ok(skins)
}

/// Removes a skin from the local skin library.
pub async fn remove_library_skin(id: &str) -> crate::Result<()> {
    validate_image_hash(id)?;
    let state = State::get().await?;
    let _guard = LIBRARY_LOCK.lock().await;
    let dir = library_dir(&state);
    let mut entries = read_library_entries(&dir).await?;
    let previous_len = entries.len();
    entries.retain(|entry| entry.id != id);
    if entries.len() != previous_len {
        write_library_entries(&dir, &entries).await?;
    }
    let _ = tokio::fs::remove_file(dir.join(format!("{id}.png"))).await;

    if let Ok(Some(credentials)) =
        Credentials::get_default_credential(&state.pool).await
        && credentials.is_offline()
        && let Ok(Some((equipped, _))) = offline::read_offline_equipped(
            &state,
            credentials.offline_profile.id,
        )
        .await
        && equipped.texture_key == format!("library-{id}")
    {
        let _ = offline::clear_offline_equipped(
            &state,
            credentials.offline_profile.id,
        )
        .await;
    }

    Ok(())
}
