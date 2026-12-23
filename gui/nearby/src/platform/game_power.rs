//! Privileged power I/O for a game whose emulator and interface run as the game account.

use super::power::{DisplayPower, network_idle};
use howff_platform::cpu::{CpuLimit, Limit};
use std::io::{self, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
mod still;

pub(crate) const PHOTO_WIDTH: u32 = 256;
pub(crate) const PHOTO_HEIGHT: u32 = 192;
const PHOTO_BYTES: usize = (PHOTO_WIDTH * PHOTO_HEIGHT * 4) as usize;

pub(super) struct Channel {
    process: Child,
    input: Option<ChildStdin>,
    output: ChildStdout,
}

impl Channel {
    pub(super) fn start() -> io::Result<Self> {
        let mut process = Command::new("sudo")
            .args([
                "-n",
                "--",
                howff_platform::arkos::application::GUI.as_str(),
                "--game-power-hardware",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let input = process.stdin.take();
        let output = process.stdout.take().expect("piped output");
        let mut result = Self {
            process,
            input,
            output,
        };
        if !result.request(b'?')? {
            return Err(io::Error::other("Game power hardware declined the session"));
        }
        Ok(result)
    }

    pub(super) fn photo(&mut self) -> Option<image::RgbaImage> {
        if !self.request(b'F').ok()? {
            return None;
        }
        let mut pixels = vec![0; PHOTO_BYTES];
        self.output.read_exact(&mut pixels).ok()?;
        image::RgbaImage::from_raw(PHOTO_WIDTH, PHOTO_HEIGHT, pixels)
    }

    pub(super) fn request(&mut self, request: u8) -> io::Result<bool> {
        self.input
            .as_mut()
            .ok_or_else(|| io::Error::other("Game power hardware is closed"))?
            .write_all(&[request])?;
        let mut result = [0];
        self.output.read_exact(&mut result)?;
        match result[0] {
            b'1' => Ok(true),
            b'0' => Ok(false),
            _ => Err(io::Error::other("Invalid game power reply")),
        }
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.process.wait();
    }
}

struct Panel {
    path: std::path::PathBuf,
    original: String,
    brightness: std::path::PathBuf,
    level: Option<String>,
    blank: bool,
}

impl Panel {
    fn set(&mut self, blank: bool) -> io::Result<()> {
        if blank != self.blank {
            std::fs::write(&self.path, if blank { "4" } else { self.original.trim() })?;
            self.blank = blank;
        }
        Ok(())
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        if let Some(level) = &self.level {
            let _ = std::fs::write(&self.brightness, level.trim());
        }
        let _ = self.set(false);
    }
}

pub(crate) fn worker() -> io::Result<()> {
    if unsafe { libc::geteuid() } != 0 {
        return Err(io::Error::other(
            "Game power hardware requires the system account",
        ));
    }
    let path = DisplayPower::open()?.switch_path();
    let original = std::fs::read_to_string(&path)?;
    if original.trim() != "0" {
        return Err(io::Error::other("The panel is already off"));
    }
    let mut panel = Panel {
        brightness: path.with_file_name("brightness"),
        path,
        original,
        level: None,
        blank: false,
    };
    let mut cpu = CpuLimit::open("/").ok();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut request = [0];
    loop {
        match input.read_exact(&mut request) {
            Ok(()) => (),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(error) => return Err(error),
        }
        let success = match request[0] {
            b'?' => true,
            #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
            b'F' if !panel.blank => {
                if let Some(frame) = still::read() {
                    output.write_all(b"1")?;
                    output.write_all(&frame)?;
                    output.flush()?;
                    continue;
                }
                false
            }
            b'M' => match std::fs::read_to_string(&panel.brightness) {
                Ok(value) => {
                    panel.level.get_or_insert(value);
                    true
                }
                Err(_) => false,
            },
            b'C' => {
                panel.level = None;
                true
            }
            b'B' | b'W' => panel.set(request[0] == b'B').is_ok(),
            b'N' | b'D' | b'L' => {
                let limit = match request[0] {
                    b'D' if network_idle() => Limit::Dim,
                    b'L' if network_idle() => Limit::Dark,
                    b'N' => Limit::Normal,
                    _ => {
                        output.write_all(b"0")?;
                        output.flush()?;
                        continue;
                    }
                };
                cpu.as_mut()
                    .is_none_or(|cpu| cpu.apply(limit).unwrap_or(false))
            }
            b'S' if panel.blank && network_idle() => Command::new("systemctl")
                .arg("suspend")
                .stdout(Stdio::null())
                .status()
                .is_ok_and(|status| status.success()),
            _ => false,
        };
        output.write_all(if success { b"1" } else { b"0" })?;
        output.flush()?;
    }
}
