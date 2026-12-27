//! Runs the bundled SpacetimeDB server on this computer only, and loads the game's module into it.

use std::{
    fs::File,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    path::Path,
    process::{Child, Command, Stdio},
    time::Duration,
};

use anyhow::{bail, Context, Result};

const MODULE: &[u8] = include_bytes!("../files/module.js");
pub const DATABASE: &str = "star-skirmishers";

pub struct Server {
    pub address: SocketAddr,
    child: Child,
    // Windows closes the server with this handle, even if the app crashes.
    #[cfg(windows)]
    _job: win32job::Job,
}

impl Server {
    pub async fn start(dir: &Path) -> Result<Self> {
        // Battles live in memory and end with the server. Only the keys that recognize returning players stay.
        let (data, keys) = (dir.join("data"), dir.join("keys"));
        if data.exists() {
            std::fs::remove_dir_all(&data).context("could not clear the last battle")?;
        }
        std::fs::create_dir_all(&data)?;
        std::fs::create_dir_all(&keys)?;

        let port = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?.local_addr()?.port();
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let program = std::env::current_exe()?
            .with_file_name(format!("star-skirmishers-server{}", std::env::consts::EXE_SUFFIX));
        let log = File::create(dir.join("server.log"))?;

        let mut command = launcher(&program);
        command
            .args(["start", "--in-memory", "--non-interactive", "--listen-addr"])
            .arg(address.to_string())
            .arg("--data-dir")
            .arg(&data)
            .arg("--jwt-key-dir")
            .arg(&keys)
            .stdout(log.try_clone()?)
            .stderr(log);
        let child = command.spawn().with_context(|| format!("could not start {}", program.display()))?;
        let mut server = Self {
            address,
            #[cfg(windows)]
            _job: tie_to_app(&child)?,
            child,
        };
        server.load_module().await?;
        Ok(server)
    }

    async fn load_module(&mut self) -> Result<()> {
        let http = reqwest::Client::builder().no_proxy().build()?;
        let url = |path: &str| format!("http://{}/v1/{path}", self.address);
        let mut tries = 0;
        while !http.get(url("ping")).send().await.is_ok_and(|r| r.status().is_success()) {
            if let Some(status) = self.child.try_wait()? {
                bail!("the game server stopped while starting ({status})");
            }
            tries += 1;
            if tries > 300 {
                bail!("the game server did not start within a minute");
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        let owner: serde_json::Value = http.post(url("identity")).send().await?.error_for_status()?.json().await?;
        let token = owner["token"].as_str().context("the game server gave no identity")?;
        let answer = http
            .put(url(&format!("database/{DATABASE}?host_type=Js")))
            .bearer_auth(token)
            .body(MODULE)
            .send()
            .await?;
        if !answer.status().is_success() {
            bail!("the game server refused the game rules: {}", answer.text().await?);
        }
        Ok(())
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        // Elsewhere the wrapper stops the server once its input closes.
        #[cfg(not(windows))]
        drop(self.child.stdin.take());
        #[cfg(windows)]
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(windows)]
fn launcher(program: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW);
    command
}

#[cfg(windows)]
fn tie_to_app(child: &Child) -> Result<win32job::Job> {
    use std::os::windows::io::AsRawHandle;
    let job = win32job::Job::create()?;
    let mut limits = job.query_extended_limit_info()?;
    limits.limit_kill_on_job_close();
    job.set_extended_limit_info(&limits)?;
    job.assign_process(child.as_raw_handle() as isize)?;
    Ok(job)
}

/// macOS has no way to tie a process to its parent, so a small shell waits for our end of a pipe to close.
/// That happens however the app ends. The shell also ends when the server does.
#[cfg(not(windows))]
fn launcher(program: &Path) -> Command {
    const SCRIPT: &str = r#"
        exec 3<&0
        "$0" "$@" </dev/null 3<&- &
        server=$!
        { cat <&3 >/dev/null; kill "$server" 2>/dev/null; } &
        watcher=$!
        wait "$server"
        status=$?
        pkill -P "$watcher" 2>/dev/null
        kill "$watcher" 2>/dev/null
        exit $status
    "#;
    let mut command = Command::new("/bin/sh");
    command.arg("-c").arg(SCRIPT).arg(program).stdin(Stdio::piped());
    command
}
