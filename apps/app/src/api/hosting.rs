use crate::api::Result;
use anyhow::{anyhow, Context};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, LazyLock};
use tauri::plugin::TauriPlugin;
use tauri_plugin_http::reqwest;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::Mutex;

const USER_AGENT: &str = "Ballant/1.0.0 (https://github.com/tear360/ballant)";
const BORE_URL: &str =
    "https://github.com/ekzhang/bore/releases/download/v0.6.0/bore-v0.6.0-x86_64-pc-windows-msvc.zip";
const MAX_LOG_LINES: usize = 500;
const FABRIC_INSTALLER_META: &str =
    "https://maven.fabricmc.net/net/fabricmc/fabric-installer/maven-metadata.xml";
const MAX_EDIT_FILE_SIZE: u64 = 1_000_000;

pub fn init<R: tauri::Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("hosting")
        .invoke_handler(tauri::generate_handler![
            hosting_list,
            hosting_versions,
            hosting_create,
            hosting_delete,
            hosting_start,
            hosting_stop,
            hosting_status,
            hosting_logs,
            hosting_command,
            hosting_players,
            hosting_files,
            hosting_read_file,
            hosting_write_file,
            hosting_delete_path,
            hosting_content,
            hosting_add_content,
        ])
        .on_event(|_app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                tauri::async_runtime::block_on(stop_all());
            }
        })
        .build()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalServer {
    pub id: String,
    pub name: String,
    pub software: String,
    pub mc_version: String,
    pub port: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct HostingServerView {
    pub id: String,
    pub name: String,
    pub software: String,
    pub mc_version: String,
    pub port: u16,
    pub running: bool,
    pub address: Option<String>,
    pub tunnel_error: Option<String>,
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

struct RunningServer {
    child: Child,
    stdin: Option<Arc<Mutex<ChildStdin>>>,
    online: Arc<Mutex<Vec<String>>>,
    tunnel: Option<Child>,
    address: Arc<Mutex<Option<String>>>,
    tunnel_error: Arc<Mutex<Option<String>>>,
}

static RUNNING: LazyLock<Mutex<HashMap<String, RunningServer>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static LOGS: LazyLock<Mutex<HashMap<String, Arc<Mutex<Vec<String>>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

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

async fn install_fabric_server(root: &Path, dir: &Path, mc_version: &str) -> anyhow::Result<()> {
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
    let java = resolve_java(java_major_for(mc_version)).await?;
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
    let path = theseus::jre::auto_install_java(major).await?;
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

async fn ensure_bore(root: &Path) -> anyhow::Result<PathBuf> {
    let path = root.join("bore.exe");
    if path.exists() {
        return Ok(path);
    }
    let client = reqwest::Client::builder().user_agent(USER_AGENT).build()?;
    let bytes = client
        .get(BORE_URL)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .context("archive bore illisible")?;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name()?.to_string();
        if name == "bore.exe" || name.ends_with("/bore.exe") {
            let mut out = Vec::new();
            std::io::copy(&mut file, &mut out)?;
            tokio::fs::write(&path, out).await?;
            return Ok(path);
        }
    }
    Err(anyhow!("bore.exe introuvable dans l'archive"))
}

async fn start_tunnel(
    bore_path: PathBuf,
    port: u16,
    address: Arc<Mutex<Option<String>>>,
    tunnel_error: Arc<Mutex<Option<String>>>,
) -> anyhow::Result<Child> {
    let mut command = Command::new(&bore_path);
    command
        .arg("local")
        .arg(port.to_string())
        .arg("--to")
        .arg("bore.pub")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);
    let mut child = command.spawn().context("impossible de lancer bore")?;

    if let Some(stdout) = child.stdout.take() {
        let address = address.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(index) = line.find("listening at ") {
                    let rest = line[index + "listening at ".len()..].trim();
                    let addr = rest.split_whitespace().next().unwrap_or("").to_string();
                    if !addr.is_empty() {
                        *address.lock().await = Some(addr);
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
                if line.contains("listening at ") {
                    if let Some(index) = line.find("listening at ") {
                        let rest = line[index + "listening at ".len()..].trim();
                        let addr = rest.split_whitespace().next().unwrap_or("").to_string();
                        if !addr.is_empty() {
                            *address.lock().await = Some(addr);
                        }
                    }
                } else if line.to_lowercase().contains("error")
                    || line.to_lowercase().contains("failed")
                {
                    *tunnel_error.lock().await = Some(line.trim().to_string());
                }
            }
        });
    }
    Ok(child)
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

async fn view_for(server: LocalServer) -> HostingServerView {
    let id = server.id.clone();
    let (dead_entry, handles) = {
        let mut map = RUNNING.lock().await;
        let dead = match map.get_mut(&id) {
            Some(entry) => matches!(entry.child.try_wait(), Ok(Some(_))),
            None => false,
        };
        let dead_entry = if dead { map.remove(&id) } else { None };
        let handles = map
            .get(&id)
            .map(|entry| (entry.address.clone(), entry.tunnel_error.clone()));
        (dead_entry, handles)
    };
    if let Some(entry) = dead_entry {
        stop_entry(entry).await;
    }
    let (running, address, tunnel_error) = match handles {
        Some((address, tunnel_error)) => (
            true,
            address.lock().await.clone(),
            tunnel_error.lock().await.clone(),
        ),
        None => (false, None, None),
    };
    HostingServerView {
        id: server.id,
        name: server.name,
        software: server.software,
        mc_version: server.mc_version,
        port: server.port,
        running,
        address,
        tunnel_error,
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
        "fabric" => Some("mods"),
        "paper" | "purpur" => Some("plugins"),
        _ => None,
    }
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
pub async fn hosting_list() -> Result<Vec<HostingServerView>> {
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let mut views = Vec::with_capacity(servers.len());
    for server in servers {
        views.push(view_for(server).await);
    }
    Ok(views)
}

#[tauri::command]
pub async fn hosting_versions(software: String) -> Result<Vec<String>> {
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
        other => return Err(anyhow!("Logiciel inconnu : {other}").into()),
    };
    Ok(versions)
}

#[tauri::command]
pub async fn hosting_create(
    name: String,
    software: String,
    mc_version: String,
) -> Result<HostingServerView> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err(anyhow!("Le nom du serveur est vide").into());
    }
    let root = root_dir().await?;
    let id = uuid::Uuid::new_v4().to_string();
    let dir = root.join("servers").join(&id);
    tokio::fs::create_dir_all(&dir).await?;

    let result: anyhow::Result<LocalServer> = async {
        if software == "fabric" {
            install_fabric_server(&root, &dir, &mc_version).await?;
        } else {
            let jar_url = resolve_jar_url(&software, &mc_version).await?;
            download_to(&jar_url, &dir.join("server.jar"))
                .await
                .context("téléchargement du serveur échoué")?;
        }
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

    let mut servers = load_servers(&root).await;
    servers.push(server.clone());
    save_servers(&root, &servers).await?;

    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_start(id: String) -> Result<HostingServerView> {
    let (dir, server) = find_server(&id).await?;

    let dead_entry = {
        let mut map = RUNNING.lock().await;
        let dead = map
            .get_mut(&id)
            .map(|entry| matches!(entry.child.try_wait(), Ok(Some(_))));
        match dead {
            Some(true) => map.remove(&id),
            Some(false) => {
                drop(map);
                return Ok(view_for(server).await);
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

    let jar_name = if server.software == "fabric" {
        "fabric-server-launch.jar"
    } else {
        "server.jar"
    };
    let mut command = Command::new(&java);
    command
        .arg("-Xmx2G")
        .arg("-jar")
        .arg(jar_name)
        .arg("nogui")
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

    let root = root_dir().await?;
    let address = Arc::new(Mutex::new(None::<String>));
    let tunnel_error = Arc::new(Mutex::new(None::<String>));
    let tunnel = match ensure_bore(&root).await {
        Ok(bore_path) => match start_tunnel(
            bore_path,
            server.port,
            address.clone(),
            tunnel_error.clone(),
        )
        .await
        {
            Ok(tunnel) => Some(tunnel),
            Err(error) => {
                *tunnel_error.lock().await = Some(error.to_string());
                None
            }
        },
        Err(error) => {
            *tunnel_error.lock().await = Some(format!(
                "Impossible de télécharger le tunnel : {error}"
            ));
            None
        }
    };

    RUNNING.lock().await.insert(
        id.clone(),
        RunningServer {
            child,
            stdin,
            online,
            tunnel,
            address: address.clone(),
            tunnel_error: tunnel_error.clone(),
        },
    );

    // Wait a short time for the public address to appear.
    for _ in 0..30 {
        if address.lock().await.is_some() || tunnel_error.lock().await.is_some() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    }

    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_stop(id: String) -> Result<HostingServerView> {
    let entry = RUNNING.lock().await.remove(&id);
    if let Some(entry) = entry {
        stop_entry(entry).await;
    }
    let (_, server) = find_server(&id).await?;
    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_status(id: String) -> Result<HostingServerView> {
    let (_, server) = find_server(&id).await?;
    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_delete(id: String) -> Result<()> {
    let (dir, _) = find_server(&id).await?;
    let entry = RUNNING.lock().await.remove(&id);
    if let Some(entry) = entry {
        stop_entry(entry).await;
    }
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    servers.retain(|s| s.id != id);
    save_servers(&root, &servers).await?;
    if dir.exists() {
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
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
