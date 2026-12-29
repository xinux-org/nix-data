use crate::{
    CACHEDIR,
    cache::{build_client, decompress, download_bytes, save_to_file},
};
use anyhow::{Result, anyhow};
use log::{debug, info};
use std::{fs, path::Path};

/// Downloads the latest `packages.json` for the system from the Nix cache and returns the path to an SQLite database `nonnixospkgs.db` which contains package data.
/// Mean for non-NixOS systems.
pub async fn nixpkgs() -> Result<String> {
    // If cache directory doesn't exist, create it
    if !std::path::Path::new(&*CACHEDIR).exists() {
        std::fs::create_dir_all(&*CACHEDIR)?;
    }

    let path_db = format!("{}/nonnixospkgs.db", &*CACHEDIR);
    let path_ver = format!("{}/nonnixospkgs.ver", &*CACHEDIR);

    let client = build_client();

    let verurl = String::from(
        "https://git.oss.uzinfocom.uz/xinux/database/raw/branch/main/nixos-unstable/nixpkgs.ver",
    );
    debug!("Checking nixpkgs version");
    let resp = client.get(&verurl).send().await;
    let resp = if let Ok(r) = resp {
        r
    } else {
        // Internet connection failed
        // Check if we can use the old database
        if Path::new(&path_db).exists() {
            info!("Using old database");
            return Ok(path_db);
        } else {
            return Err(anyhow!("Could not find latest nixpkgs version"));
        }
    };
    let latestnixpkgsver = if resp.status().is_success() {
        resp.text().await?
    } else {
        return Err(anyhow!("Could not find latest nixpkgs version"));
    };
    debug!("Latest nixpkgs version: {}", latestnixpkgsver);

    let latestnixpkgsver = latestnixpkgsver
        .strip_prefix("nixos-")
        .unwrap_or(&latestnixpkgsver);
    info!("latestnixosver: {}", latestnixpkgsver);
    // Check if latest version is already downloaded
    if let Ok(prevver) = fs::read_to_string(&path_ver)
        && prevver == latestnixpkgsver
        && Path::new(&path_db).exists()
    {
        debug!("No new version of nixpkgs found");
        return Ok(path_db);
    }

    let url = String::from(
        "https://git.oss.uzinfocom.uz/xinux/database/raw/branch/main/nixos-unstable/nixpkgs.db.br",
    );
    debug!("Downloading nix-data database");

    let client = build_client();
    let bytes = download_bytes(&client, &url).await?;
    let buf = decompress(bytes).await?;
    save_to_file(&buf, &path_db).await?;

    Ok(path_db)
}
