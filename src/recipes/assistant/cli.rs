//! One user request per process. No shell, no current-project context, no
//! prompts in argv or stderr in the UI. Don't run anything during detection.
use super::MAX_RESPONSE;
use std::{
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::oneshot,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Codex,
    Claude,
}

impl Agent {
    pub fn title(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Claude => "Claude Code",
        }
    }

    fn program(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Claude => "claude",
        }
    }

    fn args(self) -> &'static [&'static str] {
        match self {
            Self::Codex => &[
                "exec",
                "--ephemeral",
                "--skip-git-repo-check",
                "--ignore-user-config",
                "--sandbox",
                "read-only",
                "--color",
                "never",
                "--disable",
                "shell_tool",
                "--disable",
                "unified_exec",
                "--disable",
                "apps",
                "--disable",
                "plugins",
                "--disable",
                "hooks",
                "--disable",
                "multi_agent",
                "-c",
                "web_search=\"disabled\"",
                "-",
            ],
            Self::Claude => &[
                "--print",
                "--output-format",
                "text",
                "--tools",
                "",
                "--strict-mcp-config",
                "--disable-slash-commands",
                "--no-session-persistence",
                "--permission-mode",
                "dontAsk",
                "--setting-sources",
                "",
            ],
        }
    }
}

#[derive(Clone)]
pub struct Installed {
    pub agent: Agent,
    path: PathBuf,
}

fn locate(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    let home = dirs::home_dir();
    let extra = home
        .iter()
        .flat_map(|h| [h.join(".local/bin"), h.join(".opencode/bin")]);
    std::env::split_paths(&path)
        .chain(extra)
        .filter(|dir| dir.is_absolute())
        .map(|dir| dir.join(name))
        .find(|file| {
            file.metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        })
}

pub fn detect() -> (Vec<Installed>, bool) {
    let agents = [Agent::Codex, Agent::Claude]
        .into_iter()
        .filter_map(|agent| {
            Some(Installed {
                agent,
                path: locate(agent.program())?,
            })
        })
        .collect();
    (agents, locate("opencode").is_some())
}

struct Scratch(PathBuf);
impl Scratch {
    fn create() -> Result<Self, String> {
        let error = "Couldn’t start the assistant in a temporary folder.";
        let path = std::env::temp_dir().join(format!(
            "halcyon-widget-{}",
            crate::recipes::new_id().map_err(|_| error)?
        ));
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&path)
            .map_err(|_| error)?;
        Ok(Self(path))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Installed {
    pub async fn run(
        self,
        prompt: String,
        cancel: oneshot::Receiver<()>,
    ) -> Result<String, String> {
        let folder = Scratch::create()?;
        self.execute(&folder.0, prompt, cancel, Duration::from_secs(90))
            .await
    }

    async fn execute(
        &self,
        folder: &Path,
        prompt: String,
        mut cancel: oneshot::Receiver<()>,
        timeout: Duration,
    ) -> Result<String, String> {
        let failed = || {
            format!(
                "{} couldn’t draft a design. Check its version and sign-in, or copy the prompt.",
                self.agent.title()
            )
        };
        let mut command = Command::new(&self.path);
        command
            .args(self.agent.args())
            .current_dir(folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0)
            .kill_on_drop(true);
        // Do not forward host integration overrides or the desktop capture protocol.
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(|n| {
                n.starts_with("HALCYON_")
                    || n.starts_with("DESKTOP_CARDS_")
                    || n == "PWD"
                    || n == "OLDPWD"
            }) {
                command.env_remove(name);
            }
        }
        if cancel.try_recv() != Err(oneshot::error::TryRecvError::Empty) {
            return Err("Request cancelled.".into());
        }
        let mut child = command.spawn().map_err(|_| failed())?;
        let mut stdin = child.stdin.take().ok_or_else(failed)?;
        let stdout = child.stdout.take().ok_or_else(failed)?;
        let transfer = async {
            stdin
                .write_all(prompt.as_bytes())
                .await
                .map_err(|_| failed())?;
            drop(stdin);
            let mut output = Vec::new();
            stdout
                .take(MAX_RESPONSE as u64 + 1)
                .read_to_end(&mut output)
                .await
                .map_err(|_| failed())?;
            if output.len() > MAX_RESPONSE {
                return Err("Response too long. Ask for a smaller design.".to_string());
            }
            if !child.wait().await.map_err(|_| failed())?.success() {
                return Err(failed());
            }
            String::from_utf8(output).map_err(|_| failed())
        };
        let result = tokio::select! {
            biased;
            _=&mut cancel => Err("Request cancelled.".into()),
            _=tokio::time::sleep(timeout) => Err("The assistant took too long. Retry or copy the prompt.".into()),
            output=transfer => output,
        };
        if let Some(pid) = child.id() {
            // SAFETY: this unreaped process leads the private group created above.
            // Stop its helpers too when the transfer is cancelled or exceeds limits.
            unsafe {
                libc::kill(-(pid as i32), libc::SIGKILL);
            }
            let _ = child.wait().await;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mock(folder: &Scratch, agent: Agent, script: &str) -> Installed {
        let path = folder.0.join(agent.program());
        std::fs::write(&path, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
        Installed { agent, path }
    }
    #[tokio::test]
    async fn only_stdin_sees_the_description_and_replies_are_bounded() {
        let f = Scratch::create().unwrap();
        for agent in [Agent::Codex, Agent::Claude] {
            let tool = mock(
                &f,
                agent,
                r#"
                case "$*" in *"private request"*) exit 33 ;; esac
                case "$*" in *"--sandbox read-only"*|*"--tools  --strict-mcp-config"*) ;; *) exit 24 ;; esac
                cat
            "#,
            );
            let (_tx, rx) = oneshot::channel();
            let answer = tool.run("private request".into(), rx).await.unwrap();
            assert_eq!(answer, "private request");
        }
        let tool = mock(&f, Agent::Codex, "cat >/dev/null; head -c 9000 /dev/zero");
        let (_tx, rx) = oneshot::channel();
        assert!(
            tool.run("test".into(), rx)
                .await
                .unwrap_err()
                .contains("long")
        );
    }
    #[tokio::test]
    async fn timeouts_and_cancellation_do_not_wait_on_a_tool_or_its_helpers() {
        let f = Scratch::create().unwrap();
        let tool = mock(&f, Agent::Claude, "sleep 30");
        let (_tx, rx) = oneshot::channel();
        let start = std::time::Instant::now();
        assert!(
            tool.execute(&f.0, "test".into(), rx, Duration::from_millis(100))
                .await
                .unwrap_err()
                .contains("too long")
        );
        let (tx, rx) = oneshot::channel();
        let reply = tool.run("test".into(), rx);
        let (_, result) = tokio::join!(
            async {
                tokio::time::sleep(Duration::from_millis(80)).await;
                let _ = tx.send(());
            },
            reply
        );
        assert!(result.unwrap_err().contains("cancelled"));
        assert!(start.elapsed() < Duration::from_secs(4));
    }
}
