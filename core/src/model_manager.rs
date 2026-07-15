use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

#[derive(Deserialize, Clone)]
pub struct ModelEntry {
    pub id: String,
    pub version: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
    pub tier: String,
    pub dest: String,
}

#[derive(Deserialize, Clone)]
pub struct ModelRegistry {
    pub models: Vec<ModelEntry>,
}

impl ModelRegistry {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())
    }

    pub fn entries_for_tier(&self, tier: &str) -> Vec<&ModelEntry> {
        self.models
            .iter()
            .filter(|m| m.tier == tier || m.tier == "shared")
            .collect()
    }
}

#[derive(Default, Clone)]
pub struct DownloadProgress {
    pub received: u64,
    pub total: u64,
    pub done: bool,
    pub error: Option<String>,
}

pub struct DownloadHandle {
    progress: Arc<Mutex<DownloadProgress>>,
    worker: Option<JoinHandle<()>>,
}

impl DownloadHandle {
    pub fn progress(&self) -> DownloadProgress {
        self.progress.lock().map(|p| p.clone()).unwrap_or_default()
    }

    pub fn wait(mut self) -> Result<(), String> {
        if let Some(worker) = self.worker.take() {
            worker.join().map_err(|_| "download thread panicked")?;
        }
        let progress = self.progress();
        match progress.error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

pub struct ModelManager {
    registry: ModelRegistry,
    storage_dir: PathBuf,
}

impl ModelManager {
    pub fn new(registry: ModelRegistry, storage_dir: PathBuf) -> Self {
        Self {
            registry,
            storage_dir,
        }
    }

    pub fn missing_for_tier(&self, tier: &str) -> Vec<ModelEntry> {
        self.registry
            .entries_for_tier(tier)
            .into_iter()
            .filter(|m| !self.storage_dir.join(&m.dest).exists())
            .cloned()
            .collect()
    }

    pub fn download(&self, entries: Vec<ModelEntry>) -> DownloadHandle {
        let progress = Arc::new(Mutex::new(DownloadProgress {
            total: entries.iter().map(|e| e.size).sum(),
            ..Default::default()
        }));
        let storage_dir = self.storage_dir.clone();
        let shared = progress.clone();
        let worker = std::thread::spawn(move || {
            for entry in entries {
                if let Err(error) = fetch_entry(&storage_dir, &entry, &shared) {
                    if let Ok(mut p) = shared.lock() {
                        p.error = Some(error);
                        p.done = true;
                    }
                    return;
                }
            }
            if let Ok(mut p) = shared.lock() {
                p.done = true;
            }
        });
        DownloadHandle {
            progress,
            worker: Some(worker),
        }
    }

    pub fn select_tier(total_ram_bytes: u64, accelerated: bool, requested: Option<&str>) -> String {
        if let Some(tier) = requested {
            return tier.to_string();
        }
        if total_ram_bytes < 3 * 1024 * 1024 * 1024 || !accelerated {
            "tiny".to_string()
        } else {
            "base".to_string()
        }
    }

    pub fn system_ram_bytes() -> u64 {
        let mut system = sysinfo::System::new();
        system.refresh_memory();
        system.total_memory()
    }
}

fn fetch_entry(
    storage_dir: &Path,
    entry: &ModelEntry,
    progress: &Arc<Mutex<DownloadProgress>>,
) -> Result<(), String> {
    let dest = storage_dir.join(&entry.dest);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let part = dest.with_extension("part");
    let mut offset = part.metadata().map(|m| m.len()).unwrap_or(0);
    if offset > entry.size {
        fs::remove_file(&part).ok();
        offset = 0;
    }

    let mut request = ureq::get(&entry.url);
    if offset > 0 {
        request = request.set("Range", &format!("bytes={offset}-"));
    }
    let response = request.call().map_err(|e| e.to_string())?;
    if offset > 0 && response.status() != 206 {
        offset = 0;
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(offset > 0)
        .write(true)
        .truncate(offset == 0)
        .open(&part)
        .map_err(|e| e.to_string())?;
    let mut reader = response.into_reader();
    let mut buffer = [0u8; 65536];
    let mut received = offset;
    loop {
        let n = reader.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        received += n as u64;
        if let Ok(mut p) = progress.lock() {
            p.received = received;
        }
    }
    drop(file);

    let digest = sha256_file(&part)?;
    if digest != entry.sha256 {
        fs::remove_file(&part).ok();
        return Err(format!(
            "sha256 mismatch for {}: expected {} got {digest}",
            entry.id, entry.sha256
        ));
    }
    fs::rename(&part, &dest).map_err(|e| e.to_string())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        let n = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_selection_rules() {
        let gb = 1024 * 1024 * 1024;
        assert_eq!(ModelManager::select_tier(2 * gb, true, None), "tiny");
        assert_eq!(ModelManager::select_tier(8 * gb, false, None), "tiny");
        assert_eq!(ModelManager::select_tier(8 * gb, true, None), "base");
        assert_eq!(
            ModelManager::select_tier(2 * gb, false, Some("base")),
            "base"
        );
    }

    #[test]
    fn sha256_of_known_content() {
        let path = std::env::temp_dir().join("xvoice_sha_test.bin");
        fs::write(&path, b"xvoice").unwrap();
        assert_eq!(
            sha256_file(&path).unwrap(),
            "cb4e02a675118f0a6ac45c01e243b1ea772ad57e95147dd1fd161dafaaadca8f"
        );
    }
}
