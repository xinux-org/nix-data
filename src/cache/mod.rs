use std::{collections::HashMap, io::Read};

use anyhow::{Context, ensure};
use bytes::Bytes;
use ijson::IString;
use reqwest::{
    Client,
    header::{self, HeaderMap, HeaderValue},
};
use serde::{Deserialize, Serialize};
use tokio::{fs::File, io::AsyncWriteExt};

/// Cache and determine packages installed on legacy NixOS and with `nix-env`
pub mod channel;
/// Cache and determine packages installed on flakes enabled NixOS
pub mod flakes;
/// Cache latest NixOS `packages.json` and `options.json`
pub mod nixos;
/// Nixpkgs cache on non-NixOS
pub mod nonnixos;
/// Cache and determine packages installed with `nix profile`
pub mod profile;

#[derive(Debug, Deserialize)]
struct NixPkgList {
    packages: HashMap<String, NixPkg>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct NixPkg {
    pname: IString,
    version: IString,
}

pub(crate) fn build_client() -> Client {
    let mut headers = HeaderMap::new();
    headers.append(
        header::USER_AGENT,
        HeaderValue::from_static("nix-data-xinux"),
    );

    Client::builder()
        .default_headers(headers)
        .build()
        .expect("Could not build reqwest client")
}

async fn download_bytes(client: &Client, url: &str) -> anyhow::Result<Bytes> {
    let response = client.get(url).send().await?;

    let octet_stream = "application/octet-stream";

    ensure!(response.status().is_success(), "Response is not success");

    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|header_value| header_value.to_str().ok())
        .unwrap_or_default();

    ensure!(content_type == octet_stream, "Response is not stream");

    let bytes = response
        .bytes()
        .await
        .context("Could not get bytes from response")?;

    Ok(bytes)
}

async fn decompress(bytes: Bytes) -> anyhow::Result<Vec<u8>> {
    let bytes = bytes.as_ref();

    let mut br = brotli::Decompressor::new(bytes, 4096);

    let mut buf: Vec<u8> = Vec::new();

    br.read_to_end(&mut buf)
        .context("Failed to decomress data")?;

    Ok(buf)
}

async fn save_to_file(buf: &[u8], path: &str) -> anyhow::Result<()> {
    File::create(path)
        .await
        .context("Failed to create file")?
        .write_all(buf)
        .await
        .context("Failed to write to file")?;

    Ok(())
}
