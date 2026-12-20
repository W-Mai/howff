//! Temporary CPUFreq limits owned by a running Howff display.

use crate::arkos::runtime::CPU_LIMIT;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Limit {
    #[default]
    Normal,
    Dim,
    Dark,
}

#[derive(Deserialize, Serialize)]
struct Policy {
    name: String,
    original: u32,
    applied: u32,
}

#[derive(Deserialize, Serialize)]
struct Lease {
    pid: u32,
    policies: Vec<Policy>,
}

pub struct CpuLimit {
    root: PathBuf,
    current: Limit,
}

impl CpuLimit {
    pub fn open(root: impl Into<PathBuf>) -> io::Result<Self> {
        let root = root.into();
        recover(&root)?;
        Ok(Self {
            root,
            current: Limit::Normal,
        })
    }

    pub fn apply(&mut self, limit: Limit) -> io::Result<bool> {
        if self.current == limit && (limit != Limit::Normal || !journal(&self.root).exists()) {
            return Ok(true);
        }
        let root = &self.root;
        restore(root, true)?;
        if journal(root).exists() {
            return Ok(false);
        }
        self.current = Limit::Normal;
        if limit != Limit::Normal {
            let path = journal(root);
            // CPUFreq exposes the effective cap, including the cooling device's request.
            if thermal_cap(root) {
                return Ok(false);
            }
            let policies = measure(root, limit)?;
            if thermal_cap(root) {
                return Ok(false);
            }
            if !policies.is_empty() {
                let lease = Lease {
                    pid: std::process::id(),
                    policies,
                };
                write_lease(&path, &lease)?;
                for policy in &lease.policies {
                    if let Err(error) = write_limit(root, policy, policy.applied) {
                        let _ = restore(root, true);
                        return Err(error);
                    }
                }
            }
            self.current = limit;
        }
        Ok(true)
    }
}

impl Drop for CpuLimit {
    fn drop(&mut self) {
        if let Err(error) = restore(&self.root, true) {
            eprintln!("Restore CPU limit: {error}");
        }
    }
}

/// Reclaim the previous display's limit once its owning process has exited.
pub fn recover(root: &Path) -> io::Result<()> {
    restore(root, false)
}

fn journal(root: &Path) -> PathBuf {
    root.join(CPU_LIMIT.relative())
}

fn cpufreq(root: &Path) -> PathBuf {
    root.join("sys/devices/system/cpu/cpufreq")
}

fn valid_name(name: &str) -> bool {
    name.strip_prefix("policy").is_some_and(|number| {
        !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
    })
}

fn read_number(path: &Path) -> io::Result<u32> {
    fs::read_to_string(path)?
        .trim()
        .parse()
        .map_err(io::Error::other)
}

fn thermal_cap(root: &Path) -> bool {
    fs::read_dir(root.join("sys/class/thermal")).is_ok_and(|entries| {
        entries.flatten().any(|entry| {
            let node = entry.path();
            entry
                .file_name()
                .to_string_lossy()
                .starts_with("cooling_device")
                && fs::read_to_string(node.join("type")).is_ok_and(|kind| kind.contains("cpufreq"))
                && read_number(&node.join("cur_state")).is_ok_and(|state| state > 0)
        })
    })
}

fn measure(root: &Path, limit: Limit) -> io::Result<Vec<Policy>> {
    let policies = match fs::read_dir(cpufreq(root)) {
        Ok(policies) => policies,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut result = Vec::new();
    for entry in policies {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().filter(|name| valid_name(name)) else {
            continue;
        };
        let path = entry.path();
        let available = match fs::read_to_string(path.join("scaling_available_frequencies")) {
            Ok(available) => available,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let minimum = read_number(&path.join("scaling_min_freq"))?;
        let original = read_number(&path.join("scaling_max_freq"))?;
        let mut frequencies: Vec<u32> = available
            .split_whitespace()
            .filter_map(|value| value.parse().ok())
            .filter(|value| (minimum..=original).contains(value))
            .collect();
        frequencies.sort_unstable();
        frequencies.dedup();
        let index = usize::from(limit == Limit::Dim).min(frequencies.len().saturating_sub(1));
        if let Some(&applied) = frequencies.get(index)
            && applied < original
        {
            result.push(Policy {
                name: name.into(),
                original,
                applied,
            });
        }
    }
    Ok(result)
}

fn write_lease(path: &Path, lease: &Lease) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("{}.tmp", lease.pid));
    fs::write(&temporary, serde_json::to_vec(lease)?)?;
    let published = fs::hard_link(&temporary, path);
    let removed = fs::remove_file(temporary);
    published.and(removed)
}

fn write_limit(root: &Path, policy: &Policy, value: u32) -> io::Result<()> {
    fs::write(
        cpufreq(root).join(&policy.name).join("scaling_max_freq"),
        value.to_string(),
    )
}

fn restore(root: &Path, own: bool) -> io::Result<()> {
    let path = journal(root);
    let lease: Lease = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let our_pid = lease.pid == std::process::id();
    if (!own || !our_pid) && root.join("proc").join(lease.pid.to_string()).exists() {
        return Ok(());
    }
    for policy in &lease.policies {
        if !valid_name(&policy.name) || policy.applied == 0 || policy.applied >= policy.original {
            return Err(io::Error::other("Invalid CPU limit lease"));
        }
        let maximum = cpufreq(root).join(&policy.name).join("scaling_max_freq");
        match read_number(&maximum) {
            Ok(current) if current == policy.applied => write_limit(root, policy, policy.original)?,
            Ok(current) if current < policy.applied && thermal_cap(root) => return Ok(()),
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => (),
        }
    }
    fs::remove_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_limits_preserve_policy_and_recover_only_owned_values() {
        let root = std::env::temp_dir().join(format!("howff-cpu-test-{}", std::process::id()));
        let policy = cpufreq(&root).join("policy0");
        fs::create_dir_all(&policy).unwrap();
        let max = policy.join("scaling_max_freq");
        let min = policy.join("scaling_min_freq");
        let governor = policy.join("scaling_governor");
        fs::write(&max, "1296000").unwrap();
        fs::write(&min, "408000").unwrap();
        fs::write(&governor, "interactive").unwrap();
        fs::write(
            policy.join("scaling_available_frequencies"),
            "816000 1296000 408000 600000 600000 1200000",
        )
        .unwrap();
        let mut control = CpuLimit::open(&root).unwrap();
        assert!(control.apply(Limit::Dim).unwrap());
        assert_eq!(read_number(&max).unwrap(), 600000);
        control.apply(Limit::Dark).unwrap();
        assert_eq!(read_number(&max).unwrap(), 408000);
        fs::write(&max, "1200000").unwrap();
        control.apply(Limit::Normal).unwrap();
        assert_eq!(read_number(&max).unwrap(), 1200000);

        let cooling = root.join("sys/class/thermal/cooling_device0");
        fs::create_dir_all(&cooling).unwrap();
        fs::write(cooling.join("type"), "thermal-cpufreq-0").unwrap();
        fs::write(cooling.join("cur_state"), "1").unwrap();
        assert!(!control.apply(Limit::Dim).unwrap());
        assert_eq!(read_number(&max).unwrap(), 1200000);
        assert!(!journal(&root).exists());
        fs::write(cooling.join("cur_state"), "0").unwrap();
        assert!(control.apply(Limit::Dim).unwrap());
        let owner = journal(&root);
        let mut lease: Lease = serde_json::from_slice(&fs::read(&owner).unwrap()).unwrap();
        lease.pid = 99999;
        fs::write(&owner, serde_json::to_vec(&lease).unwrap()).unwrap();
        let live_owner = root.join("proc/99999");
        fs::create_dir_all(&live_owner).unwrap();
        recover(&root).unwrap();
        assert_eq!(read_number(&max).unwrap(), 600000);
        fs::remove_dir(&live_owner).unwrap();
        recover(&root).unwrap();
        assert!(!owner.exists());
        assert_eq!(read_number(&max).unwrap(), 1200000);
        assert_eq!(read_number(&min).unwrap(), 408000);
        assert_eq!(fs::read_to_string(governor).unwrap(), "interactive");
        drop(control);
        fs::remove_dir_all(root).unwrap();
    }
}
