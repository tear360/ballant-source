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
use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

const USER_AGENT: &str = "Ballant/1.0.0 (https://github.com/tear360/ballant)";
const BORE_URL: &str =
    "https://github.com/ekzhang/bore/releases/download/v0.6.0/bore-v0.6.0-x86_64-pc-windows-msvc.zip";
const MAX_LOG_LINES: usize = 500;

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

struct RunningServer {
    child: Child,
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
        "fabric" => {
            let loaders = get_json("https://meta.fabricmc.net/v2/versions/loader").await?;
            let loader = loaders
                .as_array()
                .and_then(|l| l.first())
                .and_then(|v| v["loader"]["version"].as_str())
                .ok_or_else(|| anyhow!("Version du loader Fabric introuvable"))?;
            Ok(format!(
                "https://meta.fabricmc.net/v2/versions/loader/{mc_version}/{loader}/server/jar"
            ))
        }
        other => Err(anyhow!("Logiciel inconnu : {other}")),
    }
}

fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(25565)
}

fn spawn_log_reader<R>(reader: R, logs: Arc<Mutex<Vec<String>>>)
where
    R: AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        let mut lines = BufReader::new(reader).lines();
        while let Ok(Some(line)) = lines.next_line().await {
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
                } else if line.to_lowercase().contains("error") || line.to_lowercase().contains("failed")
                {
                    *tunnel_error.lock().await = Some(line.trim().to_string());
                }
            }
        });
    }
    Ok(child)
}

async fn stop_entry(mut entry: RunningServer) {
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
    let mut map = RUNNING.lock().await;
    let dead = match map.get_mut(&id) {
        Some(entry) => matches!(entry.child.try_wait(), Ok(Some(_))),
        None => false,
    };
    if dead && let Some(entry) = map.remove(&id) {
        stop_entry(entry).await;
    }
    let (running, address, tunnel_error) = match map.get(&id) {
        Some(entry) => (
            true,
            entry.address.lock().await.clone(),
            entry.tunnel_error.lock().await.clone(),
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
        let jar_url = resolve_jar_url(&software, &mc_version).await?;
        download_to(&jar_url, &dir.join("server.jar"))
            .await
            .context("téléchargement du serveur échoué")?;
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
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let server = servers
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow!("Serveur introuvable"))?;

    {
        let mut map = RUNNING.lock().await;
        if let Some(entry) = map.get_mut(&id) {
            if matches!(entry.child.try_wait(), Ok(Some(_))) {
                if let Some(entry) = map.remove(&id) {
                    stop_entry(entry).await;
                }
            } else {
                drop(map);
                return Ok(view_for(server).await);
            }
        }
    }

    let dir = root.join("servers").join(&id);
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
    command
        .arg("-Xmx2G")
        .arg("-jar")
        .arg("server.jar")
        .arg("nogui")
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(0x08000000);

    let mut child = command.spawn().context("impossible de lancer Java")?;
    if let Some(stdout) = child.stdout.take() {
        spawn_log_reader(stdout, logs.clone());
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_reader(stderr, logs.clone());
    }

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
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let server = servers
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow!("Serveur introuvable"))?;
    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_status(id: String) -> Result<HostingServerView> {
    let root = root_dir().await?;
    let servers = load_servers(&root).await;
    let server = servers
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| anyhow!("Serveur introuvable"))?;
    Ok(view_for(server).await)
}

#[tauri::command]
pub async fn hosting_delete(id: String) -> Result<()> {
    let entry = RUNNING.lock().await.remove(&id);
    if let Some(entry) = entry {
        stop_entry(entry).await;
    }
    let root = root_dir().await?;
    let mut servers = load_servers(&root).await;
    servers.retain(|s| s.id != id);
    save_servers(&root, &servers).await?;
    let dir = root.join("servers").join(&id);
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
