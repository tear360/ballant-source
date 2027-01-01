use crate::api::Result;
use anyhow::{Context, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use tauri::plugin::TauriPlugin;
use tauri_plugin_http::reqwest;

const USER_AGENT: &str = "Ballant/1.0.11 (https://github.com/tear360/ballant-source)";
const CF_OFFICIAL_API: &str = "https://api.curseforge.com/v1";
const CF_PUBLIC_RELAY: &str = "https://api.curse.tools/v1/cf";
const CF_MINECRAFT_GAME_ID: u32 = 432;
const CF_BEDROCK_ADDONS_CLASS_ID: u32 = 4559;
const MAX_ADDON_SIZE: u64 = 200 * 1024 * 1024;
const API_KEY_FILE: &str = "curseforge-api-key.txt";

pub fn init<R: tauri::Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("bedrock-addons")
        .invoke_handler(tauri::generate_handler![
            bedrock_addons_search,
            bedrock_addons_install,
            bedrock_addons_installed,
            bedrock_addons_remove,
        ])
        .build()
}

#[derive(Debug, Clone, Serialize)]
pub struct BedrockAddonHit {
    pub project_id: u64,
    pub title: String,
    pub slug: Option<String>,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub author: Option<String>,
    pub categories: Vec<String>,
    pub date_updated: Option<String>,
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BedrockAddonSearchResults {
    pub hits: Vec<BedrockAddonHit>,
    pub total_hits: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockInstalledPack {
    /// `resource` or `behavior`.
    pub kind: String,
    pub dir_name: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BedrockInstalledAddon {
    pub project_id: u64,
    pub title: String,
    pub icon_url: Option<String>,
    pub author: Option<String>,
    pub file_name: String,
    pub installed_at: i64,
    pub packs: Vec<BedrockInstalledPack>,
}

struct CfSource {
    name: &'static str,
    base: String,
    api_key: Option<String>,
}

fn http_client() -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(std::time::Duration::from_secs(45))
        .build()?)
}

async fn curseforge_api_key() -> Option<String> {
    for variable in ["CURSEFORGE_API_KEY", "CF_API_KEY"] {
        if let Ok(key) = std::env::var(variable) {
            let key = key.trim().to_string();
            if !key.is_empty() {
                return Some(key);
            }
        }
    }
    let state = theseus::State::get().await.ok()?;
    let path = state
        .directories
        .config_dir
        .join(API_KEY_FILE);
    let text = tokio::fs::read_to_string(path).await.ok()?;
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
}

async fn curseforge_sources() -> Vec<CfSource> {
    let mut sources = Vec::new();
    if let Some(key) = curseforge_api_key().await {
        sources.push(CfSource {
            name: "API officielle CurseForge",
            base: CF_OFFICIAL_API.to_string(),
            api_key: Some(key),
        });
    }
    sources.push(CfSource {
        name: "relais CurseForge public",
        base: CF_PUBLIC_RELAY.to_string(),
        api_key: None,
    });
    sources
}

async fn cf_request_json(
    client: &reqwest::Client,
    source: &CfSource,
    path: &str,
) -> anyhow::Result<Value> {
    let url = format!("{}{}", source.base.trim_end_matches('/'), path);
    let mut request = client
        .get(&url)
        .header(reqwest::header::ACCEPT, "application/json");
    if let Some(key) = source.api_key.as_deref() {
        request = request.header("x-api-key", key);
    }
    let response = request.send().await?;
    let status = response.status();
    let text = response.text().await?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let message = value["error"]
            .as_str()
            .or_else(|| value["message"].as_str())
            .unwrap_or("erreur CurseForge");
        return Err(anyhow!("{message} (HTTP {})", status.as_u16()));
    }
    if value.is_null() {
        return Err(anyhow!("réponse CurseForge illisible"));
    }
    Ok(value)
}

async fn cf_get_json(path: &str) -> anyhow::Result<Value> {
    let client = http_client()?;
    let sources = curseforge_sources().await;
    let mut errors = Vec::new();
    for source in &sources {
        for attempt in 0..2 {
            match cf_request_json(&client, source, path).await {
                Ok(value) => return Ok(value),
                Err(error) => {
                    if attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    } else {
                        errors.push(format!("{} : {error}", source.name));
                    }
                }
            }
        }
    }
    let mut message = format!(
        "Aucune source CurseForge n'a répondu ({})",
        errors.join(" ; ")
    );
    if !sources.iter().any(|source| source.api_key.is_some()) {
        message.push_str(&format!(
            ". Ajoute une clé API CurseForge dans {API_KEY_FILE} pour utiliser l'API officielle"
        ));
    }
    Err(anyhow!(message))
}

#[tauri::command]
pub async fn bedrock_addons_search(
    query: String,
    sort: Option<String>,
    offset: Option<u32>,
) -> Result<BedrockAddonSearchResults> {
    let sort_field = match sort.as_deref() {
        Some("downloads") => "6",
        Some("updated") => "3",
        _ => "2",
    };
    let path = format!(
        "/mods/search?gameId={}&classId={}&searchFilter={}&sortField={}&sortOrder=desc&pageSize=20&index={}",
        CF_MINECRAFT_GAME_ID,
        CF_BEDROCK_ADDONS_CLASS_ID,
        urlencoding::encode(query.trim()),
        sort_field,
        offset.unwrap_or(0)
    );
    let response = cf_get_json(&path)
        .await
        .context("recherche CurseForge échouée")?;
    let hits = response["data"].as_array().cloned().unwrap_or_default();
    let results: Vec<BedrockAddonHit> = hits
        .into_iter()
        .filter_map(|item| {
            if item["allowModDistribution"].as_bool() == Some(false) {
                return None;
            }
            let project_id = item["id"].as_u64()?;
            let categories = item["categories"]
                .as_array()
                .map(|categories| {
                    categories
                        .iter()
                        .filter_map(|category| {
                            category["name"].as_str().map(str::to_string)
                        })
                        .collect()
                })
                .unwrap_or_default();
            Some(BedrockAddonHit {
                project_id,
                title: item["name"].as_str().unwrap_or_default().to_string(),
                slug: item["slug"].as_str().map(str::to_string),
                description: item["summary"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                icon_url: item["logo"]["thumbnailUrl"]
                    .as_str()
                    .or_else(|| item["logo"]["url"].as_str())
                    .map(str::to_string),
                downloads: item["downloadCount"].as_u64().unwrap_or(0),
                author: item["authors"]
                    .as_array()
                    .and_then(|authors| authors.first())
                    .and_then(|author| author["name"].as_str())
                    .map(str::to_string),
                categories,
                date_updated: item["dateModified"].as_str().map(str::to_string),
                page_url: item["links"]["websiteUrl"].as_str().map(str::to_string),
            })
        })
        .collect();
    let total_hits = response["pagination"]["totalCount"]
        .as_u64()
        .unwrap_or(results.len() as u64);
    Ok(BedrockAddonSearchResults { hits: results, total_hits })
}

fn addon_extension(name: &str) -> Option<&'static str> {
    let lower = name.to_lowercase();
    if lower.ends_with(".mcaddon") {
        Some("mcaddon")
    } else if lower.ends_with(".mcpack") {
        Some("mcpack")
    } else if lower.ends_with(".zip") {
        Some("zip")
    } else {
        None
    }
}

fn pick_addon_file(files: &[Value]) -> Option<Value> {
    let mut candidates: Vec<&Value> = files
        .iter()
        .filter(|file| {
            file["isAvailable"].as_bool() != Some(false)
                && file["fileName"]
                    .as_str()
                    .and_then(addon_extension)
                    .is_some()
        })
        .collect();
    // Prefer release files, then newest first (CurseForge lists newest first).
    candidates.sort_by_key(|file| file["releaseType"].as_u64().unwrap_or(99));
    candidates.first().map(|file| (*file).clone())
}

/// Folder where Minecraft Bedrock stores shared resource and behavior packs.
fn shared_mojang_dir() -> anyhow::Result<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        let bedrock_root = PathBuf::from(&appdata).join("Minecraft Bedrock");
        let modern = bedrock_root
            .join("Users")
            .join("Shared")
            .join("games")
            .join("com.mojang");
        if modern.is_dir() {
            return Ok(modern);
        }
        if bedrock_root.is_dir() {
            std::fs::create_dir_all(&modern)?;
            return Ok(modern);
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        for package in [
            "Microsoft.MinecraftUWP_8wekyb3d8bbwe",
            "Microsoft.MinecraftWindowsBeta_8wekyb3d8bbwe",
        ] {
            let legacy = PathBuf::from(&local)
                .join("Packages")
                .join(package)
                .join("LocalState")
                .join("games")
                .join("com.mojang");
            if legacy.is_dir() {
                return Ok(legacy);
            }
        }
    }
    Err(anyhow!(
        "Dossier de Minecraft Bedrock introuvable. Lance le jeu une première fois."
    ))
}

async fn installed_manifest_path() -> anyhow::Result<PathBuf> {
    let state = theseus::State::get().await?;
    Ok(state
        .directories
        .config_dir
        .join("bedrock-addons.json"))
}

fn load_installed(path: &Path) -> Vec<BedrockInstalledAddon> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

fn save_installed(
    path: &Path,
    addons: &[BedrockInstalledAddon],
) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, serde_json::to_string_pretty(addons)?)?;
    Ok(())
}

fn pack_kind_dir(kind: &str) -> &'static str {
    if kind == "resource" {
        "resource_packs"
    } else {
        "behavior_packs"
    }
}

fn prune_missing(mojang: &Path, addons: Vec<BedrockInstalledAddon>) -> Vec<BedrockInstalledAddon> {
    addons
        .into_iter()
        .filter(|addon| {
            addon.packs.iter().any(|pack| {
                mojang
                    .join(pack_kind_dir(&pack.kind))
                    .join(&pack.dir_name)
                    .is_dir()
            })
        })
        .collect()
}

#[tauri::command]
pub async fn bedrock_addons_installed() -> Result<Vec<BedrockInstalledAddon>> {
    let manifest_path = installed_manifest_path().await?;
    let stored = load_installed(&manifest_path);
    let Ok(mojang) = shared_mojang_dir() else {
        return Ok(stored);
    };
    let addons = prune_missing(&mojang, stored.clone());
    if addons.len() != stored.len() {
        save_installed(&manifest_path, &addons)?;
    }
    Ok(addons)
}

#[tauri::command]
pub async fn bedrock_addons_install(
    project_id: u64,
) -> Result<BedrockInstalledAddon> {
    let mojang = shared_mojang_dir()?;
    let files_path = format!("/mods/{project_id}/files?pageSize=50&index=0");
    let files = cf_get_json(&files_path)
        .await
        .context("liste des fichiers CurseForge indisponible")?;
    let list = files["data"].as_array().cloned().unwrap_or_default();
    let file = pick_addon_file(&list)
        .ok_or_else(|| anyhow!("Aucun fichier d'addon compatible trouvé"))?;
    let file_name = file["fileName"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("Nom de fichier CurseForge absent"))?;
    if Path::new(&file_name)
        .file_name()
        .and_then(|name| name.to_str())
        != Some(file_name.as_str())
    {
        return Err(anyhow!("Nom de fichier CurseForge invalide").into());
    }
    let client = http_client()?;
    let candidates = addon_download_urls(&file, &file_name);
    if candidates.is_empty() {
        return Err(anyhow!("URL de téléchargement CurseForge absente").into());
    }
    let mut bytes = None;
    let mut download_errors = Vec::new();
    for candidate in &candidates {
        match download_addon_file(&client, candidate).await {
            Ok(downloaded) => {
                bytes = Some(downloaded);
                break;
            }
            Err(error) => download_errors.push(error.to_string()),
        }
    }
    let bytes = bytes.ok_or_else(|| {
        anyhow!(
            "Téléchargement de l'addon échoué ({})",
            download_errors.join(" ; ")
        )
    })?;

    let temp = tempfile::tempdir()?;
    extract_zip(&bytes, temp.path())
        .map_err(|error| anyhow!("Extraction de l'addon échouée : {error}"))?;
    expand_nested_archives(temp.path(), 0)?;

    let mut packs_found: Vec<(PathBuf, Value)> = Vec::new();
    let mut roots = Vec::new();
    collect_pack_roots(temp.path(), &mut roots);
    for root in roots {
        let manifest_path = root.join("manifest.json");
        let Ok(text) = std::fs::read_to_string(&manifest_path) else {
            continue;
        };
        let Some(manifest) = parse_manifest_json(&text) else {
            continue;
        };
        packs_found.push((root, manifest));
    }
    if packs_found.is_empty() {
        return Err(anyhow!("Cet addon ne contient aucun pack Minecraft Bedrock").into());
    }

    let manifest_path = installed_manifest_path().await?;
    let mut stored = load_installed(&manifest_path);
    if let Some(previous) = stored.iter().find(|addon| addon.project_id == project_id) {
        for pack in &previous.packs {
            let dir = mojang.join(pack_kind_dir(&pack.kind)).join(&pack.dir_name);
            if dir.is_dir() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }

    let mut installed_packs = Vec::new();
    for (root, manifest) in packs_found {
        let header = &manifest["header"];
        let name = header["name"]
            .as_str()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("Addon")
            .to_string();
        let modules = manifest["modules"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        let mut has_resource = false;
        let mut has_behavior = false;
        for module in &modules {
            let module_type = module["type"].as_str().unwrap_or("").to_lowercase();
            if module_type.contains("resource") || module_type.contains("texture") {
                has_resource = true;
            } else if module_type.contains("data")
                || module_type.contains("script")
                || module_type.contains("behavior")
            {
                has_behavior = true;
            }
        }
        if !has_resource && !has_behavior {
            if has_dir(&root, &["textures", "texts", "sounds", "models", "font", "particles"]) {
                has_resource = true;
            }
            if has_dir(&root, &[
                "functions",
                "entities",
                "loot_tables",
                "recipes",
                "scripts",
                "dialogue",
                "spawn_rules",
                "items",
                "blocks",
            ]) {
                has_behavior = true;
            }
        }
        let mut kinds = Vec::new();
        if has_resource {
            kinds.push("resource");
        }
        if has_behavior {
            kinds.push("behavior");
        }
        if kinds.is_empty() {
            kinds.push("resource");
        }
        let base_name = sanitize_dir_name(&name);
        for kind in kinds {
            let kind_root = mojang.join(pack_kind_dir(kind));
            std::fs::create_dir_all(&kind_root)?;
            let dir_name = unique_pack_dir(&kind_root, &base_name);
            let destination = kind_root.join(&dir_name);
            copy_dir_all(&root, &destination)
                .with_context(|| format!("installation du pack {name} échouée"))?;
            installed_packs.push(BedrockInstalledPack {
                kind: kind.to_string(),
                dir_name,
                name: name.clone(),
            });
        }
    }
    if installed_packs.is_empty() {
        return Err(anyhow!("Cet addon ne contient aucun pack compatible").into());
    }

    let info = cf_get_json(&format!("/mods/{project_id}"))
        .await
        .unwrap_or(Value::Null);
    let data = &info["data"];
    let addon = BedrockInstalledAddon {
        project_id,
        title: data["name"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("Addon {project_id}")),
        icon_url: data["logo"]["thumbnailUrl"]
            .as_str()
            .or_else(|| data["logo"]["url"].as_str())
            .map(str::to_string),
        author: data["authors"]
            .as_array()
            .and_then(|authors| authors.first())
            .and_then(|author| author["name"].as_str())
            .map(str::to_string),
        file_name,
        installed_at: chrono::Utc::now().timestamp(),
        packs: installed_packs,
    };

    stored.retain(|existing| existing.project_id != project_id);
    stored.push(addon.clone());
    save_installed(&manifest_path, &stored)?;
    Ok(addon)
}

#[tauri::command]
pub async fn bedrock_addons_remove(project_id: u64) -> Result<()> {
    let manifest_path = installed_manifest_path().await?;
    let mut stored = load_installed(&manifest_path);
    let Some(index) = stored
        .iter()
        .position(|addon| addon.project_id == project_id)
    else {
        return Ok(());
    };
    let addon = stored.remove(index);
    if let Ok(mojang) = shared_mojang_dir() {
        for pack in &addon.packs {
            let dir = mojang.join(pack_kind_dir(&pack.kind)).join(&pack.dir_name);
            if dir.is_dir() {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
    }
    save_installed(&manifest_path, &stored)?;
    Ok(())
}

fn is_forgecdn_url(input: &str) -> bool {
    reqwest::Url::parse(input).ok().is_some_and(|url| {
        url.scheme() == "https"
            && url
                .host_str()
                .is_some_and(|host| host.ends_with("forgecdn.net"))
    })
}

fn addon_download_urls(file: &Value, file_name: &str) -> Vec<String> {
    let mut urls = Vec::new();
    if let Some(url) = file["downloadUrl"].as_str() {
        if is_forgecdn_url(url) {
            urls.push(url.to_string());
        }
    }
    let id = file["id"].as_u64().unwrap_or(0);
    if id > 0 {
        let encoded = urlencoding::encode(file_name);
        for host in ["mediafilez.forgecdn.net", "edge.forgecdn.net"] {
            let candidate = format!(
                "https://{host}/files/{}/{}/{encoded}",
                id / 1000,
                id % 1000
            );
            if !urls.contains(&candidate) {
                urls.push(candidate);
            }
        }
    }
    urls
}

async fn download_addon_file(
    client: &reqwest::Client,
    url: &str,
) -> anyhow::Result<Vec<u8>> {
    let response = client.get(url).send().await?.error_for_status()?;
    if response.content_length().unwrap_or(0) > MAX_ADDON_SIZE {
        return Err(anyhow!("fichier trop volumineux"));
    }
    let bytes = response.bytes().await?;
    if bytes.len() as u64 > MAX_ADDON_SIZE {
        return Err(anyhow!("fichier trop volumineux"));
    }
    Ok(bytes.to_vec())
}

fn extract_zip(bytes: &[u8], destination: &Path) -> anyhow::Result<()> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .context("archive d'addon illisible")?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index)?;
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let out = destination.join(enclosed);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut buffer = Vec::new();
            entry.read_to_end(&mut buffer)?;
            std::fs::write(&out, &buffer)?;
        }
    }
    Ok(())
}

/// `.mcaddon` files are zip archives that contain `.mcpack` zip archives.
/// Extract those nested archives next to the originals so the packs inside are found.
fn expand_nested_archives(dir: &Path, depth: u32) -> anyhow::Result<()> {
    if depth >= 3 {
        return Ok(());
    }
    let mut nested = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            expand_nested_archives(&path, depth)?;
        } else if path.is_file() {
            let is_archive = path
                .extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    matches!(ext.to_lowercase().as_str(), "mcpack" | "mcaddon" | "zip")
                });
            if is_archive {
                nested.push(path);
            }
        }
    }
    for path in nested {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let stem = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("pack")
            .to_string();
        let destination = path
            .parent()
            .unwrap_or(dir)
            .join(format!("{stem}__extracted"));
        if extract_zip(&bytes, &destination).is_ok() {
            let _ = expand_nested_archives(&destination, depth + 1);
        } else {
            let _ = std::fs::remove_dir_all(&destination);
        }
    }
    Ok(())
}

fn has_dir(root: &Path, names: &[&str]) -> bool {
    names.iter().any(|name| root.join(name).is_dir())
}

/// Some Bedrock manifests contain comments or trailing commas, which strict JSON rejects.
fn parse_manifest_json(text: &str) -> Option<Value> {
    let text = text.trim_start_matches('\u{feff}');
    if let Ok(value) = serde_json::from_str::<Value>(text) {
        return Some(value);
    }
    let mut cleaned = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    while let Some(c) = chars.next() {
        if in_string {
            cleaned.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_string = false;
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                cleaned.push(c);
            }
            '/' if chars.peek() == Some(&'/') => {
                for next in chars.by_ref() {
                    if next == '\n' {
                        cleaned.push('\n');
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = '\0';
                for next in chars.by_ref() {
                    if prev == '*' && next == '/' {
                        break;
                    }
                    prev = next;
                }
            }
            _ => cleaned.push(c),
        }
    }
    let chars: Vec<char> = cleaned.chars().collect();
    let mut without_trailing = String::with_capacity(cleaned.len());
    for (index, &character) in chars.iter().enumerate() {
        if character == ',' {
            let next = chars[index + 1..].iter().find(|c| !c.is_whitespace());
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        without_trailing.push(character);
    }
    serde_json::from_str::<Value>(&without_trailing).ok()
}

fn collect_pack_roots(dir: &Path, roots: &mut Vec<PathBuf>) {
    if dir.join("manifest.json").is_file() {
        roots.push(dir.to_path_buf());
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_pack_roots(&path, roots);
        }
    }
}

fn sanitize_dir_name(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|character| {
            if "<>:\"/\\|?*".contains(character) || character.is_control() {
                '_'
            } else {
                character
            }
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() {
        "Addon".to_string()
    } else {
        trimmed.chars().take(80).collect()
    }
}

fn unique_pack_dir(kind_root: &Path, base_name: &str) -> String {
    if !kind_root.join(base_name).exists() {
        return base_name.to_string();
    }
    let mut counter = 2;
    loop {
        let candidate = format!("{base_name} ({counter})");
        if !kind_root.join(&candidate).exists() {
            return candidate;
        }
        counter += 1;
    }
}

fn copy_dir_all(source: &Path, destination: &Path) -> anyhow::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = destination.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else if file_type.is_file() {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
