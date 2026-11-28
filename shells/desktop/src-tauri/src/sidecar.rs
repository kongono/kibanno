use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use kibanno_protocol::{SidecarConfig, SidecarMode};

/// Strip Windows `\\?\` extended-length verbatim path prefixes so `php.exe` and `frankenphp`
/// always receive standard Win32 paths.
fn clean_native_path(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = path.to_string_lossy();
        if let Some(stripped) = s.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{stripped}"));
        }
        if let Some(stripped) = s.strip_prefix(r"\\?\") {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

/// Local-first Desktop sidecar supervisor (FrankenPHP or PHP built-in server).
///
/// Security & lifecycle invariants:
/// - Always binds strictly to loopback `127.0.0.1:<port>` (never `0.0.0.0`).
/// - Never invokes a shell (`sh -c` / `cmd /c`) — passes args directly to `Command::new`.
/// - Deterministically terminates the child process on `Drop` or `shutdown()` (zero orphans).
pub struct LocalSidecar {
    child: Option<Child>,
    origin: String,
    mode: SidecarMode,
}

impl LocalSidecar {
    pub fn start(cfg: &SidecarConfig, base_dir: &Path) -> Result<Self, String> {
        let port = if cfg.port == 0 {
            pick_ephemeral_loopback_port()?
        } else {
            cfg.port
        };

        let clean_base = clean_native_path(base_dir);
        let docroot = clean_native_path(&clean_base.join(&cfg.docroot));
        if !docroot.is_dir() {
            return Err(format!(
                "sidecar docroot '{}' does not exist",
                docroot.display()
            ));
        }

        let listen_addr = format!("127.0.0.1:{port}");
        let mut cmd = match cfg.mode {
            SidecarMode::LocalFrankenphp => {
                let bin = cfg.binary.as_deref().unwrap_or("frankenphp");
                let mut c = Command::new(bin);
                c.args(["php-server", "--listen", &listen_addr, "--root"])
                    .arg(&docroot);
                c
            }
            SidecarMode::LocalPhp => {
                let bin = cfg.binary.as_deref().unwrap_or("php");
                let mut c = Command::new(bin);
                c.arg("-S").arg(&listen_addr).arg("-t").arg(&docroot);
                if let Some(router) = &cfg.router_script {
                    let router_path = clean_native_path(&clean_base.join(router));
                    if !router_path.is_file() {
                        return Err(format!(
                            "sidecar router_script '{}' does not exist",
                            router_path.display()
                        ));
                    }
                    c.arg(&router_path);
                }
                c
            }
        };

        cmd.current_dir(&clean_base)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        let child = cmd
            .spawn()
            .map_err(|e| format!("failed to spawn {:?} sidecar: {e}", cfg.mode))?;

        let mut handle = Self {
            child: Some(child),
            origin: format!("http://{listen_addr}"),
            mode: cfg.mode,
        };

        handle.wait_until_healthy(port, &cfg.health_path, Duration::from_secs(6))?;
        Ok(handle)
    }

    pub fn origin(&self) -> &str {
        &self.origin
    }

    pub const fn mode(&self) -> SidecarMode {
        self.mode
    }

    pub fn shutdown(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn wait_until_healthy(
        &mut self,
        port: u16,
        health_path: &str,
        timeout: Duration,
    ) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        let addr = format!("127.0.0.1:{port}");

        while Instant::now() < deadline {
            if let Some(child) = self.child.as_mut()
                && let Ok(Some(status)) = child.try_wait()
            {
                return Err(format!("sidecar exited prematurely with status {status}"));
            }

            if let Ok(mut stream) = TcpStream::connect(&addr) {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(500)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
                let req = format!(
                    "GET {health_path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
                );
                if stream.write_all(req.as_bytes()).is_ok() {
                    let mut buf = [0u8; 1024];
                    if let Ok(n) = stream.read(&mut buf)
                        && n > 12
                    {
                        let head = String::from_utf8_lossy(&buf[..n]);
                        let is_200 =
                            head.starts_with("HTTP/1.1 200") || head.starts_with("HTTP/1.0 200");
                        let has_php_fatal =
                            head.contains("Fatal error:") || head.contains("Parse error:");
                        if is_200 && !has_php_fatal {
                            return Ok(());
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(50));
        }

        self.shutdown();
        Err(format!(
            "sidecar on {addr} did not become healthy at '{health_path}' within {}s",
            timeout.as_secs()
        ))
    }
}

impl Drop for LocalSidecar {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn pick_ephemeral_loopback_port() -> Result<u16, String> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .map_err(|e| format!("failed to allocate loopback port: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("failed to read loopback port: {e}"))?
        .port();
    Ok(port)
}
