use crate::{error, AppError};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};

const REGISTRY: &str = "https://open-vsx.org";
const MAX_VSIX_BYTES: usize = 100 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(rename = "totalSize")]
    total_size: usize,
    extensions: Vec<RegistryExtension>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RegistryExtension {
    namespace: String,
    name: String,
    version: String,
    display_name: Option<String>,
    description: Option<String>,
    verified: Option<bool>,
    download_count: Option<u64>,
    average_rating: Option<f64>,
    deprecated: Option<bool>,
    files: RegistryFiles,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct RegistryFiles {
    icon: Option<String>,
    download: Option<String>,
    sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct VersionDetail {
    files: RegistryFiles,
    #[serde(default)]
    downloads: std::collections::HashMap<String, String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceExtensionDto {
    pub id: String,
    pub namespace: String,
    pub name: String,
    pub version: String,
    pub display_name: String,
    pub description: String,
    pub verified: bool,
    pub download_count: u64,
    pub average_rating: Option<f64>,
    pub deprecated: bool,
    pub icon_url: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceSearchDto {
    pub total_size: usize,
    pub extensions: Vec<MarketplaceExtensionDto>,
}

fn client() -> Result<reqwest::Client, AppError> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("Atom-Tauri/0.1")
        .build()
        .map_err(|e| error("MARKETPLACE_CLIENT_FAILED", e))
}

fn host_target_platform() -> &'static str {
    if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "win32-x64"
    } else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
        "win32-arm64"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "darwin-x64"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "darwin-arm64"
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        "linux-x64"
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        "linux-arm64"
    } else if cfg!(all(target_os = "linux", target_arch = "arm")) {
        "linux-armhf"
    } else {
        "universal"
    }
}

pub async fn search(query: &str, category: Option<&str>) -> Result<MarketplaceSearchDto, AppError> {
    let query = query.trim();
    if query.len() > 200 {
        return Err(error(
            "MARKETPLACE_QUERY_TOO_LONG",
            "Search is limited to 200 characters",
        ));
    }
    let mut parameters = vec![("query", query), ("size", "30")];
    if let Some(category) = category {
        parameters.push(("category", category));
    }
    let response = client()?
        .get(format!("{REGISTRY}/api/-/search"))
        .query(&parameters)
        .send()
        .await
        .map_err(|e| error("MARKETPLACE_SEARCH_FAILED", e))?
        .error_for_status()
        .map_err(|e| error("MARKETPLACE_SEARCH_FAILED", e))?
        .json::<SearchResponse>()
        .await
        .map_err(|e| error("MARKETPLACE_RESPONSE_INVALID", e))?;
    Ok(MarketplaceSearchDto {
        total_size: response.total_size,
        extensions: response
            .extensions
            .into_iter()
            .map(|item| MarketplaceExtensionDto {
                id: format!("{}.{}", item.namespace, item.name),
                namespace: item.namespace,
                name: item.name,
                version: item.version,
                display_name: item.display_name.unwrap_or_else(|| "Extension".into()),
                description: item.description.unwrap_or_default(),
                verified: item.verified.unwrap_or(false),
                download_count: item.download_count.unwrap_or(0),
                average_rating: item.average_rating,
                deprecated: item.deprecated.unwrap_or(false),
                icon_url: item.files.icon,
            })
            .collect(),
    })
}

/// Resolve platform-correct download + optional sha256 URLs from Open VSX metadata.
async fn resolve_download_urls(
    client: &reqwest::Client,
    namespace: &str,
    name: &str,
    version: &str,
) -> Result<(String, Option<String>), AppError> {
    let platform = host_target_platform();

    // Prefer platform-specific metadata when available (native binaries, etc.).
    let platform_url = format!("{REGISTRY}/api/{namespace}/{name}/{platform}/{version}");
    let universal_url = format!("{REGISTRY}/api/{namespace}/{name}/{version}");

    let detail = match client.get(&platform_url).send().await {
        Ok(response) if response.status().is_success() => response
            .json::<VersionDetail>()
            .await
            .map_err(|e| error("MARKETPLACE_RESPONSE_INVALID", e))?,
        _ => {
            let response = client
                .get(&universal_url)
                .send()
                .await
                .map_err(|e| error("MARKETPLACE_METADATA_FAILED", e))?
                .error_for_status()
                .map_err(|e| error("MARKETPLACE_METADATA_FAILED", e))?;
            response
                .json::<VersionDetail>()
                .await
                .map_err(|e| error("MARKETPLACE_RESPONSE_INVALID", e))?
        }
    };

    // Prefer host platform VSIX from downloads map, then files.download.
    let download = detail
        .downloads
        .get(platform)
        .cloned()
        .or_else(|| detail.files.download.clone())
        .or_else(|| {
            // Some packages only expose a universal artifact with the legacy URL shape.
            Some(format!(
                "{REGISTRY}/api/{namespace}/{name}/{version}/file/{namespace}.{name}-{version}.vsix"
            ))
        })
        .ok_or_else(|| {
            error(
                "MARKETPLACE_DOWNLOAD_MISSING",
                "Registry did not provide a download URL for this platform",
            )
        })?;

    Ok((download, detail.files.sha256))
}

pub async fn install(
    namespace: &str,
    name: &str,
    version: &str,
    store: &Path,
) -> Result<String, AppError> {
    for value in [namespace, name, version] {
        if value.is_empty()
            || !value
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        {
            return Err(error(
                "MARKETPLACE_ID_INVALID",
                "Extension identity contains invalid characters",
            ));
        }
    }

    let client = client()?;
    let (download_url, sha256_url) =
        resolve_download_urls(&client, namespace, name, version).await?;

    // Hash is optional: many platform packages 404 the legacy .sha256 URL.
    let expected = if let Some(hash_url) = sha256_url {
        match client.get(&hash_url).send().await {
            Ok(response) if response.status().is_success() => {
                let text = response
                    .text()
                    .await
                    .map_err(|e| error("MARKETPLACE_HASH_FAILED", e))?;
                // Accept "deadbeef" or "deadbeef  filename"
                Some(
                    text.split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_ascii_lowercase(),
                )
            }
            _ => None,
        }
    } else {
        None
    };

    let response = client
        .get(&download_url)
        .send()
        .await
        .map_err(|e| error("MARKETPLACE_DOWNLOAD_FAILED", e))?
        .error_for_status()
        .map_err(|e| error("MARKETPLACE_DOWNLOAD_FAILED", e))?;
    if response
        .content_length()
        .is_some_and(|length| length > MAX_VSIX_BYTES as u64)
    {
        return Err(error(
            "MARKETPLACE_PACKAGE_TOO_LARGE",
            "Registry package exceeds 100 MB",
        ));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|e| error("MARKETPLACE_DOWNLOAD_FAILED", e))?;
    if bytes.len() > MAX_VSIX_BYTES {
        return Err(error(
            "MARKETPLACE_PACKAGE_TOO_LARGE",
            "Registry package exceeds 100 MB",
        ));
    }
    if let Some(expected) = expected {
        if !expected.is_empty() {
            let actual = format!("{:x}", Sha256::digest(&bytes));
            if actual != expected {
                return Err(error(
                    "MARKETPLACE_HASH_MISMATCH",
                    "Downloaded package checksum did not match the registry",
                ));
            }
        }
    }

    fs::create_dir_all(store).map_err(|e| error("EXTENSION_STORE_CREATE_FAILED", e))?;
    let temporary = store.join(format!(".download-{namespace}.{name}-{version}.vsix"));
    fs::write(&temporary, &bytes).map_err(|e| error("MARKETPLACE_DOWNLOAD_WRITE_FAILED", e))?;
    let result = super::vsix::install(&temporary, store);
    let _ = fs::remove_file(temporary);
    result
}
