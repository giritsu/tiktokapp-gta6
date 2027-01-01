//! Locating the Tinydroid binary and the TikTok package without touching game files.

use std::env;
use std::path::{Path, PathBuf};

pub const APP_LITE: u32 = 0;
pub const APP_REGULAR: u32 = 1;

const LITE_NAMES: [&str; 5] = [
    "tiktok-lite.apkm",
    "tiktok-lite.apk",
    "tiktok-lite.xapk",
    "tiktok-lite.apks",
    "tiktok-lite.apk+",
];
const REGULAR_NAMES: [&str; 5] = [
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

fn find_apk_in(data_dir: &Path, mod_dir: &Path, names: &[&str]) -> Option<PathBuf> {
    for dir in [data_dir, mod_dir] {
        for name in names {
            let path = dir.join(name);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}

pub fn find_apk(data_dir: &Path, mod_dir: &Path, app: u32) -> Option<PathBuf> {
    if let Some(path) = env_file("TIKTOK_APK") {
        return Some(path);
    }
    let names = if app == APP_REGULAR {
        &REGULAR_NAMES
    } else {
        &LITE_NAMES
    };
    find_apk_in(data_dir, mod_dir, names)
}

/// Accepted file names for the selected app, for the status screen.
pub fn apk_names(app: u32) -> &'static str {
    if app == APP_REGULAR {
        "tiktok.apk, tiktok.xapk, tiktok.apks, tiktok.apkm, tiktok.apk+"
    } else {
        "tiktok-lite.apkm, tiktok-lite.apk, tiktok-lite.xapk, tiktok-lite.apks, tiktok-lite.apk+"
    }
}

/// Chrome/Chromium bundled with the mod, for Tinydroid's in-app web pages.
pub fn find_browser(data_dir: &Path, mod_dir: &Path) -> Option<PathBuf> {
    if env::var_os("TINYDROID_BROWSER").is_some() {
        return None;
    }
    for dir in [data_dir, mod_dir] {
        for rel in [
            "browser/chrome-linux64/chrome",
            "browser/chrome/chrome",
            "browser/chrome",
        ] {
            let path = dir.join(rel);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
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
    fn selects_the_chosen_app_and_prefers_data_dir() {
        let root = temp_dir("apk");
        let data = root.join("data");
        let module = root.join("mod");
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("tiktok.apk"), b"mod").unwrap();
        assert_eq!(
            find_apk(&data, &module, APP_REGULAR),
            Some(module.join("tiktok.apk"))
        );
        assert_eq!(find_apk(&data, &module, APP_LITE), None);
        fs::write(data.join("tiktok-lite.apkm"), b"lite").unwrap();
        assert_eq!(
            find_apk(&data, &module, APP_LITE),
            Some(data.join("tiktok-lite.apkm"))
        );
        fs::write(data.join("tiktok.xapk"), b"data").unwrap();
        assert_eq!(
            find_apk(&data, &module, APP_REGULAR),
            Some(data.join("tiktok.xapk"))
        );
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
