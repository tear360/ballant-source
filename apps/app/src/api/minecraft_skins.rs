use crate::api::Result;

use std::path::Path;
use theseus::minecraft_skins::{
    self, Bytes, Cape, LibrarySkin, MinecraftSkinVariant, OnlineSkin, Skin,
    SkinEars, UrlOrBlob,
};
use url::Url;

use super::utils::tauri_convert_file_src;

pub fn init<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::new("minecraft-skins")
        .invoke_handler(tauri::generate_handler![
            get_available_capes,
            get_available_skins,
            add_and_equip_custom_skin,
            equip_skin,
            remove_custom_skin,
            save_custom_skin,
            set_custom_skin_order,
            unequip_skin,
            flush_pending_skin_change,
            flush_pending_skin_change_for_profile,
            normalize_skin_texture,
            get_dragged_skin_data,
            render_skin_preview,
            render_skin_head,
            render_offline_account_head,
            get_skin_ears,
            browse_online_skins,
            get_online_skin_preview,
            import_online_skin,
            get_library_skins,
            remove_library_skin,
        ])
        .build()
}

/// `invoke('plugin:minecraft-skins|get_available_capes')`
///
/// See also: [minecraft_skins::get_available_capes]
#[tauri::command]
pub async fn get_available_capes() -> Result<Vec<Cape>> {
    Ok(minecraft_skins::get_available_capes().await?)
}

/// `invoke('plugin:minecraft-skins|get_available_skins')`
///
/// See also: [minecraft_skins::get_available_skins]
#[tauri::command]
pub async fn get_available_skins() -> Result<Vec<Skin>> {
    Ok(minecraft_skins::get_available_skins().await?)
}

/// `invoke('plugin:minecraft-skins|add_and_equip_custom_skin', texture_blob, variant, cape)`
///
/// See also: [minecraft_skins::add_and_equip_custom_skin]
#[tauri::command]
pub async fn add_and_equip_custom_skin(
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape: Option<Cape>,
) -> Result<Skin> {
    Ok(
        minecraft_skins::add_and_equip_custom_skin(texture_blob, variant, cape)
            .await?,
    )
}

/// `invoke('plugin:minecraft-skins|equip_skin', skin)`
///
/// See also: [minecraft_skins::equip_skin]
#[tauri::command]
pub async fn equip_skin(skin: Skin) -> Result<()> {
    Ok(minecraft_skins::equip_skin(skin).await?)
}

/// `invoke('plugin:minecraft-skins|remove_custom_skin', skin)`
///
/// See also: [minecraft_skins::remove_custom_skin]
#[tauri::command]
pub async fn remove_custom_skin(skin: Skin) -> Result<()> {
    Ok(minecraft_skins::remove_custom_skin(skin).await?)
}

/// `invoke('plugin:minecraft-skins|save_custom_skin', skin, texture_blob, variant, cape, replace_texture)`
///
/// See also: [minecraft_skins::save_custom_skin]
#[tauri::command]
pub async fn save_custom_skin(
    skin: Skin,
    texture_blob: Bytes,
    variant: MinecraftSkinVariant,
    cape: Option<Cape>,
    replace_texture: bool,
) -> Result<Skin> {
    Ok(minecraft_skins::save_custom_skin(
        skin,
        texture_blob,
        variant,
        cape,
        replace_texture,
    )
    .await?)
}

/// `invoke('plugin:minecraft-skins|set_custom_skin_order', texture_keys)`
///
/// See also: [minecraft_skins::set_custom_skin_order]
#[tauri::command]
pub async fn set_custom_skin_order(texture_keys: Vec<String>) -> Result<()> {
    Ok(minecraft_skins::set_custom_skin_order(texture_keys).await?)
}

/// `invoke('plugin:minecraft-skins|unequip_skin')`
///
/// See also: [minecraft_skins::unequip_skin]
#[tauri::command]
pub async fn unequip_skin() -> Result<()> {
    Ok(minecraft_skins::unequip_skin().await?)
}

/// `invoke('plugin:minecraft-skins|flush_pending_skin_change')`
///
/// See also: [minecraft_skins::flush_pending_skin_change]
#[tauri::command]
pub async fn flush_pending_skin_change() -> Result<()> {
    Ok(minecraft_skins::flush_pending_skin_change().await?)
}

/// `invoke('plugin:minecraft-skins|flush_pending_skin_change_for_profile', profile_id)`
///
/// See also: [minecraft_skins::flush_pending_skin_change_for_profile]
#[tauri::command]
pub async fn flush_pending_skin_change_for_profile(
    profile_id: uuid::Uuid,
) -> Result<()> {
    Ok(
        minecraft_skins::flush_pending_skin_change_for_profile(profile_id)
            .await?,
    )
}

/// `invoke('plugin:minecraft-skins|normalize_skin_texture')`
///
/// See also: [minecraft_skins::normalize_skin_texture]
#[tauri::command]
pub async fn normalize_skin_texture(texture: UrlOrBlob) -> Result<Bytes> {
    Ok(minecraft_skins::normalize_skin_texture(&texture).await?)
}

/// `invoke('plugin:minecraft-skins|get_dragged_skin_data', path)`
///
/// See also: [minecraft_skins::get_dragged_skin_data]
#[tauri::command]
pub async fn get_dragged_skin_data(path: String) -> Result<Bytes> {
    let path = Path::new(&path);
    Ok(minecraft_skins::get_dragged_skin_data(path).await?)
}

/// `invoke('plugin:minecraft-skins|render_skin_preview', skin, cape_texture)`
///
/// See also: [minecraft_skins::render_skin_preview]
#[tauri::command]
pub async fn render_skin_preview(
    skin: Skin,
    cape_texture: Option<Url>,
) -> Result<String> {
    let path =
        minecraft_skins::render_skin_preview(&skin, cape_texture.as_ref())
            .await?;
    Ok(tauri_convert_file_src(&path)?.to_string())
}

/// `invoke('plugin:minecraft-skins|render_skin_head', skin)`
///
/// See also: [minecraft_skins::render_skin_head]
#[tauri::command]
pub async fn render_skin_head(skin: Skin) -> Result<String> {
    let path = minecraft_skins::render_skin_head(&skin).await?;
    Ok(tauri_convert_file_src(&path)?.to_string())
}

/// `invoke('plugin:minecraft-skins|render_offline_account_head', profile_id)`
#[tauri::command]
pub async fn render_offline_account_head(
    profile_id: uuid::Uuid,
) -> Result<Option<String>> {
    Ok(match minecraft_skins::render_offline_account_head(profile_id).await? {
        Some(path) => Some(tauri_convert_file_src(&path)?.to_string()),
        None => None,
    })
}

/// `invoke('plugin:minecraft-skins|get_skin_ears', texture, slim)`
///
/// See also: [minecraft_skins::get_skin_ears]
#[tauri::command]
pub async fn get_skin_ears(
    texture: UrlOrBlob,
    slim: bool,
) -> Result<Option<SkinEars>> {
    Ok(minecraft_skins::get_skin_ears(&texture, slim).await?)
}

/// `invoke('plugin:minecraft-skins|browse_online_skins', order, offset, limit)`
///
/// See also: [minecraft_skins::browse_online_skins]
#[tauri::command]
pub async fn browse_online_skins(
    order: Option<String>,
    offset: Option<u32>,
    limit: Option<u32>,
) -> Result<Vec<OnlineSkin>> {
    Ok(minecraft_skins::browse_online_skins(order.as_deref(), offset, limit).await?)
}

/// `invoke('plugin:minecraft-skins|get_online_skin_preview', id)`
///
/// See also: [minecraft_skins::get_online_skin_preview]
#[tauri::command]
pub async fn get_online_skin_preview(id: String) -> Result<String> {
    Ok(minecraft_skins::get_online_skin_preview(&id).await?)
}

/// `invoke('plugin:minecraft-skins|import_online_skin', id, name, variant)`
///
/// See also: [minecraft_skins::import_online_skin]
#[tauri::command]
pub async fn import_online_skin(
    id: String,
    name: Option<String>,
    variant: MinecraftSkinVariant,
) -> Result<LibrarySkin> {
    Ok(
        minecraft_skins::import_online_skin(&id, name.as_deref(), variant)
            .await?,
    )
}

/// `invoke('plugin:minecraft-skins|get_library_skins')`
///
/// See also: [minecraft_skins::get_library_skins]
#[tauri::command]
pub async fn get_library_skins() -> Result<Vec<LibrarySkin>> {
    Ok(minecraft_skins::get_library_skins().await?)
}

/// `invoke('plugin:minecraft-skins|remove_library_skin', id)`
///
/// See also: [minecraft_skins::remove_library_skin]
#[tauri::command]
pub async fn remove_library_skin(id: String) -> Result<()> {
    Ok(minecraft_skins::remove_library_skin(&id).await?)
}
