//! Locating the Tinydroid binary and the TikTok package without touching game files.

use std::env;
use std::path::{Path, PathBuf};

const APK_NAMES: [&str; 5] = [
    "tiktok.apk",
    "tiktok.xapk",
    "tiktok.apks",
    "tiktok.apkm",
    "tiktok.apk+",
];

fn env_file(name: &str) -> Option<PathBuf> {
    let value = env::var_os(name)?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_file().then_some(path)
}

fn find_apk_in(data_dir: &Path, mod_dir: &Path) -> Option<PathBuf> {
    for dir in [data_dir, mod_dir] {
        for name in APK_NAMES {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

pub fn find_apk(data_dir: &Path, mod_dir: &Path) -> Option<PathBuf> {
    env_file("TIKTOK_APK").or_else(|| find_apk_in(data_dir, mod_dir))
}

pub fn find_tinydroid(data_dir: &Path, mod_dir: &Path) -> Option<PathBuf> {
    if let Some(path) = env_file("TINYDROID_BIN") {
        return Some(path);
    }
    for dir in [data_dir.join("tinydroid"), mod_dir.join("tinydroid")] {
        let path = dir.join("tinydroid");
        if path.is_file() {
            return Some(path);
        }
    }
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join("tinydroid"))
        .find(|candidate| candidate.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};

    static NEXT: AtomicU32 = AtomicU32::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = env::temp_dir().join(format!("tiktok-paths-{name}-{}-{id}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn data_dir_wins_over_mod_dir() {
        let root = temp_dir("apk");
        let data = root.join("data");
        let module = root.join("mod");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("tiktok.apk"), b"mod").unwrap();
        assert_eq!(find_apk_in(&data, &module), Some(module.join("tiktok.apk")));
        fs::write(data.join("tiktok.xapk"), b"data").unwrap();
        assert_eq!(find_apk_in(&data, &module), Some(data.join("tiktok.xapk")));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn tinydroid_folder_is_checked_before_path() {
        let root = temp_dir("bin");
        let data = root.join("data");
        let module = root.join("mod");
        let bin_dir = module.join("tinydroid");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&bin_dir).unwrap();
        let binary = bin_dir.join("tinydroid");
        fs::write(&binary, b"#!/bin/sh\n").unwrap();
        assert_eq!(find_tinydroid(&data, &module), Some(binary));
        let _ = fs::remove_dir_all(root);
    }
}
