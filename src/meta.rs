use std::io::Read;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use serde::Deserialize;

use crate::config::Config;
use crate::printtr;
use tr::tr;

/// AUR package-meta (v1, type=search) record. Field names mirror the AUR RPC
/// so the payload deserializes straight into `raur::Package` via `Into`.
/// We only need the subset used by search; unknown fields are ignored.
#[derive(Debug, Deserialize)]
pub struct MetaPackage {
    #[serde(rename = "ID")]
    pub id: u32,
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "PackageBaseID")]
    pub package_base_id: u32,
    #[serde(rename = "PackageBase")]
    pub package_base: String,
    #[serde(rename = "Version")]
    pub version: String,
    #[serde(rename = "Description")]
    pub description: Option<String>,
    #[serde(rename = "URL")]
    pub url: Option<String>,
    #[serde(rename = "NumVotes")]
    pub num_votes: u32,
    #[serde(rename = "Popularity")]
    pub popularity: f64,
    #[serde(rename = "OutOfDate")]
    pub out_of_date: Option<i64>,
    #[serde(rename = "Maintainer")]
    pub maintainer: Option<String>,
    #[serde(rename = "Submitter")]
    pub submitter: Option<String>,
    #[serde(rename = "FirstSubmitted")]
    pub first_submitted: i64,
    #[serde(rename = "LastModified")]
    pub last_modified: i64,
    #[serde(rename = "URLPath")]
    pub url_path: String,
}

impl From<MetaPackage> for raur::Package {
    fn from(p: MetaPackage) -> Self {
        raur::Package {
            id: p.id,
            name: p.name,
            package_base_id: p.package_base_id,
            package_base: p.package_base,
            version: p.version,
            description: p.description,
            url: p.url,
            num_votes: p.num_votes,
            popularity: p.popularity,
            out_of_date: p.out_of_date,
            maintainer: p.maintainer,
            submitter: p.submitter,
            first_submitted: p.first_submitted,
            last_modified: p.last_modified,
            url_path: p.url_path,
            // v1 (type=search) meta carries no dependency info; leave empty.
            // Offline search does not use these; dependency resolution still
            // hits the RPC when needed.
            groups: Vec::new(),
            depends: Vec::new(),
            make_depends: Vec::new(),
            opt_depends: Vec::new(),
            check_depends: Vec::new(),
            conflicts: Vec::new(),
            replaces: Vec::new(),
            provides: Vec::new(),
            license: Vec::new(),
            keywords: Vec::new(),
            co_maintainers: Vec::new(),
        }
    }
}

fn meta_url(config: &Config) -> Result<reqwest::Url> {
    Ok(config.aur_url.join("packages-meta-v1.json.gz")?)
}

fn meta_path(config: &Config) -> PathBuf {
    config.cache_dir.join("packages-meta-v1.json")
}

fn is_gzip(data: &[u8]) -> bool {
    data.len() >= 2 && data[0] == 0x1f && data[1] == 0x8b
}

/// Decode the response body into a JSON string. The AUR serves the .gz with
/// `Content-Encoding: gzip`, and reqwest (built with the `gzip` feature) may
/// transparently decompress it -- so the body can arrive either as raw gzip
/// bytes or already-decompressed JSON. Handle both, and tolerate double
/// gzip, by trying the plain body first and gunzipping when needed.
fn decode_body(data: &[u8]) -> Result<String> {
    // Already plain JSON/text (not gzip): use as-is.
    if !is_gzip(data) {
        return String::from_utf8(data.to_vec())
            .with_context(|| tr!("package meta is not valid utf-8"));
    }

    // Gunzip, following nested gzip layers just in case.
    let mut cur = data.to_vec();
    let mut out = String::new();
    for _ in 0..4 {
        out.clear();
        let mut decoder = GzDecoder::new(&*cur);
        decoder
            .read_to_string(&mut out)
            .with_context(|| tr!("failed to decode package meta"))?;
        if !is_gzip(out.as_bytes()) {
            break;
        }
        cur = out.as_bytes().to_vec();
    }
    Ok(out)
}

/// Manually download packages-meta-v1.json.gz, gunzip it and store the
/// decoded JSON on disk. Never called automatically; only from `--fetch-meta`.
pub async fn fetch_package_meta(config: &Config) -> Result<()> {
    let url = meta_url(config)?;

    // Use an explicit User-Agent: the AUR's edge policy rejects the default
    // reqwest UA (returns a 403 JSON body), which previously surfaced as an
    // opaque "expected value at line 1 column 1" parse error.
    let ver = option_env!("PARU_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    let client = reqwest::Client::builder()
        .user_agent(format!("paru/{}", ver))
        .build()?;

    let resp = client
        .get(url.clone())
        .send()
        .await
        .with_context(|| format!("get {}", url))?;
    let status = resp.status();
    ensure!(status.is_success(), "get {}: {}", url, status);

    let data = resp.bytes().await?;
    let json = decode_body(&data)?;

    // Sanity check: payload must be a JSON array. On failure, surface a
    // snippet of what we actually got so the cause is diagnosable.
    let parsed: Vec<MetaPackage> = match serde_json::from_str::<Vec<MetaPackage>>(&json) {
        Ok(v) => v,
        Err(e) => {
            let snippet: String = json.chars().take(200).collect();
            return Err(anyhow::anyhow!(e)).with_context(|| {
                format!("invalid package meta payload (status {status}); body starts with: {snippet:?}")
            });
        }
    };

    std::fs::create_dir_all(&config.cache_dir)?;
    std::fs::write(meta_path(config), json)?;

    printtr!(" fetched {} packages -> {}", parsed.len(), meta_path(config).display());
    Ok(())
}

fn cache_age_secs(path: &std::path::Path) -> Option<u64> {
    let meta = std::fs::metadata(path).ok()?;
    let mtime = meta.modified().ok()?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    let then = mtime.duration_since(UNIX_EPOCH).ok()?.as_secs();
    Some(now.saturating_sub(then))
}

/// Load the locally cached package meta. Returns an error (with a hint to run
/// `paru --fetch-meta`) when the cache is missing or older than the configured
/// max age. No network access happens here.
pub fn load_package_meta(config: &Config) -> Result<Vec<raur::Package>> {
    let path = meta_path(config);
    ensure!(
        path.exists(),
        tr!(
            "package meta cache not found; run 'paru --fetch-meta' first (CachePackageMeta)"
        )
    );

    if let Some(max) = config.cache_package_meta_max_age {
        if let Some(age) = cache_age_secs(&path) {
            ensure!(
                age <= max,
                tr!(
                    "package meta cache is stale ({}s old); run 'paru --fetch-meta' to refresh",
                    age
                )
            );
        }
    }

    let data = std::fs::read_to_string(&path)
        .with_context(|| tr!("failed to read package meta cache"))?;
    let pkgs: Vec<MetaPackage> =
        serde_json::from_str(&data).with_context(|| tr!("invalid package meta cache"))?;
    Ok(pkgs.into_iter().map(Into::into).collect())
}
