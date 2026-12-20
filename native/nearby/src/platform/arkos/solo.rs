//! ArkOS single-player foreground resources and power operations.

use crate::Result;
use crate::home::{self, ForegroundOrigin};
use crate::platform::system::PowerAction;
use howff_platform::arkos;
use std::fs::File;
use std::path::Path;
use std::process::{Command, Stdio};

impl PowerAction {
    pub(crate) fn command(self) -> &'static str {
        match self {
            Self::Poweroff => "poweroff",
            Self::Reboot => "reboot",
        }
    }
}

pub(crate) fn power(action: PowerAction) -> Result<()> {
    crate::system::command("systemctl", &[action.command()], 10, true)?;
    Ok(())
}

pub(crate) struct Solo {
    unit: String,
    uid: u32,
    foreground: ForegroundOrigin,
}

impl Drop for Solo {
    fn drop(&mut self) {
        let _ = crate::session::cmd(&["systemctl", "stop", &self.unit]);
    }
}

impl Solo {
    pub(crate) fn ensure_save_directory(path: &Path) -> Result<()> {
        if !path.try_exists()? {
            crate::system::command(
                "sudo",
                &[
                    "-n",
                    "-u",
                    "ark",
                    "--",
                    "/usr/bin/mkdir",
                    "-p",
                    "--",
                    path.to_str().ok_or("存档目录无效")?,
                ],
                5,
                true,
            )?;
        }
        crate::require(path.is_dir(), "存档路径不是目录")
    }

    pub(crate) fn acquire() -> Result<Self> {
        let account = crate::session::cmd(&["getent", "passwd", "ark"])?;
        let uid = account
            .split(':')
            .nth(2)
            .ok_or("Missing game account")?
            .parse::<u32>()?;
        let unit = format!("howff-solo-{}", crate::system::random_id()?);
        Ok(Self {
            unit,
            uid,
            foreground: home::foreground_origin()?,
        })
    }

    pub(crate) fn command(
        &self,
        launch: &str,
        title: &str,
        ticket: Option<&str>,
        log_path: &Path,
        log: File,
    ) -> Result<Command> {
        let mut command = Command::new("systemd-run");
        command
            .args([
                "--collect",
                "--wait",
                &format!("--unit={}", self.unit),
                "--property=User=ark",
                &format!("--property=WorkingDirectory={}", arkos::home::ROOT),
                "--property=StandardInput=tty",
                "--property=TTYPath=/dev/tty1",
                &format!("--property=StandardOutput=append:{}", log_path.display()),
                "--property=StandardError=inherit",
                "--property=KillMode=control-group",
                "--property=TimeoutStopSec=10",
                &format!("--property=BindsTo={}", self.foreground.unit()),
                &format!("--property=After={}", self.foreground.unit()),
                &format!(
                    "--property=ExecStopPost={} launcher-game-end",
                    arkos::application::EXECUTABLE.as_str()
                ),
                &format!("--setenv=HOME={}", arkos::home::ROOT),
                &format!("--setenv=XDG_RUNTIME_DIR=/run/user/{}", self.uid),
                "--setenv=TERM=linux",
                &format!("--setenv={}", crate::game_overlay::title_env(title)),
                &format!("--setenv=HOWFF_SAVE_TICKET={}", ticket.unwrap_or_default()),
                &format!("--setenv=HOWFF_AUTO_RESUME={}", u8::from(ticket.is_none())),
                "/bin/bash",
                "-c",
                launch,
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone()?))
            .stderr(Stdio::from(log));
        Ok(command)
    }

    pub(crate) fn running(&self, game: &Path) -> bool {
        running_frontend(&self.unit, game)
    }
}

fn running_frontend(unit: &str, game: &Path) -> bool {
    std::fs::read_dir("/proc").is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let path = entry.path();
            std::fs::read_to_string(path.join("cgroup")).is_ok_and(|text| {
                text.lines()
                    .any(|line| line.ends_with(&format!("/{unit}.service")))
            }) && std::fs::read_link(path.join("exe")).is_ok_and(|exe| {
                !matches!(
                    exe.file_name().and_then(|name| name.to_str()),
                    Some("bash" | "sh" | "dash" | "sudo" | "env" | "nice" | "ffplay")
                ) && (std::fs::read(path.join("cmdline")).is_ok_and(|args| {
                    let mut args = args.split(|byte| *byte == 0);
                    args.clone().nth(1) != Some(b"run-game-overlay".as_slice())
                        && args.any(|arg| arg == game.as_os_str().as_encoded_bytes())
                }) || game.extension().is_some_and(|ext| ext == "sh")
                    && game.parent().is_some_and(|parent| exe.starts_with(parent)))
            })
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_unit_follows_each_launcher_foreground_owner() {
        let path = Path::new("/opt/howff/logs/launcher-game.log");
        for (foreground, owner) in [
            (ForegroundOrigin::BorrowedEs, "howff-launcher.service"),
            (ForegroundOrigin::StandaloneUnit, "howff-launcher.service"),
            (
                ForegroundOrigin::OriginalWrapper,
                "emulationstation.service",
            ),
        ] {
            let solo = std::mem::ManuallyDrop::new(Solo {
                unit: "howff-solo-test".into(),
                uid: 1000,
                foreground,
            });
            let command = solo
                .command(
                    "retroarch",
                    "游戏 [A] $B",
                    None,
                    path,
                    File::open("/dev/null").unwrap(),
                )
                .unwrap();
            assert!(
                command
                    .get_args()
                    .any(|arg| arg == "--setenv=HOWFF_GAME_TITLE=游戏 [A] $B")
            );
            assert_eq!(command.get_args().last().unwrap(), "retroarch");
            for property in ["BindsTo", "After"] {
                let expected = format!("--property={property}={owner}");
                assert!(command.get_args().any(|arg| arg == expected.as_str()));
            }
        }
    }
}
