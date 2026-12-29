//! Local skin support for offline (non-premium) Minecraft accounts.
//!
//! Offline accounts have no Mojang profile, so the selected skin is stored in
//! the app configuration directory. For Java launches, a client-side resource
//! pack replaces the vanilla default player textures with that skin. The skin
//! is therefore visible only on this computer.

use std::{
    io::{Cursor, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::state::{Credentials, MinecraftSkinVariant, State};

use super::png_util;

const OFFLINE_SKIN_DIR_NAME: &str = "offline-skins";
const PACK_FILE_NAME: &str = "Ballant Offline Skin.zip";
const PACK_LEGACY_ID: &str = "Ballant Offline Skin.zip";
const PACK_MODERN_ID: &str = "file/Ballant Offline Skin.zip";

const MODERN_DEFAULT_SKIN_NAMES: [&str; 9] = [
    "alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct OfflineEquippedSkin {
    pub texture_key: String,
    pub variant: MinecraftSkinVariant,
}

fn offline_skin_dir(state: &State) -> PathBuf {
    state
        .directories
        .config_dir
        .join(OFFLINE_SKIN_DIR_NAME)
}

fn meta_path(dir: &Path, profile_id: Uuid) -> PathBuf {
    dir.join(format!("{profile_id}.json"))
}

fn texture_path(dir: &Path, profile_id: Uuid) -> PathBuf {
    dir.join(format!("{profile_id}.png"))
}

/// Reads the skin selected for an offline account, if any.
pub(crate) async fn read_offline_equipped(
    state: &State,
    profile_id: Uuid,
) -> crate::Result<Option<(OfflineEquippedSkin, Vec<u8>)>> {
    let dir = offline_skin_dir(state);
    let Ok(meta_bytes) = tokio::fs::read(meta_path(&dir, profile_id)).await
    else {
        return Ok(None);
    };
    let Ok(meta) =
        serde_json::from_slice::<OfflineEquippedSkin>(&meta_bytes)
    else {
        return Ok(None);
    };
    let Ok(texture) = tokio::fs::read(texture_path(&dir, profile_id)).await
    else {
        return Ok(None);
    };
    if !matches!(png_util::dimensions(&texture), Ok((64, 64))) {
        return Ok(None);
    }
    Ok(Some((meta, texture)))
}

/// Saves the skin selected for an offline account.
pub(crate) async fn save_offline_equipped(
    state: &State,
    profile_id: Uuid,
    texture_key: &str,
    variant: MinecraftSkinVariant,
    texture_png: &[u8],
) -> crate::Result<()> {
    let dir = offline_skin_dir(state);
    tokio::fs::create_dir_all(&dir).await?;
    tokio::fs::write(texture_path(&dir, profile_id), texture_png).await?;
    let meta = OfflineEquippedSkin {
        texture_key: texture_key.to_string(),
        variant,
    };
    tokio::fs::write(
        meta_path(&dir, profile_id),
        serde_json::to_vec(&meta)?,
    )
    .await?;
    Ok(())
}

/// Clears the skin selected for an offline account.
pub(crate) async fn clear_offline_equipped(
    state: &State,
    profile_id: Uuid,
) -> crate::Result<()> {
    let dir = offline_skin_dir(state);
    let _ = tokio::fs::remove_file(meta_path(&dir, profile_id)).await;
    let _ = tokio::fs::remove_file(texture_path(&dir, profile_id)).await;
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ReleaseVersion {
    major: u32,
    minor: u32,
    patch: u32,
}

impl ReleaseVersion {
    fn parse(version: &str) -> Option<Self> {
        let mut parts = version.split('.');
        let major = leading_number(parts.next()?)?;
        let minor = leading_number(parts.next()?)?;
        let patch = parts.next().and_then(leading_number).unwrap_or(0);
        Some(Self {
            major,
            minor,
            patch,
        })
    }

    fn supports_resource_packs(self) -> bool {
        self.major > 1 || self.minor >= 8
    }

    fn uses_modern_pack_id(self) -> bool {
        self.major > 1 || self.minor >= 13
    }

    fn uses_modern_player_textures(self) -> bool {
        self.major > 1
            || self.minor > 19
            || (self.minor == 19 && self.patch >= 3)
    }

    fn uses_min_max_format(self) -> bool {
        self.major >= 26
            || (self.major == 1
                && (self.minor > 21
                    || (self.minor == 21 && self.patch >= 9)))
    }

    fn pack_format(self) -> u32 {
        if self.major > 1 {
            return match self.minor {
                0..=1 => 84,
                2 => 88,
                _ => 97,
            };
        }

        match self.minor {
            0..=8 => 1,
            9..=10 => 2,
            11..=12 => 3,
            13..=14 => 4,
            15 => 5,
            16 if self.patch <= 1 => 5,
            16 => 6,
            17 => 7,
            18 => 8,
            19 if self.patch <= 2 => 9,
            19 if self.patch == 3 => 12,
            19 => 13,
            20 if self.patch <= 1 => 15,
            20 if self.patch == 2 => 18,
            20 if self.patch <= 4 => 22,
            20 => 32,
            21 if self.patch <= 1 => 34,
            21 if self.patch <= 3 => 42,
            21 if self.patch == 4 => 46,
            21 if self.patch == 5 => 55,
            21 if self.patch == 6 => 63,
            21 if self.patch <= 8 => 64,
            21 if self.patch <= 10 => 69,
            _ => 75,
        }
    }
}

fn leading_number(value: &str) -> Option<u32> {
    let digits = value
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect::<String>();
    (!digits.is_empty()).then(|| digits.parse().ok()).flatten()
}

fn read_pack_format_from_client_jar(
    state: &State,
    game_version: &str,
) -> Option<[u32; 2]> {
    let jar = state
        .directories
        .version_dir(game_version)
        .join(format!("{game_version}.jar"));
    let file = std::fs::File::open(jar).ok()?;
    let mut archive = zip::ZipArchive::new(file).ok()?;
    let entry = archive.by_name("version.json").ok()?;
    let metadata: serde_json::Value =
        serde_json::from_reader(entry.take(65_536)).ok()?;
    if metadata.get("id")?.as_str()? != game_version {
        return None;
    }
    let pack = metadata.get("pack_version")?;
    let major = pack
        .get("resource_major")
        .or_else(|| pack.get("resource"))?
        .as_u64()?;
    let minor = pack
        .get("resource_minor")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    Some([u32::try_from(major).ok()?, u32::try_from(minor).ok()?])
}

fn build_resource_pack(
    texture: &[u8],
    version: ReleaseVersion,
    format: Option<[u32; 2]>,
) -> crate::Result<Vec<u8>> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored);
    let pack_format = format
        .map_or_else(|| version.pack_format(), |format| format[0]);
    let mut pack = serde_json::Map::new();
    if version.uses_min_max_format() {
        let minor = format.map_or_else(
            || u32::from(version.major == 26 && version.minor >= 3),
            |format| format[1],
        );
        pack.insert("min_format".to_string(), json!([pack_format, minor]));
        pack.insert("max_format".to_string(), json!([pack_format, minor]));
    } else {
        pack.insert("pack_format".to_string(), json!(pack_format));
    }
    pack.insert(
        "description".to_string(),
        json!("Ballant offline skin"),
    );
    let metadata = json!({ "pack": pack });

    zip.start_file("pack.mcmeta", options)
        .map_err(zip_error)?;
    zip.write_all(&serde_json::to_vec(&metadata)?)?;

    if version.uses_modern_player_textures() {
        for model in ["slim", "wide"] {
            for skin_name in MODERN_DEFAULT_SKIN_NAMES {
                let path = format!(
                    "assets/minecraft/textures/entity/player/{model}/{skin_name}.png"
                );
                zip.start_file(path, options).map_err(zip_error)?;
                zip.write_all(texture)?;
            }
        }
    } else {
        for path in [
            "assets/minecraft/textures/entity/steve.png",
            "assets/minecraft/textures/entity/alex.png",
        ] {
            zip.start_file(path, options).map_err(zip_error)?;
            zip.write_all(texture)?;
        }
    }

    zip.finish()
        .map(Cursor::into_inner)
        .map_err(zip_error)
}

fn zip_error(error: zip::result::ZipError) -> crate::Error {
    crate::ErrorKind::LauncherError(format!(
        "Failed to build offline skin resource pack: {error}"
    ))
    .into()
}

async fn remove_pack_if_present(path: &Path) -> crate::Result<()> {
    match tokio::fs::remove_file(path).await {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Builds or removes the client-side offline skin resource pack, and returns
/// the `resourcePacks` entry to enable for this launch.
pub(crate) async fn prepare_offline_skin_resource_pack(
    credentials: &Credentials,
    state: &State,
    instance_dir: &Path,
    game_version: &str,
) -> crate::Result<Option<String>> {
    let pack_path = instance_dir
        .join("resourcepacks")
        .join(PACK_FILE_NAME);
    let Some(version) = ReleaseVersion::parse(game_version) else {
        remove_pack_if_present(&pack_path).await?;
        return Ok(None);
    };
    if !credentials.is_offline() || !version.supports_resource_packs() {
        remove_pack_if_present(&pack_path).await?;
        return Ok(None);
    }

    let Some((_meta, texture)) =
        read_offline_equipped(state, credentials.offline_profile.id).await?
    else {
        remove_pack_if_present(&pack_path).await?;
        return Ok(None);
    };

    let format = read_pack_format_from_client_jar(state, game_version);
    let pack = tokio::task::spawn_blocking(move || {
        build_resource_pack(&texture, version, format)
    })
    .await
    .map_err(|error| {
        crate::ErrorKind::LauncherError(format!(
            "Failed to build offline skin resource pack: {error}"
        ))
    })??;

    if let Some(parent) = pack_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(&pack_path, pack).await?;

    Ok(Some(if version.uses_modern_pack_id() {
        PACK_MODERN_ID.to_string()
    } else {
        PACK_LEGACY_ID.to_string()
    }))
}

/// Computes the `resourcePacks` option value for the launch. Returns `None`
/// when the existing option already matches.
pub(crate) async fn resource_packs_override(
    options_path: &Path,
    pack_entry: Option<&str>,
) -> crate::Result<Option<String>> {
    const KEY: &str = "resourcePacks:";
    let existing = match tokio::fs::read_to_string(options_path).await {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let current_value = existing.as_deref().and_then(|text| {
        text.lines()
            .find_map(|line| line.strip_prefix(KEY))
            .map(str::trim)
    });
    let original = current_value
        .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok());
    let mut packs = original
        .clone()
        .unwrap_or_else(|| vec!["vanilla".to_string()]);
    packs.retain(|pack| pack != PACK_MODERN_ID && pack != PACK_LEGACY_ID);
    if let Some(entry) = pack_entry {
        packs.push(entry.to_string());
    }

    if original.as_ref() == Some(&packs) {
        return Ok(None);
    }
    if current_value.is_none() && pack_entry.is_none() {
        return Ok(None);
    }
    Ok(Some(serde_json::to_string(&packs)?))
}
