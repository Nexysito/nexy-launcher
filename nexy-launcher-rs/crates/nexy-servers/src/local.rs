//! Creates and runs a vanilla Minecraft server locally.
//!
//! The manager writes `eula.txt` and `server.properties`, downloads the
//! official `server.jar` for the requested version and starts the JVM with the
//! configured amount of memory.

use nexy_core::error::{NexyError, Result};
use nexy_core::server::{LocalServer, LocalServerStatus};
use nexy_minecraft::version::{Version, VersionManifest};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

/// Everything needed to create a local server.
#[derive(Debug, Clone)]
pub struct LocalServerConfig {
    pub name: String,
    pub directory: PathBuf,
    pub version: String,
    pub port: u16,
    pub max_players: u32,
    pub online_mode: bool,
    pub motd: String,
    pub memory_mb: u32,
    pub java_path: Option<PathBuf>,
}

impl Default for LocalServerConfig {
    fn default() -> Self {
        Self {
            name: "Servidor local".to_string(),
            directory: PathBuf::from("server"),
            version: "1.21.4".to_string(),
            port: 25565,
            max_players: 20,
            online_mode: true,
            motd: "Servidor de NexyLauncher".to_string(),
            memory_mb: 2048,
            java_path: None,
        }
    }
}

impl LocalServerConfig {
    pub fn to_server(&self) -> LocalServer {
        LocalServer {
            id: uuid::Uuid::new_v4(),
            name: self.name.clone(),
            directory: self.directory.clone(),
            version: self.version.clone(),
            loader: "vanilla".to_string(),
            port: self.port,
            max_players: self.max_players,
            online_mode: self.online_mode,
            motd: self.motd.clone(),
            created_at: chrono::Utc::now(),
            status: None,
        }
    }
}

/// Lifecycle state of a managed server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalServerState {
    Stopped,
    Running { pid: u32 },
}

/// Owns the server process and its files.
pub struct LocalServerManager {
    pub config: LocalServerConfig,
    child: Option<Child>,
    started_at: Option<Instant>,
}

impl LocalServerManager {
    pub fn new(config: LocalServerConfig) -> Self {
        Self {
            config,
            child: None,
            started_at: None,
        }
    }

    pub fn state(&self) -> LocalServerState {
        match &self.child {
            Some(child) => LocalServerState::Running { pid: child.id() },
            None => LocalServerState::Stopped,
        }
    }

    pub fn log_path(&self) -> PathBuf {
        self.config.directory.join("logs").join("latest.log")
    }

    pub fn jar_path(&self) -> PathBuf {
        self.config.directory.join("server.jar")
    }

    /// Creates the directory, `eula.txt` and `server.properties`.
    pub fn prepare(&self) -> Result<()> {
        std::fs::create_dir_all(&self.config.directory)?;
        std::fs::create_dir_all(self.config.directory.join("logs"))?;

        std::fs::write(self.config.directory.join("eula.txt"), "eula=true\n")?;

        let properties = self.config.directory.join("server.properties");
        let entries = [
            ("motd", self.config.motd.clone()),
            ("server-port", self.config.port.to_string()),
            ("max-players", self.config.max_players.to_string()),
            ("online-mode", self.config.online_mode.to_string()),
            ("level-name", "world".to_string()),
            ("enable-command-block", "true".to_string()),
            ("spawn-protection", "0".to_string()),
            ("view-distance", "10".to_string()),
            ("white-list", "false".to_string()),
        ];

        if properties.exists() {
            let existing = std::fs::read_to_string(&properties).unwrap_or_default();
            let updated = update_properties(&existing, &entries);
            std::fs::write(&properties, updated)?;
        } else {
            let mut content = String::new();
            for (key, value) in entries {
                content.push_str(&format!("{key}={value}\n"));
            }
            std::fs::write(&properties, content)?;
        }

        Ok(())
    }

    /// Downloads the official `server.jar` for the configured version.
    pub async fn download_jar(&self) -> Result<PathBuf> {
        let manifest = VersionManifest::fetch().await?;
        let entry = manifest.find_version(&self.config.version).ok_or_else(|| {
            NexyError::VersionManifest(format!("Versión desconocida: {}", self.config.version))
        })?;

        let version = Version::fetch(&entry.url).await?;
        let server = version.downloads.server.ok_or_else(|| {
            NexyError::DownloadFailed(format!(
                "La versión {} no publica servidor",
                self.config.version
            ))
        })?;

        let response = reqwest::Client::new()
            .get(&server.url)
            .send()
            .await
            .map_err(|e| NexyError::Http(format!("descarga del servidor: {e}")))?;

        if !response.status().is_success() {
            return Err(NexyError::DownloadFailed(format!(
                "server.jar devolvió {}",
                response.status()
            )));
        }

        let bytes = response
            .bytes()
            .await
            .map_err(|e| NexyError::DownloadFailed(format!("cuerpo de server.jar: {e}")))?;

        std::fs::create_dir_all(&self.config.directory)?;
        let path = self.jar_path();
        std::fs::write(&path, &bytes)?;
        Ok(path)
    }

    /// Starts the server process. Returns its pid.
    pub fn start(&mut self) -> Result<u32> {
        if self.child.is_some() {
            return Err(NexyError::Other("El servidor ya está en marcha".into()));
        }

        self.prepare()?;

        if !self.jar_path().exists() {
            return Err(NexyError::Other(
                "Falta server.jar: descárgalo antes de iniciar".into(),
            ));
        }

        let java = self
            .config
            .java_path
            .clone()
            .unwrap_or_else(|| PathBuf::from("java"));

        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.log_path())?;
        let log_err = log.try_clone()?;

        let child = Command::new(java)
            .arg(format!("-Xmx{}M", self.config.memory_mb))
            .arg(format!("-Xms{}M", self.config.memory_mb / 2))
            .arg("-jar")
            .arg("server.jar")
            .arg("nogui")
            .current_dir(&self.config.directory)
            .stdin(Stdio::piped())
            .stdout(Stdio::from(log))
            .stderr(Stdio::from(log_err))
            .spawn()
            .map_err(|e| NexyError::LaunchFailed(format!("No se pudo iniciar el servidor: {e}")))?;

        let pid = child.id();
        self.child = Some(child);
        self.started_at = Some(Instant::now());
        Ok(pid)
    }

    /// Sends `stop` to the server console and waits for it to exit.
    pub fn stop(&mut self) -> Result<()> {
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };

        if let Some(stdin) = child.stdin.as_mut() {
            let _ = stdin.write_all(b"stop\n");
            let _ = stdin.flush();
        }

        let _ = child.wait();
        self.child = None;
        self.started_at = None;
        Ok(())
    }

    /// Kills the process without a clean shutdown.
    pub fn kill(&mut self) -> Result<()> {
        if let Some(child) = self.child.as_mut() {
            child.kill()?;
            let _ = child.wait();
        }
        self.child = None;
        self.started_at = None;
        Ok(())
    }

    /// Refreshes the state, noticing when the process exits on its own.
    pub fn poll(&mut self) -> LocalServerState {
        if let Some(child) = self.child.as_mut() {
            if let Ok(Some(_)) = child.try_wait() {
                self.child = None;
                self.started_at = None;
            }
        }
        self.state()
    }

    pub fn status(&mut self) -> LocalServerStatus {
        let state = self.poll();
        LocalServerStatus {
            running: matches!(state, LocalServerState::Running { .. }),
            pid: match state {
                LocalServerState::Running { pid } => Some(pid),
                LocalServerState::Stopped => None,
            },
            players_online: 0,
            uptime_seconds: self.started_at.map(|start| start.elapsed().as_secs()),
        }
    }

    /// Sends a raw command to the server console.
    pub fn send_command(&mut self, command: &str) -> Result<()> {
        let Some(child) = self.child.as_mut() else {
            return Err(NexyError::Other("El servidor no está en marcha".into()));
        };
        let Some(stdin) = child.stdin.as_mut() else {
            return Err(NexyError::Other("El servidor no acepta entrada".into()));
        };
        stdin.write_all(command.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()?;
        Ok(())
    }
}

impl Drop for LocalServerManager {
    fn drop(&mut self) {
        let _ = self.kill();
    }
}

/// Updates `key=value` lines, keeping unrelated properties untouched.
fn update_properties(existing: &str, entries: &[(&str, String)]) -> String {
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();

    for (key, value) in entries {
        let prefix = format!("{key}=");
        let new_line = format!("{key}={value}");
        if let Some(line) = lines.iter_mut().find(|line| line.starts_with(&prefix)) {
            *line = new_line;
        } else {
            lines.push(new_line);
        }
    }

    let mut output = lines.join("\n");
    output.push('\n');
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_existing_keys() {
        let input = "motd=Old\nserver-port=25565\n";
        let output = update_properties(
            input,
            &[
                ("motd", "New".to_string()),
                ("max-players", "10".to_string()),
            ],
        );
        assert!(output.contains("motd=New"));
        assert!(output.contains("server-port=25565"));
        assert!(output.contains("max-players=10"));
    }
}
