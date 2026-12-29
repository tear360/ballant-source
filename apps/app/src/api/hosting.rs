use crate::api::Result;
use anyhow::{anyhow, Context};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock};
use tauri::ipc::Channel;
use tauri::plugin::TauriPlugin;
use tauri_plugin_http::reqwest;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::Mutex;

const USER_AGENT: &str = "Ballant/1.0.0 (https://github.com/tear360/ballant)";
const MAX_LOG_LINES: usize = 500;
const FABRIC_INSTALLER_META: &str =
    "https://maven.fabricmc.net/net/fabricmc/fabric-installer/maven-metadata.xml";
const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const SPIGOT_BUILDTOOLS: &str =
    "https://hub.spigotmc.org/jenkins/job/BuildTools/lastSuccessfulBuild/artifact/target/BuildTools.jar";
const MAX_EDIT_FILE_SIZE: u64 = 1_000_000;

pub fn init<R: tauri::Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("hosting")
        .invoke_handler(tauri::generate_handler![
            hosting_list,
            hosting_get_domain,
            hosting_set_domain,
            hosting_versions,
            hosting_create,
            hosting_delete,
            hosting_start,
            hosting_update_settings,
            hosting_set_icon,
            hosting_retry_tunnel,
            hosting_stop,
            hosting_status,
            hosting_logs,
            hosting_command,
            hosting_players,
            hosting_files,
            hosting_read_file,
            hosting_write_file,
            hosting_create_file,
            hosting_create_dir,
            hosting_rename_path,
            hosting_upload_file,
            hosting_delete_path,
            hosting_content,
            hosting_search_projects,
            hosting_add_content,
            hosting_install_project,
        ])
        .on_event(|_app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                tauri::async_runtime::block_on(stop_all());
            }
        })
        .build()
}

fn default_memory_mb() -> u32 {
    2048
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalServer {
    pub id: String,
    pub name: String,
    pub software: String,
    pub mc_version: String,
    pub port: u16,
    #[serde(default = "default_memory_mb")]
    pub memory_mb: u32,
    #[serde(default)]
    pub subdomain: Option<String>,
    #[serde(default)]
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HostingServerView {
    pub id: String,
    pub name: String,
    pub software: String,
    pub mc_version: String,
    pub port: u16,
    pub memory_mb: u32,
    pub subdomain: Option<String>,
    pub running: bool,
    pub address: Option<String>,
    pub tunnel_error: Option<String>,
    pub custom_address: Option<String>,
    pub domain_error: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerEntry {
    pub name: String,
    pub uuid: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayersView {
    pub online: Vec<String>,
    pub ops: Vec<PlayerEntry>,
    pub whitelist: Vec<PlayerEntry>,
    pub banned: Vec<PlayerEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContentView {
    pub kind: Option<String>,
    pub dir: Option<String>,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModrinthSearchHit {
    pub project_id: String,
    pub slug: Option<String>,
    pub title: String,
    pub description: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub followers: u64,
    pub author: Option<String>,
    pub categories: Vec<String>,
    pub display_categories: Vec<String>,
    pub environment: Vec<String>,
    pub date_created: Option<String>,
    pub date_modified: Option<String>,
    pub color: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModrinthSearchResults {
    pub hits: Vec<ModrinthSearchHit>,
    pub total_hits: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostingCreateProgress {
    pub stage: String,
    pub java_version: Option<u32>,
    pub percent: u8,
}

fn create_stage_percent(stage: &str) -> u8 {
    match stage {
        "preparing" => 5,
        "download" => 20,
        "java" => 35,
        "install" => 60,
        "build" => 60,
        "finalize" => 90,
        _ => 0,
    }
}

fn report_create_progress(progress: &Channel<HostingCreateProgress>, stage: &str) {
    let _ = progress.send(HostingCreateProgress {
        stage: stage.to_string(),
        java_version: None,
        percent: create_stage_percent(stage),
    });
}

fn report_java_progress(progress: &Channel<HostingCreateProgress>, java_version: u32) {
    let _ = progress.send(HostingCreateProgress {
        stage: "java".to_string(),
        java_version: Some(java_version),
        percent: create_stage_percent("java"),
    });
}

struct RunningServer {
    child: Child,
    stdin: Option<Arc<Mutex<ChildStdin>>>,
    online: Arc<Mutex<Vec<String>>>,
    tunnel: Option<Child>,
    address: Arc<Mutex<Option<String>>>,
    tunnel_error: Arc<Mutex<Option<String>>>,
    custom_address: Arc<Mutex<Option<String>>>,
    domain_error: Arc<Mutex<Option<String>>>,
}

static RUNNING: LazyLock<Mutex<HashMap<String, RunningServer>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static LOGS: LazyLock<Mutex<HashMap<String, Arc<Mutex<Vec<String>>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

const CLOUDFLARE_API: &str = "https://api.cloudflare.com/client/v4";
const DEFAULT_DOMAIN: &str = "chorizo.dpdns.org";
const DNS_WORKER_URL: &str = "https://ballant-dns.degreleo23-09e.workers.dev";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct DomainConfig {
    #[serde(default)]
    domain: Option<String>,
    #[serde(default)]
    api_token: Option<String>,
    #[serde(default)]
    zone_id: Option<String>,
    #[serde(default)]
    zone_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HostingDomainView {
    pub domain: Option<String>,
    pub token_set: bool,
}

async fn load_domain_config(root: &Path) -> DomainConfig {
    let Ok(text) = tokio::fs::read_to_string(root.join("domain.json")).await else {
        return DomainConfig::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

async fn save_domain_config(root: &Path, config: &DomainConfig) -> anyhow::Result<()> {
    let path = root.join("domain.json");
    tokio::fs::write(&path, serde_json::to_string_pretty(config)?).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn normalize_domain(input: &str) -> anyhow::Result<String> {
    let trimmed = input.trim().trim_end_matches('.').to_ascii_lowercase();
    let without_scheme = trimmed
        .strip_prefix("https://")
        .or_else(|| trimmed.strip_prefix("http://"))
        .unwrap_or(&trimmed);
    let domain = without_scheme
        .split('/')
        .next()
        .unwrap_or_default()
        .to_string();
    let valid = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.starts_with('-')
        && !domain.ends_with('-')
        && !domain.contains("..")
        && domain
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-');
    if !valid {
        return Err(anyhow!(
            "Domaine invalide : entre par exemple chorizo.dpdns.org"
        ));
    }
    Ok(domain)
}

fn normalize_subdomain(input: &str) -> anyhow::Result<String> {
    let subdomain = input.trim().to_ascii_lowercase();
    let valid = !subdomain.is_empty()
        && subdomain.len() <= 63
        && !subdomain.starts_with('-')
        && !subdomain.ends_with('-')
        && subdomain
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !valid {
        return Err(anyhow!(
            "Sous-domaine invalide : lettres minuscules, chiffres et tirets seulement (63 caractères maximum)."
        ));
    }
    Ok(subdomain)
}

fn slugify_subdomain(name: &str) -> String {
    let mut out = String::new();
    for character in name.chars() {
        let lower = character.to_ascii_lowercase();
        if lower.is_ascii_lowercase() || lower.is_ascii_digit() {
            out.push(lower);
        } else if matches!(character, ' ' | '-' | '_' | '.')
            && !out.is_empty()
            && !out.ends_with('-')
        {
            out.push('-');
        }
    }
    let cleaned: String = out
        .trim_matches('-')
        .chars()
        .take(63)
        .collect::<String>()
        .trim_end_matches('-')
        .to_string();
    if cleaned.is_empty() {
        "serveur".to_string()
    } else {
        cleaned
    }
}

fn unique_subdomain(base: &str, servers: &[LocalServer], except_id: Option<&str>) -> String {
    let taken = |candidate: &str| {
        servers.iter().any(|server| {
            if except_id.is_some_and(|id| server.id == id) {
                return false;
            }
            server.subdomain.as_deref() == Some(candidate)
        })
    };
    if !taken(base) {
        return base.to_string();
    }
    for number in 2..1000 {
        let suffix = format!("-{number}");
        let stem: String = base.chars().take(63 - suffix.len()).collect();
        let candidate = format!("{stem}{suffix}");
        if !taken(&candidate) {
            return candidate;
        }
    }
    base.to_string()
}

fn generate_secret() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

async fn ensure_server_identity(server: &mut LocalServer) -> anyhow::Result<()> {
    if server.subdomain.is_some() && server.secret.is_some() {
        return Ok(());
    }
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    let Some(index) = servers.iter().position(|entry| entry.id == server.id) else {
        return Ok(());
    };
    if servers[index].subdomain.is_none() {
        let base = slugify_subdomain(&servers[index].name);
        servers[index].subdomain = Some(unique_subdomain(&base, &servers, Some(&server.id)));
    }
    if servers[index].secret.is_none() {
        servers[index].secret = Some(generate_secret());
    }
    *server = servers[index].clone();
    save_servers(&root, &servers).await?;
    Ok(())
}

async fn dns_worker_request(
    method: reqwest::Method,
    url: &str,
    body: Option<Value>,
) -> anyhow::Result<Value> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let mut request = client
        .request(method, url)
        .header(reqwest::header::ACCEPT, "application/json");
    if let Some(body) = body {
        request = request
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
    }
    let response = request.send().await.context("Relais DNS injoignable")?;
    let status = response.status();
    let text = response.text().await?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if !status.is_success() {
        let message = value["error"]
            .as_str()
            .map(str::to_string)
            .unwrap_or_else(|| format!("erreur HTTP {}", status.as_u16()));
        return Err(anyhow!("{message}"));
    }
    Ok(value)
}

async fn cf_api(
    token: &str,
    method: reqwest::Method,
    url: &str,
    body: Option<Value>,
) -> anyhow::Result<Value> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let mut request = client
        .request(method, url)
        .bearer_auth(token)
        .header(reqwest::header::ACCEPT, "application/json");
    if let Some(body) = body {
        request = request
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body.to_string());
    }
    let response = request.send().await.context("Cloudflare injoignable")?;
    let status = response.status();
    let text = response.text().await?;
    let value: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
    if value["success"].as_bool() != Some(true) {
        let message = value["errors"]
            .as_array()
            .and_then(|errors| errors.first())
            .and_then(|error| error["message"].as_str())
            .map(str::to_string)
            .unwrap_or_else(|| format!("erreur HTTP {status}"));
        return Err(anyhow!("Cloudflare : {message}"));
    }
    Ok(value["result"].clone())
}

async fn resolve_zone(token: &str, domain: &str) -> anyhow::Result<(String, String)> {
    let labels: Vec<&str> = domain.split('.').collect();
    for index in 0..labels.len().saturating_sub(1) {
        let candidate = labels[index..].join(".");
        let mut url = reqwest::Url::parse(&format!("{CLOUDFLARE_API}/zones"))?;
        url.query_pairs_mut()
            .append_pair("name", &candidate)
            .append_pair("per_page", "50");
        let zones = cf_api(token, reqwest::Method::GET, url.as_str(), None).await?;
        let found = zones.as_array().and_then(|items| {
            items.iter().find(|zone| {
                zone["name"]
                    .as_str()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&candidate))
            })
        });
        if let Some(zone) = found {
            let id = zone["id"].as_str().unwrap_or_default().to_string();
            let name = zone["name"].as_str().unwrap_or_default().to_string();
            if !id.is_empty() {
                return Ok((id, name));
            }
        }
    }
    Err(anyhow!(
        "Zone Cloudflare introuvable pour {domain}. Vérifie le domaine et les droits du jeton (Zone:Read et DNS:Edit)."
    ))
}

fn parse_host_port(address: &str) -> Option<(String, u16)> {
    let (host, port) = address.rsplit_once(':')?;
    let port = port.parse::<u16>().ok()?;
    let host = host.trim_matches(|c| c == '[' || c == ']').to_string();
    if host.is_empty() {
        None
    } else {
        Some((host, port))
    }
}

fn srv_record_names(subdomain: &str, domain: &str, zone_name: &str) -> (String, String, String) {
    let zone_suffix = format!(".{zone_name}");
    let fqdn = format!("_minecraft._tcp.{subdomain}.{domain}");
    let record_name = fqdn
        .strip_suffix(&zone_suffix)
        .unwrap_or(&fqdn)
        .to_string();
    let srv_name = format!("{subdomain}.{domain}");
    let srv_name = srv_name
        .strip_suffix(&zone_suffix)
        .unwrap_or(&srv_name)
        .to_string();
    (fqdn, record_name, srv_name)
}

async fn write_srv_record(
    token: &str,
    zone_id: &str,
    zone_name: &str,
    domain: &str,
    subdomain: &str,
    target_host: &str,
    port: u16,
) -> anyhow::Result<()> {
    let (fqdn, record_name, srv_name) = srv_record_names(subdomain, domain, zone_name);
    let body = serde_json::json!({
        "type": "SRV",
        "name": record_name,
        "ttl": 60,
        "data": {
            "service": "_minecraft",
            "proto": "_tcp",
            "name": srv_name,
            "priority": 0,
            "weight": 5,
            "port": port,
            "target": target_host,
        },
    });
    let mut url = reqwest::Url::parse(&format!("{CLOUDFLARE_API}/zones/{zone_id}/dns_records"))?;
    url.query_pairs_mut()
        .append_pair("type", "SRV")
        .append_pair("name", &fqdn);
    let existing = cf_api(token, reqwest::Method::GET, url.as_str(), None).await?;
    if let Some(record) = existing.as_array().and_then(|items| items.first()) {
        let id = record["id"].as_str().unwrap_or_default();
        if !id.is_empty() {
            return cf_api(
                token,
                reqwest::Method::PUT,
                &format!("{CLOUDFLARE_API}/zones/{zone_id}/dns_records/{id}"),
                Some(body),
            )
            .await
            .map(|_| ());
        }
    }
    cf_api(
        token,
        reqwest::Method::POST,
        &format!("{CLOUDFLARE_API}/zones/{zone_id}/dns_records"),
        Some(body),
    )
    .await
    .map(|_| ())
}

async fn delete_srv_record(server: &LocalServer) {
    let Some(subdomain) = server.subdomain.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(root) = root_dir().await else {
        return;
    };
    let config = load_domain_config(&root).await;
    if let (Some(domain), Some(token), Some(zone_id), Some(zone_name)) = (
        config.domain,
        config.api_token.filter(|token| !token.is_empty()),
        config.zone_id,
        config.zone_name,
    ) {
        let _ = zone_name;
        let Ok(mut url) =
            reqwest::Url::parse(&format!("{CLOUDFLARE_API}/zones/{zone_id}/dns_records"))
        else {
            return;
        };
        let fqdn = format!("_minecraft._tcp.{subdomain}.{domain}");
        url.query_pairs_mut()
            .append_pair("type", "SRV")
            .append_pair("name", &fqdn);
        let Ok(existing) = cf_api(&token, reqwest::Method::GET, url.as_str(), None).await else {
            return;
        };
        if let Some(items) = existing.as_array() {
            for record in items {
                if let Some(id) = record["id"].as_str() {
                    let url = format!("{CLOUDFLARE_API}/zones/{zone_id}/dns_records/{id}");
                    let _ = cf_api(&token, reqwest::Method::DELETE, &url, None).await;
                }
            }
        }
        return;
    }
    let Some(secret) = server.secret.as_deref().filter(|s| !s.is_empty()) else {
        return;
    };
    let Ok(mut url) = reqwest::Url::parse(&format!("{DNS_WORKER_URL}/srv")) else {
        return;
    };
    url.query_pairs_mut()
        .append_pair("subdomain", subdomain)
        .append_pair("secret", secret);
    let _ = dns_worker_request(reqwest::Method::DELETE, url.as_str(), None).await;
}

async fn sync_srv_record(
    server: &LocalServer,
    tunnel_address: Option<&str>,
) -> (Option<String>, Option<String>) {
    let Ok(root) = root_dir().await else {
        return (None, None);
    };
    let config = load_domain_config(&root).await;
    let Some(subdomain) = server.subdomain.as_deref().filter(|s| !s.is_empty()) else {
        return (None, None);
    };
    let Some(address) = tunnel_address else {
        return (None, None);
    };
    let Some((target_host, port)) = parse_host_port(address) else {
        return (None, Some("Adresse de tunnel illisible".to_string()));
    };
    if let (Some(domain), Some(token), Some(zone_id), Some(zone_name)) = (
        config.domain.as_deref(),
        config.api_token.as_deref().filter(|token| !token.is_empty()),
        config.zone_id.as_deref(),
        config.zone_name.as_deref(),
    ) {
        return match write_srv_record(
            token,
            zone_id,
            zone_name,
            domain,
            subdomain,
            &target_host,
            port,
        )
        .await
        {
            Ok(()) => (Some(format!("{subdomain}.{domain}")), None),
            Err(error) => (None, Some(error.to_string())),
        };
    }
    let domain = config
        .domain
        .unwrap_or_else(|| DEFAULT_DOMAIN.to_string());
    if domain != DEFAULT_DOMAIN {
        return (
            None,
            Some("Jeton API Cloudflare requis pour ce domaine.".to_string()),
        );
    }
    let Some(secret) = server.secret.as_deref().filter(|s| !s.is_empty()) else {
        return (None, Some("Secret du serveur manquant".to_string()));
    };
    let payload = serde_json::json!({
        "subdomain": subdomain,
        "target": target_host,
        "port": port,
        "secret": secret,
    });
    match dns_worker_request(
        reqwest::Method::PUT,
        &format!("{DNS_WORKER_URL}/srv"),
        Some(payload),
    )
    .await
    {
        Ok(_) => (Some(format!("{subdomain}.{domain}")), None),
        Err(error) => (None, Some(error.to_string())),
    }
}

async fn root_dir() -> anyhow::Result<PathBuf> {
    let state = theseus::State::get().await?;
    let root = state.directories.config_dir.join("hosting");
    tokio::fs::create_dir_all(root.join("servers")).await?;
    Ok(root)
}

fn servers_meta_path(root: &Path) -> PathBuf {
    root.join("servers.json")
}

async fn load_servers(root: &Path) -> Vec<LocalServer> {
    let Ok(text) = tokio::fs::read_to_string(servers_meta_path(root)).await else {
        return Vec::new();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

async fn save_servers(root: &Path, servers: &[LocalServer]) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(servers)?;
    tokio::fs::write(servers_meta_path(root), text).await?;
    Ok(())
}

async fn find_server(id: &str) -> anyhow::Result<(PathBuf, LocalServer)> {
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let server = servers
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow!("Serveur introuvable"))?;
    Ok((root.join("servers").join(id), server))
}

async fn get_json(url: &str) -> anyhow::Result<Value> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let response = client
        .get(url)
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await?
        .error_for_status()?;
    let text = response.text().await?;
    Ok(serde_json::from_str::<Value>(&text)?)
}

async fn get_text(url: &str) -> anyhow::Result<String> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let response = client.get(url).send().await?.error_for_status()?;
    Ok(response.text().await?)
}

async fn install_fabric_server(
    root: &Path,
    dir: &Path,
    mc_version: &str,
    progress: &Channel<HostingCreateProgress>,
) -> anyhow::Result<()> {
    report_create_progress(progress, "download");
    let meta = get_text(FABRIC_INSTALLER_META).await?;
    let version = meta
        .split("<release>")
        .nth(1)
        .and_then(|s| s.split("</release>").next())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("2.0.1")
        .to_string();
    let installer = root.join("fabric-installer.jar");
    let url = format!(
        "https://maven.fabricmc.net/net/fabricmc/fabric-installer/{version}/fabric-installer-{version}.jar"
    );
    download_to(&url, &installer)
        .await
        .context("téléchargement de l'installeur Fabric échoué")?;
    let java_major = java_major_for(mc_version);
    let java = resolve_java_for_creation(java_major, progress).await?;
    report_create_progress(progress, "install");
    let mut command = Command::new(&java);
    command
        .arg("-jar")
        .arg(&installer)
        .arg("server")
        .arg("-mcversion")
        .arg(mc_version)
        .arg("-downloadMinecraft")
        .arg("-dir")
        .arg(dir)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let output = command
        .output()
        .await
        .context("impossible de lancer l'installeur Fabric")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("erreur inconnue");
        return Err(anyhow!("Installation Fabric échouée : {detail}"));
    }
    if !dir.join("fabric-server-launch.jar").exists() {
        return Err(anyhow!(
            "L'installation Fabric n'a pas créé fabric-server-launch.jar"
        ));
    }
    Ok(())
}

async fn download_to(url: &str, dest: &Path) -> anyhow::Result<()> {
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let response = client.get(url).send().await?.error_for_status()?;
    let bytes = response.bytes().await?;
    tokio::fs::write(dest, &bytes).await?;
    Ok(())
}

fn java_major_for(mc_version: &str) -> u32 {
    let mut parts = mc_version.split('.');
    let first = parts.next().and_then(|p| p.parse::<u32>().ok());
    match first {
        Some(1) => {
            let minor = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
            let patch = parts.next().and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
            if minor > 20 || (minor == 20 && patch >= 5) {
                21
            } else if minor >= 18 {
                17
            } else if minor == 17 {
                16
            } else {
                8
            }
        }
        Some(year) if year >= 26 => 25,
        _ => 21,
    }
}

async fn resolve_java(major: u32) -> anyhow::Result<PathBuf> {
    if let Ok(jres) = theseus::jre::find_filtered_jres(Some(major)).await
        && let Some(jre) = jres.into_iter().next()
    {
        return Ok(PathBuf::from(jre.path));
    }
    let path = theseus::jre::auto_install_java_with_loading(major, false)
        .await
        .with_context(|| format!("Installation de Java {major} échouée"))?;
    Ok(path)
}

async fn resolve_java_for_creation(
    major: u32,
    progress: &Channel<HostingCreateProgress>,
) -> anyhow::Result<PathBuf> {
    if let Ok(jres) = theseus::jre::find_filtered_jres(Some(major)).await
        && let Some(jre) = jres.into_iter().next()
    {
        return Ok(PathBuf::from(jre.path));
    }
    // Keep Java installation inside the Hosting modal's progress flow instead
    // of opening the launcher's separate global loading indicator.
    report_java_progress(progress, major);
    let path = theseus::jre::auto_install_java_with_loading(major, false)
        .await
        .with_context(|| format!("Installation de Java {major} échouée"))?;
    Ok(path)
}

async fn resolve_jar_url(software: &str, mc_version: &str) -> anyhow::Result<String> {
    match software {
        "vanilla" => {
            let manifest =
                get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").await?;
            let version_url = manifest["versions"]
                .as_array()
                .and_then(|versions| {
                    versions
                        .iter()
                        .find(|v| v["id"].as_str() == Some(mc_version))
                        .and_then(|v| v["url"].as_str())
                })
                .ok_or_else(|| anyhow!("Version Minecraft introuvable : {mc_version}"))?;
            let version_json = get_json(version_url).await?;
            version_json["downloads"]["server"]["url"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| anyhow!("Téléchargement du serveur Vanilla introuvable"))
        }
        "paper" => {
            let url = format!(
                "https://fill.papermc.io/v3/projects/paper/versions/{mc_version}/builds/latest"
            );
            let build = get_json(&url).await?;
            build["downloads"]["server:default"]["url"]
                .as_str()
                .map(|s| s.to_string())
                .ok_or_else(|| anyhow!("Aucune version Paper stable pour {mc_version}"))
        }
        "purpur" => Ok(format!(
            "https://api.purpurmc.org/v2/purpur/{mc_version}/latest/download"
        )),

        other => Err(anyhow!("Logiciel inconnu : {other}")),
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(25565)
}

fn apply_player_event(line: &str, online: &mut Vec<String>) {
    let Some(index) = line.find("]: ") else { return };
    let body = line[index + 3..].trim();
    if let Some(name) = body.strip_suffix(" joined the game") {
        let name = name.trim();
        if !name.is_empty() && !online.iter().any(|n| n == name) {
            online.push(name.to_string());
        }
    } else if let Some(name) = body
        .strip_suffix(" left the game")
        .or_else(|| body.strip_suffix(" lost connection"))
    {
        let name = name.trim();
        online.retain(|n| n != name);
    }
}

fn spawn_log_reader<R>(reader: R, logs: Arc<Mutex<Vec<String>>>, online: Arc<Mutex<Vec<String>>>)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            apply_player_event(&line, &mut *online.lock().await);
            let mut buffer = logs.lock().await;
            buffer.push(line);
            if buffer.len() > MAX_LOG_LINES {
                let extra = buffer.len() - MAX_LOG_LINES;
                buffer.drain(0..extra);
            }
        }
    });
}

fn ssh_program() -> PathBuf {
    if cfg!(windows) {
        let bundled = PathBuf::from(r"C:\Windows\System32\OpenSSH\ssh.exe");
        if bundled.exists() {
            return bundled;
        }
    }
    PathBuf::from("ssh")
}

fn strip_terminal_codes(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        if character == '\u{1b}' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    chars.next();
                    while let Some(next) = chars.next() {
                        if next == '\u{7}' {
                            break;
                        }
                        if next == '\u{1b}' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(_) => {
                    chars.next();
                }
                None => {}
            }
        } else if character != '\r' {
            out.push(character);
        }
    }
    out
}

fn parse_tunnel_address(line: &str, address: &mut Option<String>) {
    let cleaned = strip_terminal_codes(line);
    let Some(index) = cleaned.find("tcp://") else { return };
    let rest = &cleaned[index + "tcp://".len()..];
    let host: String = rest
        .chars()
        .take_while(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '.' | ':' | '_')
        })
        .collect();
    if host.contains(':') {
        *address = Some(host);
    }
}

fn tunnel_line_is_error(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_lowercase();
    lower.starts_with("ssh:")
        || lower.contains("error")
        || lower.contains("denied")
        || lower.contains("failed")
        || lower.contains("refused")
        || lower.contains("timed out")
        || lower.contains("timeout")
        || lower.contains("could not resolve")
        || lower.contains("no route")
        || lower.contains("not known")
        || lower.contains("broken pipe")
}

async fn start_tunnel(
    port: u16,
    address: Arc<Mutex<Option<String>>>,
    tunnel_error: Arc<Mutex<Option<String>>>,
) -> anyhow::Result<Child> {
    let mut command = Command::new(ssh_program());
    command
        .arg("-T")
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("RequestTTY=no")
        .arg("-o")
        .arg("StrictHostKeyChecking=no")
        .arg("-o")
        .arg(if cfg!(windows) {
            "UserKnownHostsFile=NUL"
        } else {
            "UserKnownHostsFile=/dev/null"
        })
        .arg("-o")
        .arg("ConnectTimeout=8")
        .arg("-o")
        .arg("ServerAliveInterval=30")
        .arg("-o")
        .arg("ServerAliveCountMax=3")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("LogLevel=ERROR")
        .arg("-p")
        .arg("443")
        .arg(format!("-R0:localhost:{port}"))
        .arg("tcp@a.pinggy.io")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let mut child = command.spawn().context(if cfg!(windows) {
        "impossible de lancer SSH"
    } else {
        "impossible de lancer SSH (installe le paquet openssh-client)"
    })?;

    if let Some(stdout) = child.stdout.take() {
        let address = address.clone();
        let tunnel_error = tunnel_error.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                parse_tunnel_address(&line, &mut *address.lock().await);
                if tunnel_line_is_error(&line) {
                    let mut error = tunnel_error.lock().await;
                    if error.is_none() && address.lock().await.is_none() {
                        *error = Some(line.trim().to_string());
                    }
                }
            }
        });
    }
    if let Some(stderr) = child.stderr.take() {
        let address = address.clone();
        let tunnel_error = tunnel_error.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                parse_tunnel_address(&line, &mut *address.lock().await);
                if tunnel_line_is_error(&line) {
                    let mut error = tunnel_error.lock().await;
                    if error.is_none() && address.lock().await.is_none() {
                        *error = Some(line.trim().to_string());
                    }
                }
            }
        });
    }
    Ok(child)
}

async fn wait_for_tunnel(
    address: &Arc<Mutex<Option<String>>>,
    tunnel_error: &Arc<Mutex<Option<String>>>,
    tunnel: &mut Option<Child>,
) {
    for _ in 0..30 {
        if address.lock().await.is_some() {
            return;
        }
        if tunnel_error.lock().await.is_some() {
            break;
        }
        let exited = tunnel
            .as_mut()
            .and_then(|child| child.try_wait().ok().flatten());
        if let Some(status) = exited {
            let mut error = tunnel_error.lock().await;
            if error.is_none() {
                *error = Some(match status.code() {
                    Some(code) => format!("Le tunnel SSH s'est arrêté (code {code})."),
                    None => "Le tunnel SSH s'est arrêté.".to_string(),
                });
            }
            *tunnel = None;
            break;
        }
        if tunnel.is_none() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }
    if address.lock().await.is_none() {
        if let Some(mut child) = tunnel.take() {
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
        let mut error = tunnel_error.lock().await;
        if error.is_none() {
            *error = Some(
                "Le tunnel n'a pas répondu à temps. Réessaie de démarrer le serveur."
                    .to_string(),
            );
        }
    }
}

async fn stop_entry(mut entry: RunningServer) {
    entry.stdin = None;
    let _ = entry.child.kill().await;
    let _ = entry.child.wait().await;
    if let Some(mut tunnel) = entry.tunnel {
        let _ = tunnel.kill().await;
        let _ = tunnel.wait().await;
    }
}

async fn stop_all() {
    let entries: Vec<RunningServer> = {
        let mut map = RUNNING.lock().await;
        map.drain().map(|(_, e)| e).collect()
    };
    for entry in entries {
        stop_entry(entry).await;
    }
}

async fn read_server_icon(dir: &Path) -> Option<String> {
    let path = dir.join("server-icon.png");
    let meta = tokio::fs::metadata(&path).await.ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 512 * 1024 {
        return None;
    }
    let bytes = tokio::fs::read(&path).await.ok()?;
    Some(format!("data:image/png;base64,{}", BASE64.encode(bytes)))
}

async fn view_for(dir: &Path, server: LocalServer) -> HostingServerView {
    let id = server.id.clone();
    let (dead_entry, handles) = {
        let mut map = RUNNING.lock().await;
        let dead = match map.get_mut(&id) {
            Some(entry) => matches!(entry.child.try_wait(), Ok(Some(_))),
            None => false,
        };
        let dead_entry = if dead { map.remove(&id) } else { None };
        let handles = map.get(&id).map(|entry| {
            (
                entry.address.clone(),
                entry.tunnel_error.clone(),
                entry.custom_address.clone(),
                entry.domain_error.clone(),
            )
        });
        (dead_entry, handles)
    };
    if let Some(entry) = dead_entry {
        stop_entry(entry).await;
    }
    let (running, address, tunnel_error, custom_address, domain_error) = match handles {
        Some((address, tunnel_error, custom_address, domain_error)) => (
            true,
            address.lock().await.clone(),
            tunnel_error.lock().await.clone(),
            custom_address.lock().await.clone(),
            domain_error.lock().await.clone(),
        ),
        None => (false, None, None, None, None),
    };
    let icon = read_server_icon(dir).await;
    HostingServerView {
        id: server.id,
        name: server.name,
        software: server.software,
        mc_version: server.mc_version,
        port: server.port,
        memory_mb: server.memory_mb,
        subdomain: server.subdomain,
        running,
        address,
        tunnel_error,
        custom_address,
        domain_error,
        icon,
    }
}

/// Resolves a relative path inside the server folder and blocks path traversal.
fn safe_rel_path(rel: &str) -> anyhow::Result<PathBuf> {
    let cleaned = rel.trim().replace('\\', "/");
    let mut out = PathBuf::new();
    for part in cleaned.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return Err(anyhow!("Chemin interdit"));
        }
        out.push(part);
    }
    Ok(out)
}

fn content_kind(software: &str) -> Option<&'static str> {
    match software {
        "fabric" | "forge" => Some("mods"),
        "paper" | "purpur" | "spigot" => Some("plugins"),
        _ => None,
    }
}

async fn run_forge_installer(
    root: &Path,
    dir: &Path,
    mc_version: &str,
    progress: &Channel<HostingCreateProgress>,
) -> anyhow::Result<()> {
    report_create_progress(progress, "download");
    let promotions = get_json(FORGE_PROMOTIONS).await?;
    let recommended = format!("{mc_version}-recommended");
    let latest = format!("{mc_version}-latest");
    let forge_version = promotions["promos"]
        .as_object()
        .and_then(|items| {
            items
                .get(&recommended)
                .and_then(Value::as_str)
                .or_else(|| items.get(&latest).and_then(Value::as_str))
        })
        .ok_or_else(|| anyhow!("Aucune version Forge disponible pour {mc_version}"))?;
    let version = format!("{mc_version}-{forge_version}");
    let installer = root.join(format!("forge-{version}-installer.jar"));
    let url = format!(
        "https://maven.minecraftforge.net/net/minecraftforge/forge/{version}/forge-{version}-installer.jar"
    );
    download_to(&url, &installer)
        .await
        .context("téléchargement de l'installeur Forge échoué")?;
    let java_major = java_major_for(mc_version);
    let java = resolve_java_for_creation(java_major, progress).await?;
    report_create_progress(progress, "install");
    let mut command = Command::new(java);
    command
        .arg("-jar")
        .arg(&installer)
        .arg("--installServer")
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let output = command
        .output()
        .await
        .context("impossible de lancer l'installeur Forge")?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .or_else(|| stdout.lines().rev().find(|line| !line.trim().is_empty()))
            .unwrap_or("cause inconnue");
        return Err(anyhow!("Installation Forge échouée : {detail}"));
    }
    let forge_lib = dir.join("libraries/net/minecraftforge/forge");
    if !forge_lib.exists() {
        return Err(anyhow!("Forge n'a pas créé ses fichiers de lancement"));
    }
    Ok(())
}

async fn install_spigot_server(
    root: &Path,
    dir: &Path,
    mc_version: &str,
    progress: &Channel<HostingCreateProgress>,
) -> anyhow::Result<()> {
    let git = find_git_executable().ok_or_else(|| {
        if cfg!(windows) {
            anyhow!("Spigot BuildTools requiert Git for Windows")
        } else {
            anyhow!("Spigot BuildTools requiert Git (installe-le avec ton gestionnaire de paquets)")
        }
    })?;
    let git_dir = git
        .parent()
        .ok_or_else(|| anyhow!("Dossier Git introuvable"))?;
    let inherited_path = std::env::var_os("PATH").unwrap_or_default();
    let build_path = std::env::join_paths(
        std::iter::once(git_dir.to_path_buf()).chain(std::env::split_paths(&inherited_path)),
    )?;
    let build_tools = root.join("BuildTools.jar");
    report_create_progress(progress, "download");
    if !build_tools.exists() {
        download_to(SPIGOT_BUILDTOOLS, &build_tools)
            .await
            .context("téléchargement de Spigot BuildTools échoué")?;
    }
    let java = resolve_java_for_creation(21, progress).await?;
    report_create_progress(progress, "build");
    let mut command = Command::new(java);
    command
        .arg("-jar")
        .arg(&build_tools)
        .arg("--rev")
        .arg(mc_version)
        .arg("--compile")
        .arg("SPIGOT")
        .env("PATH", build_path)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let status = command
        .output()
        .await
        .context("impossible de lancer Spigot BuildTools")?;
    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        let stdout = String::from_utf8_lossy(&status.stdout);
        let detail = stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .or_else(|| stdout.lines().rev().find(|line| !line.trim().is_empty()))
            .unwrap_or("cause inconnue");
        return Err(anyhow!("Construction Spigot échouée : {detail}"));
    }
    let built_jar = dir.join(format!("spigot-{mc_version}.jar"));
    if !built_jar.exists() {
        return Err(anyhow!("BuildTools n'a pas créé le serveur Spigot attendu"));
    }
    tokio::fs::rename(built_jar, dir.join("server.jar")).await?;
    Ok(())
}

fn find_git_executable() -> Option<PathBuf> {
    let executable = if cfg!(windows) { "git.exe" } else { "git" };
    if let Some(path) = std::env::var_os("PATH") {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(executable);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if cfg!(windows) {
        for variable in ["ProgramFiles", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(variable) {
                let base = PathBuf::from(base);
                let candidate = if variable == "LOCALAPPDATA" {
                    base.join("Programs/Git/cmd").join(executable)
                } else {
                    base.join("Git/cmd").join(executable)
                };
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    None
}

async fn forge_launch_args(dir: &Path) -> anyhow::Result<Vec<String>> {
    let forge_root = dir.join("libraries/net/minecraftforge/forge");
    let mut entries = tokio::fs::read_dir(&forge_root).await?;
    while let Some(entry) = entries.next_entry().await? {
        // Forge's server installer can emit unix_args.txt on all platforms;
        // some releases also include win_args.txt. Prefer the argument file
        // that matches the current platform when present.
        let version_dir = entry.path();
        let args_names: [&str; 2] = if cfg!(windows) {
            ["win_args.txt", "unix_args.txt"]
        } else {
            ["unix_args.txt", "win_args.txt"]
        };
        let args_file = args_names
            .into_iter()
            .map(|name| version_dir.join(name))
            .find(|path| path.is_file());
        if let Some(args_file) = args_file {
            let relative = args_file.strip_prefix(dir)?;
            if !dir.join("user_jvm_args.txt").exists() {
                tokio::fs::write(dir.join("user_jvm_args.txt"), "\n").await?;
            }
            return Ok(vec![
                "@user_jvm_args.txt".to_string(),
                format!("@{}", relative.to_string_lossy().replace('\\', "/")),
                "nogui".to_string(),
            ]);
        }
    }

    let mut files = tokio::fs::read_dir(dir).await?;
    while let Some(entry) = files.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().await?.is_file()
            && name.starts_with("forge-")
            && name.ends_with(".jar")
        {
            return Ok(vec!["-jar".into(), name, "nogui".into()]);
        }
    }
    Err(anyhow!("Fichiers de lancement Forge introuvables"))
}

async fn read_player_list(path: &Path) -> Vec<PlayerEntry> {
    let Ok(text) = tokio::fs::read_to_string(path).await else {
        return Vec::new();
    };
    let Ok(list) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(items) = list.as_array() {
        for item in items {
            let name = item["name"].as_str().or_else(|| item["displayName"].as_str());
            let Some(name) = name else { continue };
            let uuid = item["uuid"]
                .as_str()
                .or_else(|| item["id"].as_str())
                .map(|s| s.to_string());
            out.push(PlayerEntry {
                name: name.to_string(),
                uuid,
            });
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

#[tauri::command]
pub async fn hosting_get_domain() -> Result<HostingDomainView> {
    let root = root_dir().await?;
    let config = load_domain_config(&root).await;
    Ok(HostingDomainView {
        domain: Some(
            config
                .domain
                .unwrap_or_else(|| DEFAULT_DOMAIN.to_string()),
        ),
        token_set: config
            .api_token
            .as_deref()
            .is_some_and(|token| !token.is_empty()),
    })
}

#[tauri::command]
pub async fn hosting_set_domain(
    domain: String,
    api_token: Option<String>,
) -> Result<HostingDomainView> {
    let result: anyhow::Result<HostingDomainView> = async {
        let root = root_dir().await?;
        if domain.trim().is_empty() {
            let config = DomainConfig::default();
            save_domain_config(&root, &config).await?;
            return Ok(HostingDomainView {
                domain: None,
                token_set: false,
            });
        }
        let domain = normalize_domain(&domain)?;
        let existing = load_domain_config(&root).await;
        let token = api_token
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .or_else(|| existing.api_token.filter(|value| !value.is_empty()));
        let config = match token {
            Some(token) => {
                let (zone_id, zone_name) = resolve_zone(&token, &domain).await?;
                DomainConfig {
                    domain: Some(domain),
                    api_token: Some(token),
                    zone_id: Some(zone_id),
                    zone_name: Some(zone_name),
                }
            }
            None if domain == DEFAULT_DOMAIN => DomainConfig {
                domain: Some(domain),
                ..DomainConfig::default()
            },
            None => return Err(anyhow!("Jeton API Cloudflare manquant").into()),
        };
        let token_set = config.api_token.is_some();
        save_domain_config(&root, &config).await?;
        Ok(HostingDomainView {
            domain: config.domain,
            token_set,
        })
    }
    .await;
    result.map_err(Into::into)
}

#[tauri::command]
pub async fn hosting_list() -> Result<Vec<HostingServerView>> {
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let mut views = Vec::with_capacity(servers.len());
    for server in servers {
        let dir = root.join("servers").join(&server.id);
        views.push(view_for(&dir, server).await);
    }
    Ok(views)
}

#[tauri::command]
pub async fn hosting_versions(software: String) -> Result<Vec<String>> {
    let result: anyhow::Result<Vec<String>> = async {
        let versions: Vec<String> = match software.as_str() {
            "vanilla" => {
                let manifest =
                    get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json").await?;
                manifest["versions"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter(|v| v["type"].as_str() == Some("release"))
                            .filter_map(|v| v["id"].as_str().map(|s| s.to_string()))
                            .take(50)
                            .collect()
                    })
                    .unwrap_or_default()
            }
            "paper" => {
                let project = get_json("https://fill.papermc.io/v3/projects/paper").await?;
                let mut out = Vec::new();
                if let Some(groups) = project["versions"].as_object() {
                    for list in groups.values() {
                        if let Some(items) = list.as_array() {
                            for item in items {
                                if let Some(version) = item.as_str()
                                    && !version.contains("-pre")
                                    && !version.contains("-rc")
                                {
                                    out.push(version.to_string());
                                }
                            }
                        }
                    }
                }
                out.truncate(60);
                out
            }
            "purpur" => {
                let project = get_json("https://api.purpurmc.org/v2/purpur").await?;
                let mut out: Vec<String> = project["versions"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter_map(|v| v.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                out.reverse();
                out.truncate(60);
                out
            }
            "forge" => {
                let manifest =
                    get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
                        .await?;
                let promotions = get_json(FORGE_PROMOTIONS).await?;
                let promoted: Vec<String> = promotions["promos"]
                    .as_object()
                    .map(|items| {
                        items
                            .keys()
                            .filter_map(|key| {
                                key.strip_suffix("-recommended")
                                    .or_else(|| key.strip_suffix("-latest"))
                            })
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                manifest["versions"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter(|item| item["type"].as_str() == Some("release"))
                            .filter_map(|item| item["id"].as_str())
                            .filter(|version| {
                                promoted.iter().any(|supported| supported.as_str() == *version)
                            })
                            .take(50)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default()
            }
            "spigot" => {
                let manifest =
                    get_json("https://piston-meta.mojang.com/mc/game/version_manifest_v2.json")
                        .await?;
                manifest["versions"]
                    .as_array()
                    .map(|list| {
                        list.iter()
                            .filter(|item| item["type"].as_str() == Some("release"))
                            .filter_map(|item| item["id"].as_str().map(str::to_string))
                            .take(25)
                            .collect()
                    })
                    .unwrap_or_default()
            }
            "fabric" => {
                let list = get_json("https://meta.fabricmc.net/v2/versions/game").await?;
                list.as_array()
                    .map(|items| {
                        items
                            .iter()
                            .filter(|v| v["stable"].as_bool() == Some(true))
                            .filter_map(|v| v["version"].as_str().map(|s| s.to_string()))
                            .take(50)
                            .collect()
                    })
                    .unwrap_or_default()
            }
            other => return Err(anyhow!("Logiciel inconnu : {other}")),
        };
        Ok(versions)
    }
    .await;
    result
        .with_context(|| {
            format!("Impossible de récupérer les versions disponibles pour {software}")
        })
        .map_err(Into::into)
}

#[tauri::command]
pub async fn hosting_create(
    name: String,
    software: String,
    mc_version: String,
    on_progress: Channel<HostingCreateProgress>,
) -> Result<HostingServerView> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(anyhow!("Le nom du serveur est vide").into());
    }
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = root.join("servers").join(&id);
    tokio::fs::create_dir_all(&dir).await?;
    let subdomain = Some(unique_subdomain(
        &slugify_subdomain(&name),
        &servers,
        None,
    ));
    report_create_progress(&on_progress, "preparing");

    let result: anyhow::Result<LocalServer> = async {
        match software.as_str() {
            "fabric" => {
                install_fabric_server(&root, &dir, &mc_version, &on_progress).await?
            }
            "forge" => run_forge_installer(&root, &dir, &mc_version, &on_progress).await?,
            "spigot" => {
                install_spigot_server(&root, &dir, &mc_version, &on_progress).await?
            }
            _ => {
                report_create_progress(&on_progress, "download");
                let jar_url = resolve_jar_url(&software, &mc_version).await?;
                download_to(&jar_url, &dir.join("server.jar"))
                    .await
                    .context("téléchargement du serveur échoué")?;
            }
        }
        report_create_progress(&on_progress, "finalize");
        tokio::fs::write(dir.join("eula.txt"), "eula=true\n").await?;
        let port = free_port();
        let properties = format!(
            "server-port={port}\nonline-mode=false\nmotd=Ballant - {name}\nlevel-name=world\nmax-players=20\n"
        );
        tokio::fs::write(dir.join("server.properties"), properties).await?;
        Ok(LocalServer {
            id: id.clone(),
            name: name.clone(),
            software: software.clone(),
            mc_version: mc_version.clone(),
            port,
            memory_mb: default_memory_mb(),
            subdomain: subdomain.clone(),
            secret: Some(generate_secret()),
        })
    }
    .await;

    let server = match result {
        Ok(server) => server,
        Err(error) => {
            let _ = tokio::fs::remove_dir_all(&dir).await;
            return Err(error.into());
        }
    };

    servers.push(server.clone());
    save_servers(&root, &servers).await?;

    Ok(view_for(&dir, server).await)
}

#[tauri::command]
pub async fn hosting_start(id: String) -> Result<HostingServerView> {
    let (dir, mut server) = find_server(&id).await?;
    ensure_server_identity(&mut server).await?;

    let dead_entry = {
        let mut map = RUNNING.lock().await;
        let dead = map
            .get_mut(&id)
            .map(|entry| matches!(entry.child.try_wait(), Ok(Some(_))));
        match dead {
            Some(true) => map.remove(&id),
            Some(false) => {
                drop(map);
                return Ok(view_for(&dir, server).await);
            }
            None => None,
        }
    };
    if let Some(entry) = dead_entry {
        stop_entry(entry).await;
    }

    let java = resolve_java(java_major_for(&server.mc_version)).await?;

    let logs: Arc<Mutex<Vec<String>>> = {
        let mut all = LOGS.lock().await;
        let entry = all
            .entry(id.clone())
            .or_insert_with(|| Arc::new(Mutex::new(Vec::new())));
        entry.lock().await.clear();
        entry.clone()
    };

    let mut command = Command::new(&java);
    command.arg(format!("-Xmx{}M", server.memory_mb.max(256)));
    if server.software == "forge" {
        for arg in forge_launch_args(&dir).await? {
            command.arg(arg);
        }
    } else {
        let jar_name = if server.software == "fabric" {
            "fabric-server-launch.jar"
        } else {
            "server.jar"
        };
        command.arg("-jar").arg(jar_name).arg("nogui");
    }
    command
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let mut child = command.spawn().context("impossible de lancer Java")?;
    let stdin = child.stdin.take().map(|s| Arc::new(Mutex::new(s)));
    let online: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    if let Some(stdout) = child.stdout.take() {
        spawn_log_reader(stdout, logs.clone(), online.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_reader(stderr, logs.clone(), online.clone());
    }

    let address = Arc::new(Mutex::new(None::<String>));
    let tunnel_error = Arc::new(Mutex::new(None::<String>));
    let mut tunnel = match start_tunnel(server.port, address.clone(), tunnel_error.clone()).await {
        Ok(tunnel) => Some(tunnel),
        Err(error) => {
            *tunnel_error.lock().await = Some(error.to_string());
            None
        }
    };
    wait_for_tunnel(&address, &tunnel_error, &mut tunnel).await;
    let (custom_address, domain_error) =
        sync_srv_record(&server, address.lock().await.as_deref()).await;

    RUNNING.lock().await.insert(
        id.clone(),
        RunningServer {
            child,
            stdin,
            online,
            tunnel,
            address: address.clone(),
            tunnel_error: tunnel_error.clone(),
            custom_address: Arc::new(Mutex::new(custom_address)),
            domain_error: Arc::new(Mutex::new(domain_error)),
        },
    );

    Ok(view_for(&dir, server).await)
}

#[tauri::command]
pub async fn hosting_retry_tunnel(id: String) -> Result<HostingServerView> {
    let (dir, mut server) = find_server(&id).await?;
    ensure_server_identity(&mut server).await?;
    let (address, tunnel_error, old_tunnel) = {
        let mut map = RUNNING.lock().await;
        let Some(entry) = map.get_mut(&id) else {
            return Err(anyhow!("Le serveur n'est pas démarré").into());
        };
        let old = entry.tunnel.take();
        *entry.address.lock().await = None;
        *entry.tunnel_error.lock().await = None;
        (entry.address.clone(), entry.tunnel_error.clone(), old)
    };
    if let Some(mut child) = old_tunnel {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    let mut tunnel = match start_tunnel(server.port, address.clone(), tunnel_error.clone()).await {
        Ok(tunnel) => Some(tunnel),
        Err(error) => {
            *tunnel_error.lock().await = Some(error.to_string());
            None
        }
    };
    wait_for_tunnel(&address, &tunnel_error, &mut tunnel).await;
    let (custom_address, domain_error) =
        sync_srv_record(&server, address.lock().await.as_deref()).await;
    {
        let mut map = RUNNING.lock().await;
        if let Some(entry) = map.get_mut(&id) {
            entry.tunnel = tunnel.take();
            entry.custom_address = Arc::new(Mutex::new(custom_address));
            entry.domain_error = Arc::new(Mutex::new(domain_error));
        }
    }
    if let Some(mut child) = tunnel {
        let _ = child.kill().await;
        let _ = child.wait().await;
    }
    Ok(view_for(&dir, server).await)
}

#[tauri::command]
pub async fn hosting_stop(id: String) -> Result<HostingServerView> {
    let (dir, server) = find_server(&id).await?;
    let entry = RUNNING.lock().await.remove(&id);
    if let Some(entry) = entry {
        stop_entry(entry).await;
    }
    delete_srv_record(&server).await;
    Ok(view_for(&dir, server).await)
}

#[tauri::command]
pub async fn hosting_status(id: String) -> Result<HostingServerView> {
    let (dir, server) = find_server(&id).await?;
    Ok(view_for(&dir, server).await)
}

#[tauri::command]
pub async fn hosting_update_settings(
    id: String,
    memory_mb: u32,
    subdomain: Option<String>,
) -> Result<HostingServerView> {
    if !(512..=262_144).contains(&memory_mb) {
        return Err(anyhow!("RAM invalide : choisis entre 512 Mo et 256 Go").into());
    }
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    let index = servers
        .iter()
        .position(|s| s.id == id)
        .ok_or_else(|| anyhow!("Serveur introuvable"))?;
    let previous = servers[index].clone();
    let next_subdomain = match subdomain {
        Some(value) if value.trim().is_empty() => None,
        Some(value) => {
            let normalized = normalize_subdomain(&value)?;
            Some(unique_subdomain(&normalized, &servers, Some(&id)))
        }
        None => previous.subdomain.clone(),
    };
    servers[index].memory_mb = memory_mb;
    servers[index].subdomain = next_subdomain;
    if servers[index].secret.is_none() {
        servers[index].secret = Some(generate_secret());
    }
    let updated = servers[index].clone();
    save_servers(&root, &servers).await?;
    if previous.subdomain != updated.subdomain {
        let address_arc = {
            let map = RUNNING.lock().await;
            map.get(&id).map(|entry| entry.address.clone())
        };
        let address = match address_arc {
            Some(arc) => arc.lock().await.clone(),
            None => None,
        };
        delete_srv_record(&previous).await;
        if address.is_some() {
            let (custom_address, domain_error) =
                sync_srv_record(&updated, address.as_deref()).await;
            let mut map = RUNNING.lock().await;
            if let Some(entry) = map.get_mut(&id) {
                entry.custom_address = Arc::new(Mutex::new(custom_address));
                entry.domain_error = Arc::new(Mutex::new(domain_error));
            }
        }
    }
    let dir = root.join("servers").join(&id);
    Ok(view_for(&dir, updated).await)
}

#[tauri::command]
pub async fn hosting_set_icon(
    id: String,
    source_path: Option<String>,
) -> Result<HostingServerView> {
    let (dir, server) = find_server(&id).await?;
    let target = dir.join("server-icon.png");
    match source_path {
        Some(source_path) => {
            let source = PathBuf::from(source_path);
            let meta = tokio::fs::metadata(&source)
                .await
                .context("Image introuvable")?;
            if !meta.is_file() {
                return Err(anyhow!("Image introuvable").into());
            }
            if meta.len() > 10 * 1024 * 1024 {
                return Err(anyhow!("Image trop lourde (10 Mo maximum)").into());
            }
            let bytes = tokio::fs::read(&source)
                .await
                .context("Lecture de l'image échouée")?;
            let image = image::load_from_memory(&bytes).context("Image invalide")?;
            let resized = image.resize_to_fill(64, 64, image::imageops::FilterType::Lanczos3);
            resized
                .save_with_format(&target, image::ImageFormat::Png)
                .context("Enregistrement de l'icône échoué")?;
        }
        None => match tokio::fs::remove_file(&target).await {
            Ok(()) => {}
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => return Err(err.into()),
        },
    }
    Ok(view_for(&dir, server).await)
}

fn clear_readonly_recursive(path: &Path) {
    let Ok(meta) = std::fs::metadata(path) else {
        return;
    };
    if meta.permissions().readonly() {
        let mut permissions = meta.permissions();
        permissions.set_readonly(false);
        let _ = std::fs::set_permissions(path, permissions);
    }
    if meta.is_dir()
        && let Ok(entries) = std::fs::read_dir(path)
    {
        for entry in entries.flatten() {
            clear_readonly_recursive(&entry.path());
        }
    }
}

fn force_remove_dir_all(path: &Path) -> std::io::Result<()> {
    if !path.exists() {
        return Ok(());
    }
    clear_readonly_recursive(path);
    std::fs::remove_dir_all(path)
}

async fn remove_server_dir(dir: &Path) -> anyhow::Result<()> {
    if !dir.exists() {
        return Ok(());
    }
    let mut last_error: Option<String> = None;
    for attempt in 0..6u64 {
        let target = dir.to_path_buf();
        match tokio::task::spawn_blocking(move || force_remove_dir_all(&target)).await {
            Ok(Ok(())) => return Ok(()),
            Ok(Err(error)) => last_error = Some(error.to_string()),
            Err(error) => {
                return Err(anyhow!("Impossible de supprimer les fichiers du serveur : {error}"));
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(250 * (attempt + 1))).await;
    }
    Err(anyhow!(
        "Impossible de supprimer les fichiers du serveur : {}",
        last_error.unwrap_or_else(|| "cause inconnue".to_string())
    ))
}

#[tauri::command]
pub async fn hosting_delete(id: String) -> Result<()> {
    let (dir, server) = find_server(&id).await?;
    let entry = RUNNING.lock().await.remove(&id);
    if let Some(entry) = entry {
        stop_entry(entry).await;
    }
    delete_srv_record(&server).await;
    remove_server_dir(&dir).await?;
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    servers.retain(|s| s.id != id);
    save_servers(&root, &servers)
        .await
        .context("Impossible de mettre à jour la liste des serveurs")?;
    LOGS.lock().await.remove(&id);
    Ok(())
}

#[tauri::command]
pub async fn hosting_logs(id: String) -> Result<Vec<String>> {
    let arc = LOGS.lock().await.get(&id).cloned();
    let Some(arc) = arc else {
        return Ok(Vec::new());
    };
    let lines = arc.lock().await.clone();
    Ok(lines)
}

#[tauri::command]
pub async fn hosting_command(id: String, command: String) -> Result<()> {
    let command = command.trim();
    if command.is_empty() {
        return Ok(());
    }
    let stdin = {
        let map = RUNNING.lock().await;
        let Some(entry) = map.get(&id) else {
            return Err(anyhow!("Le serveur n'est pas démarré").into());
        };
        let Some(stdin) = entry.stdin.as_ref() else {
            return Err(anyhow!("La console du serveur n'est pas disponible").into());
        };
        stdin.clone()
    };
    let mut stdin = stdin.lock().await;
    stdin
        .write_all(format!("{command}\n").as_bytes())
        .await
        .context("impossible d'envoyer la commande")?;
    stdin.flush().await?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_players(id: String) -> Result<PlayersView> {
    let (dir, _) = find_server(&id).await?;
    let online_arc = {
        let map = RUNNING.lock().await;
        map.get(&id).map(|entry| entry.online.clone())
    };
    let online: Vec<String> = match online_arc {
        Some(arc) => arc.lock().await.clone(),
        None => Vec::new(),
    };

    Ok(PlayersView {
        online,
        ops: read_player_list(&dir.join("ops.json")).await,
        whitelist: read_player_list(&dir.join("whitelist.json")).await,
        banned: read_player_list(&dir.join("banned-players.json")).await,
    })
}

#[tauri::command]
pub async fn hosting_files(id: String, path: String) -> Result<Vec<FileEntry>> {
    let (dir, _) = find_server(&id).await?;
    let target = if path.trim().is_empty() {
        dir
    } else {
        dir.join(safe_rel_path(&path)?)
    };
    let mut entries = Vec::new();
    let mut reader = tokio::fs::read_dir(&target)
        .await
        .context("dossier introuvable")?;
    while let Some(entry) = reader.next_entry().await? {
        let name = entry.file_name().to_string_lossy().to_string();
        let meta = entry.metadata().await?;
        entries.push(FileEntry {
            name,
            is_dir: meta.is_dir(),
            size: meta.len(),
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

#[tauri::command]
pub async fn hosting_read_file(id: String, path: String) -> Result<String> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let target = dir.join(rel);
    let meta = tokio::fs::metadata(&target)
        .await
        .context("fichier introuvable")?;
    if meta.len() > MAX_EDIT_FILE_SIZE {
        return Err(anyhow!("Fichier trop grand pour l'éditeur").into());
    }
    let bytes = tokio::fs::read(&target).await?;
    String::from_utf8(bytes).map_err(|_| anyhow!("Fichier binaire non modifiable").into())
}

#[tauri::command]
pub async fn hosting_write_file(id: String, path: String, content: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let target = dir.join(rel);
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(target, content).await?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_create_file(id: String, path: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let target = dir.join(rel);
    if target.exists() {
        return Err(anyhow!("Ce fichier existe déjà").into());
    }
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::write(target, "").await?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_create_dir(id: String, path: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let target = dir.join(rel);
    if target.exists() {
        return Err(anyhow!("Ce dossier existe déjà").into());
    }
    tokio::fs::create_dir_all(target).await?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_rename_path(id: String, from: String, to: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel_from = safe_rel_path(&from)?;
    let rel_to = safe_rel_path(&to)?;
    if rel_from.as_os_str().is_empty() || rel_to.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let source = dir.join(rel_from);
    let target = dir.join(rel_to);
    if !source.exists() {
        return Err(anyhow!("Élément introuvable").into());
    }
    if target.exists() {
        return Err(anyhow!("Un élément avec ce nom existe déjà").into());
    }
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::rename(&source, &target)
        .await
        .context("renommage échoué")?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_upload_file(
    id: String,
    path: String,
    source_path: String,
) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let source = PathBuf::from(source_path);
    let meta = tokio::fs::metadata(&source)
        .await
        .context("fichier introuvable")?;
    if !meta.is_file() {
        return Err(anyhow!("Fichier invalide").into());
    }
    let target = dir.join(rel);
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::copy(&source, &target)
        .await
        .context("envoi du fichier échoué")?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_delete_path(id: String, path: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let rel = safe_rel_path(&path)?;
    if rel.as_os_str().is_empty() {
        return Err(anyhow!("Chemin invalide").into());
    }
    let target = dir.join(rel);
    let meta = tokio::fs::metadata(&target).await?;
    if meta.is_dir() {
        tokio::fs::remove_dir_all(&target).await?;
    } else {
        tokio::fs::remove_file(&target).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn hosting_content(id: String) -> Result<ContentView> {
    let (dir, server) = find_server(&id).await?;
    let kind = content_kind(&server.software).map(|s| s.to_string());
    let Some(kind_ref) = kind.as_deref() else {
        return Ok(ContentView {
            kind: None,
            dir: None,
            files: Vec::new(),
        });
    };
    let content_dir = dir.join(kind_ref);
    let mut files = Vec::new();
    if let Ok(mut reader) = tokio::fs::read_dir(&content_dir).await {
        while let Some(entry) = reader.next_entry().await? {
            let name = entry.file_name().to_string_lossy().to_string();
            let meta = entry.metadata().await?;
            if meta.is_file() && name.to_lowercase().ends_with(".jar") {
                files.push(FileEntry {
                    name,
                    is_dir: false,
                    size: meta.len(),
                });
            }
        }
    }
    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(ContentView {
        kind: Some(kind_ref.to_string()),
        dir: Some(kind_ref.to_string()),
        files,
    })
}

#[tauri::command]
pub async fn hosting_add_content(id: String, source_path: String) -> Result<()> {
    let (dir, server) = find_server(&id).await?;
    let Some(kind) = content_kind(&server.software) else {
        return Err(anyhow!("Ce logiciel n'accepte pas de mods ni de plugins").into());
    };
    let source = PathBuf::from(&source_path);
    let Some(file_name) = source.file_name().map(|n| n.to_string_lossy().to_string()) else {
        return Err(anyhow!("Fichier invalide").into());
    };
    if !file_name.to_lowercase().ends_with(".jar") {
        return Err(anyhow!("Choisis un fichier .jar").into());
    }
    let content_dir = dir.join(kind);
    tokio::fs::create_dir_all(&content_dir).await?;
    tokio::fs::copy(&source, content_dir.join(&file_name))
        .await
        .context("copie du fichier échouée")?;
    Ok(())
}

#[tauri::command]
pub async fn hosting_search_projects(
    id: String,
    query: String,
    sort: Option<String>,
    offset: Option<u32>,
) -> Result<ModrinthSearchResults> {
    let (_, server) = find_server(&id).await?;
    let (project_type, loaders): (&str, &[&str]) = match server.software.as_str() {
        "fabric" => ("mod", &["fabric"]),
        "forge" => ("mod", &["forge"]),
        "paper" => ("plugin", &["paper"]),
        "purpur" => ("plugin", &["purpur", "paper"]),
        "spigot" => ("plugin", &["spigot", "bukkit"]),
        _ => return Err(anyhow!("Ce logiciel n'accepte pas de mods ni de plugins").into()),
    };
    let loader_facets: Vec<String> = loaders
        .iter()
        .map(|loader| format!("categories:{loader}"))
        .collect();
    let facets = serde_json::json!([
        [format!("project_type:{project_type}")],
        [format!("versions:{}", server.mc_version)],
        loader_facets
    ])
    .to_string();
    let string_list = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut url = reqwest::Url::parse("https://api.modrinth.com/v2/search")?;
    let trimmed = query.trim();
    let index = match sort.as_deref() {
        Some("downloads") => "downloads",
        _ => "relevance",
    };
    url.query_pairs_mut()
        .append_pair("query", trimmed)
        .append_pair("limit", "20")
        .append_pair("offset", &offset.unwrap_or(0).to_string())
        .append_pair("index", index)
        .append_pair("facets", &facets);
    let response = get_json(url.as_str())
        .await
        .context("recherche Modrinth échouée")?;
    let hits = response["hits"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let results: Vec<ModrinthSearchHit> = hits
        .into_iter()
        .filter_map(|hit| {
            let project_id = hit["project_id"].as_str()?.to_string();
            Some(ModrinthSearchHit {
                project_id,
                slug: hit["slug"].as_str().map(str::to_string),
                title: hit["title"].as_str().unwrap_or_default().to_string(),
                description: hit["description"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
                icon_url: hit["icon_url"].as_str().map(str::to_string),
                downloads: hit["downloads"].as_u64().unwrap_or(0),
                followers: hit["follows"].as_u64().unwrap_or(0),
                author: hit["author"].as_str().map(str::to_string),
                categories: string_list(&hit["categories"]),
                display_categories: string_list(&hit["display_categories"]),
                environment: string_list(&hit["environment"]),
                date_created: hit["date_created"].as_str().map(str::to_string),
                date_modified: hit["date_modified"].as_str().map(str::to_string),
                color: hit["color"].as_u64().and_then(|color| u32::try_from(color).ok()),
            })
        })
        .collect();
    let total_hits = response["total_hits"]
        .as_u64()
        .unwrap_or(results.len() as u64);
    Ok(ModrinthSearchResults {
        hits: results,
        total_hits,
    })
}

#[tauri::command]
pub async fn hosting_install_project(
    id: String,
    project_id: String,
    content_type: String,
) -> Result<()> {
    if project_id.is_empty()
        || !project_id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-' || character == '_')
    {
        return Err(anyhow!("Identifiant de projet Modrinth invalide").into());
    }
    let (dir, server) = find_server(&id).await?;
    let compatible = match content_type.as_str() {
        "mod" => matches!(server.software.as_str(), "fabric" | "forge"),
        "plugin" => matches!(server.software.as_str(), "paper" | "purpur" | "spigot"),
        _ => false,
    };
    if !compatible {
        return Err(anyhow!("Type de contenu incompatible avec ce serveur").into());
    }
    let kind = content_kind(&server.software)
        .ok_or_else(|| anyhow!("Ce logiciel n'accepte pas de mods ni de plugins"))?;
    let loaders: &[&str] = match server.software.as_str() {
        "fabric" => &["fabric"],
        "forge" => &["forge"],
        "paper" => &["paper"],
        "purpur" => &["purpur", "paper"],
        "spigot" => &["spigot", "bukkit"],
        _ => return Err(anyhow!("Logiciel de serveur incompatible").into()),
    };
    let loaders = serde_json::to_string(loaders)?;
    let game_versions = serde_json::to_string(&[server.mc_version])?;
    let url = reqwest::Url::parse(&format!(
        "https://api.modrinth.com/v2/project/{}/version",
        project_id
    ))?;
    let mut url = url;
    url.query_pairs_mut()
        .append_pair("loaders", &loaders)
        .append_pair("game_versions", &game_versions);
    let versions = get_json(url.as_str()).await?;
    let version = versions
        .as_array()
        .and_then(|items| items.first())
        .ok_or_else(|| anyhow!("Aucune version compatible avec ce serveur"))?;
    let file = version["files"]
        .as_array()
        .and_then(|files| {
            files
                .iter()
                .find(|f| {
                    f["primary"].as_bool() == Some(true)
                        && f["filename"]
                            .as_str()
                            .is_some_and(|name| name.to_lowercase().ends_with(".jar"))
                })
                .or_else(|| {
                    files.iter().find(|f| {
                        f["filename"]
                            .as_str()
                            .is_some_and(|name| name.to_lowercase().ends_with(".jar"))
                    })
                })
        })
        .ok_or_else(|| anyhow!("Cette version ne contient aucun fichier"))?;
    let file_name = file["filename"]
        .as_str()
        .filter(|name| name.to_lowercase().ends_with(".jar"))
        .ok_or_else(|| anyhow!("Cette version ne contient pas de fichier .jar"))?;
    let download_url = file["url"]
        .as_str()
        .ok_or_else(|| anyhow!("URL de téléchargement absente"))?;
    let download_url = reqwest::Url::parse(download_url)?;
    let download_host = download_url.host_str().unwrap_or_default();
    if download_url.scheme() != "https"
        || !(download_host == "modrinth.com" || download_host.ends_with(".modrinth.com"))
    {
        return Err(anyhow!("URL de téléchargement non sécurisée").into());
    }
    if Path::new(file_name)
        .file_name()
        .and_then(|name| name.to_str())
        != Some(file_name)
    {
        return Err(anyhow!("Nom de fichier Modrinth invalide").into());
    }
    let target_dir = dir.join(kind);
    tokio::fs::create_dir_all(&target_dir).await?;
    download_to(download_url.as_str(), &target_dir.join(file_name)).await?;
    Ok(())
}
