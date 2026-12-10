use std::{
    collections::BTreeSet,
    fs,
    io::Read,
    path::{Component, Path, PathBuf},
};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    cli::{CreateArgs, ProjectArgs},
    mpkg,
};

const FORMAT_VERSION: u32 = 1;

/// Install roots accepted for `kind = "binary"` projects. The signature
/// service additionally knows `/system/services/`, but the project format
/// documented in `docs/development/app-distribution.md` does not expose it.
const BINARY_INSTALL_ROOTS: &[&str] = &[
    "/bin/",
    "/libraries/",
    "/binary/services/",
    "/binary/resources/",
];

const APPLICATION_INSTALL_ROOT: &str = "/applications/";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectConfig {
    format: u32,
    package: PackageConfig,
    #[serde(default)]
    build: Option<BuildConfig>,
    #[serde(default)]
    payload: Vec<PayloadConfig>,
    #[serde(default)]
    release: Option<ReleaseConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PackageConfig {
    id: String,
    name: String,
    version: String,
    vendor: String,
    kind: PackageKind,
    architecture: String,
    abi: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum PackageKind {
    Binary,
    Application,
}

impl PackageKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Binary => "binary",
            Self::Application => "application",
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct BuildConfig {
    source: String,
    output: String,
    command: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PayloadConfig {
    source: String,
    path: String,
    #[serde(deserialize_with = "deserialize_mode")]
    mode: u32,
    #[serde(default)]
    binary: bool,
    /// `[[binary]].kind` for `binary = true` payloads. Defaults to application.
    #[serde(default)]
    kind: Option<String>,
    #[serde(default)]
    requires: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReleaseConfig {
    repository: String,
    tag: String,
    asset: String,
    #[serde(default)]
    min_os_version: Option<String>,
}

fn deserialize_mode<'de, D>(deserializer: D) -> std::result::Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum RawMode {
        String(String),
        Integer(i64),
    }

    let raw = RawMode::deserialize(deserializer)?;
    let text = match raw {
        RawMode::String(value) => value,
        RawMode::Integer(value) => {
            if value < 0 {
                return Err(serde::de::Error::custom("mode must not be negative"));
            }
            value.to_string()
        }
    };
    let mode = u32::from_str_radix(&text, 8)
        .map_err(|_| serde::de::Error::custom(format!("mode is not octal: {text}")))?;
    if mode > 0o777 {
        return Err(serde::de::Error::custom(format!(
            "mode {text} exceeds 0o777; setuid, setgid and sticky bits are not supported"
        )));
    }
    if mode == 0 {
        return Err(serde::de::Error::custom(
            "mode must not be 0o000; the signature service rejects it",
        ));
    }
    Ok(mode)
}

#[derive(Serialize)]
struct GeneratedManifest {
    format: u32,
    package: GeneratedPackage,
    #[serde(skip_serializing_if = "Option::is_none")]
    application: Option<GeneratedApplication>,
    file: Vec<GeneratedFile>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    binary: Vec<GeneratedBinary>,
}

#[derive(Serialize)]
struct GeneratedPackage {
    id: String,
    name: String,
    version: String,
    vendor: String,
    kind: String,
    architecture: String,
    abi: String,
}

#[derive(Serialize)]
struct GeneratedApplication {
    entry: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    icon: Option<String>,
}

#[derive(Serialize)]
struct GeneratedFile {
    id: String,
    path: String,
    digest: String,
    size: u64,
    mode: String,
}

#[derive(Serialize)]
struct GeneratedBinary {
    path: String,
    file: String,
    kind: String,
    requires: Vec<String>,
}

struct PreparedProject {
    manifest: Vec<u8>,
    entries: Vec<PreparedEntry>,
}

struct PreparedEntry {
    source: PathBuf,
    container_path: PathBuf,
    digest: String,
    size: u64,
}

pub fn project(args: ProjectArgs) -> Result<()> {
    let config_path = &args.config;
    let project_dir = config_path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let text = fs::read_to_string(config_path)
        .with_context(|| format!("failed to read {}", config_path.display()))?;
    let config: ProjectConfig = toml::from_str(&text)
        .with_context(|| format!("failed to parse {}", config_path.display()))?;
    let prepared = prepare(&config, project_dir)?;

    let staging = tempfile::tempdir().context("failed to create staging directory")?;
    let payload_dir = staging.path().join("payload");
    for entry in &prepared.entries {
        let destination = payload_dir.join(&entry.container_path);
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("failed to create {}", parent.display()))?;
        }
        fs::copy(&entry.source, &destination).with_context(|| {
            format!(
                "failed to copy {} to {}",
                entry.source.display(),
                destination.display()
            )
        })?;
        let (copied_digest, copied_size) = sha256_file(&destination)
            .with_context(|| format!("failed to hash {}", destination.display()))?;
        if copied_digest != entry.digest || copied_size != entry.size {
            bail!(
                "payload changed while packaging: {}",
                entry.source.display()
            );
        }
    }
    let manifest_path = staging.path().join("manifest.toml");
    fs::write(&manifest_path, &prepared.manifest)
        .with_context(|| format!("failed to write {}", manifest_path.display()))?;

    // The MPKG writer creates a temporary file next to the output, so a bare
    // file name needs an explicit current-directory parent.
    let has_parent = match args.output.parent() {
        Some(parent) => !parent.as_os_str().is_empty(),
        None => false,
    };
    let output = if has_parent {
        args.output
    } else {
        Path::new(".").join(&args.output)
    };
    mpkg::create(CreateArgs {
        manifest: manifest_path,
        payload: payload_dir,
        output,
        force: args.force,
    })?;

    println!("package: {}", config.package.id);
    println!("version: {}", config.package.version);
    println!("kind: {}", config.package.kind.as_str());
    Ok(())
}

fn prepare(config: &ProjectConfig, project_dir: &Path) -> Result<PreparedProject> {
    if config.format != FORMAT_VERSION {
        bail!(
            "unsupported project format: {} (expected {FORMAT_VERSION})",
            config.format
        );
    }
    validate_package(&config.package)?;
    if let Some(build) = &config.build {
        validate_build(build)?;
    }
    if let Some(release) = &config.release {
        validate_release(release)?;
    }
    if config.payload.is_empty() {
        bail!("project must declare at least one [[payload]]");
    }

    let mut entries = Vec::new();
    let mut files = Vec::new();
    let mut binaries = Vec::new();
    let mut install_paths = BTreeSet::new();
    let mut container_paths = BTreeSet::new();
    let mut entry_relative = None;
    let mut icon = None;
    let canonical_project_dir = fs::canonicalize(project_dir)
        .with_context(|| format!("failed to resolve {}", project_dir.display()))?;

    for (index, payload) in config.payload.iter().enumerate() {
        let install_path = validate_install_path(&payload.path, config.package.kind)?;
        if !install_paths.insert(install_path.clone()) {
            bail!("duplicate payload path: {install_path}");
        }
        let source = resolve_source(project_dir, &payload.source)?;
        let metadata = fs::symlink_metadata(&source)
            .with_context(|| format!("failed to inspect payload source {}", source.display()))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            bail!(
                "payload source must be a regular file: {}",
                source.display()
            );
        }
        let canonical_source = fs::canonicalize(&source)
            .with_context(|| format!("failed to resolve {}", source.display()))?;
        if !canonical_source.starts_with(&canonical_project_dir) {
            bail!(
                "payload.source escapes the project directory: {}",
                payload.source
            );
        }
        let (digest, size) = sha256_file(&source)?;
        let container_path =
            container_path(config.package.kind, &config.package.name, &install_path)?;
        if !container_paths.insert(container_path.clone()) {
            bail!("duplicate MPKG payload path: {}", container_path.display());
        }
        let bundle_relative = if config.package.kind == PackageKind::Application {
            Some(
                container_path
                    .strip_prefix("bundle")
                    .context("application payload is not inside the bundle")?
                    .to_str()
                    .ok_or_else(|| anyhow!("application payload path is not UTF-8"))?
                    .trim_start_matches('/')
                    .to_string(),
            )
        } else {
            None
        };

        let file_id = format!("payload-{}", index + 1);
        files.push(GeneratedFile {
            id: file_id.clone(),
            path: manifest_file_path(&install_path, bundle_relative.as_deref())?,
            digest: format!("sha256:{digest}"),
            size,
            mode: format!("{:04o}", payload.mode),
        });

        if payload.binary {
            for capability in &payload.requires {
                validate_capability(capability)?;
            }
            let binary_kind = payload.kind.as_deref().unwrap_or("application");
            validate_binary_kind(binary_kind)?;
            binaries.push(GeneratedBinary {
                path: install_path.clone(),
                file: file_id,
                kind: binary_kind.to_string(),
                requires: payload.requires.clone(),
            });
            if config.package.kind == PackageKind::Application && entry_relative.is_none() {
                entry_relative = bundle_relative.clone();
            }
        } else if !payload.requires.is_empty() {
            bail!("payload.requires is only valid when binary = true: {install_path}");
        } else if payload.kind.is_some() {
            bail!("payload.kind is only valid when binary = true: {install_path}");
        }

        if bundle_relative.as_deref() == Some("appicon.png") {
            icon = Some(String::from("appicon.png"));
        }
        entries.push(PreparedEntry {
            source,
            container_path,
            digest,
            size,
        });
    }

    reject_nested_paths(&container_paths)?;

    let application = match config.package.kind {
        PackageKind::Application => Some(GeneratedApplication {
            entry: entry_relative.ok_or_else(|| {
                anyhow!("application project must mark its entry payload with binary = true")
            })?,
            icon,
        }),
        PackageKind::Binary => None,
    };

    let manifest = GeneratedManifest {
        format: FORMAT_VERSION,
        package: GeneratedPackage {
            id: config.package.id.clone(),
            name: config.package.name.clone(),
            version: config.package.version.clone(),
            vendor: config.package.vendor.clone(),
            kind: config.package.kind.as_str().to_string(),
            architecture: config.package.architecture.clone(),
            abi: config.package.abi.clone(),
        },
        application,
        file: files,
        binary: binaries,
    };
    let manifest = toml::to_string_pretty(&manifest)
        .context("failed to serialize manifest.toml")?
        .into_bytes();

    Ok(PreparedProject { manifest, entries })
}

fn validate_package(package: &PackageConfig) -> Result<()> {
    validate_package_id(&package.id)?;
    validate_bundle_name(&package.name)?;
    validate_version(&package.version)?;
    if package.vendor.trim().is_empty() {
        bail!("package.vendor must not be empty");
    }
    validate_token("package.architecture", &package.architecture, "-_")?;
    validate_token("package.abi", &package.abi, "._-")?;
    Ok(())
}

fn validate_package_id(id: &str) -> Result<()> {
    if id.is_empty() || id.len() > 255 || !id.is_ascii() {
        bail!("package.id must be 1 to 255 ASCII bytes");
    }
    if id.bytes().any(|byte| byte.is_ascii_uppercase()) {
        bail!("package.id must use lowercase ASCII: {id}");
    }
    let segments = id.split('.').collect::<Vec<_>>();
    if segments.len() < 2 {
        bail!("package.id must contain at least two dot-separated segments: {id}");
    }
    for segment in segments {
        if segment.is_empty() {
            bail!("package.id must not contain empty segments: {id}");
        }
        if !segment
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            bail!("package.id segments may only contain a-z, 0-9 and '-': {id}");
        }
        if segment.starts_with('-') || segment.ends_with('-') {
            bail!("package.id segments must not start or end with '-': {id}");
        }
    }
    Ok(())
}

fn validate_bundle_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 64 || matches!(name, "." | "..") {
        bail!("package.name is invalid");
    }
    if name
        .bytes()
        .any(|byte| byte == b'/' || byte == b'\\' || byte == 0 || byte.is_ascii_control())
    {
        bail!("package.name contains invalid characters");
    }
    Ok(())
}

fn validate_version(version: &str) -> Result<()> {
    if version.is_empty() || version.len() > 128 {
        bail!("package.version is invalid");
    }
    if !version
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'+' | b'_'))
    {
        bail!(
            "package.version may only contain ASCII letters, digits, '.', '-', '+' and '_': {version}"
        );
    }
    if version == "." || version == ".." || version.contains("..") {
        bail!("package.version is invalid: {version}");
    }
    Ok(())
}

fn validate_token(name: &str, value: &str, extra: &str) -> Result<()> {
    if value.is_empty() || value.len() > 64 {
        bail!("{name} is invalid");
    }
    if !value.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || extra.as_bytes().contains(&byte)
    }) {
        bail!("{name} contains invalid characters: {value}");
    }
    Ok(())
}

fn validate_build(build: &BuildConfig) -> Result<()> {
    validate_relative_path("build.source", &build.source)?;
    validate_relative_path("build.output", &build.output)?;
    if build.command.is_empty() {
        bail!("build.command must not be empty");
    }
    if build.command.iter().any(|part| part.is_empty()) {
        bail!("build.command entries must not be empty");
    }
    Ok(())
}

fn validate_release(release: &ReleaseConfig) -> Result<()> {
    let mut parts = release.repository.split('/');
    let owner = parts.next().unwrap_or_default();
    let repository = parts.next().unwrap_or_default();
    if owner.is_empty()
        || repository.is_empty()
        || parts.next().is_some()
        || release.repository.chars().any(char::is_whitespace)
    {
        bail!(
            "release.repository must be owner/repository: {}",
            release.repository
        );
    }
    for (name, value) in [
        ("release.tag", &release.tag),
        ("release.asset", &release.asset),
    ] {
        if value.is_empty() || value.contains('/') || value.contains('\\') || value.contains('\0') {
            bail!("{name} is invalid: {value}");
        }
    }
    if !release.asset.ends_with(".mpkg") {
        bail!("release.asset must end with .mpkg: {}", release.asset);
    }
    if let Some(min_os_version) = &release.min_os_version {
        validate_version(min_os_version)
            .with_context(|| format!("release.min_os_version is invalid: {min_os_version}"))?;
    }
    Ok(())
}

fn validate_install_path(path: &str, kind: PackageKind) -> Result<String> {
    if path.is_empty()
        || !path.starts_with('/')
        || path.ends_with('/')
        || path.contains("//")
        || path.contains('\\')
        || path.as_bytes().contains(&0)
        || path
            .split('/')
            .skip(1)
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
    {
        bail!("payload.path must be a normalized absolute path: {path}");
    }
    match kind {
        PackageKind::Binary => {
            if !BINARY_INSTALL_ROOTS
                .iter()
                .any(|root| path.starts_with(*root))
            {
                bail!(
                    "payload.path is outside the binary install roots ({BINARY_INSTALL_ROOTS:?}): {path}"
                );
            }
        }
        PackageKind::Application => {
            if !path.starts_with(APPLICATION_INSTALL_ROOT) {
                bail!("application payload.path must be under {APPLICATION_INSTALL_ROOT}: {path}");
            }
        }
    }
    Ok(path.to_string())
}

fn container_path(kind: PackageKind, package_name: &str, install_path: &str) -> Result<PathBuf> {
    match kind {
        PackageKind::Binary => Ok(PathBuf::from("root").join(install_path.trim_start_matches('/'))),
        PackageKind::Application => {
            let prefix = format!("{APPLICATION_INSTALL_ROOT}{package_name}.app/");
            let relative = install_path.strip_prefix(&prefix).ok_or_else(|| {
                anyhow!("application payload.path must start with {prefix}: {install_path}")
            })?;
            if relative.is_empty() {
                bail!("application payload.path must name a file: {install_path}");
            }
            Ok(PathBuf::from("bundle").join(relative))
        }
    }
}

fn manifest_file_path(install_path: &str, bundle_relative: Option<&str>) -> Result<String> {
    if install_path.starts_with("/bin/") {
        return Ok(format!(
            "$/{install_path}",
            install_path = &install_path["/bin/".len()..]
        ));
    }
    match bundle_relative {
        Some(relative) => Ok(format!("$/{relative}")),
        None => Ok(install_path.to_string()),
    }
}

fn resolve_source(project_dir: &Path, source: &str) -> Result<PathBuf> {
    validate_relative_path("payload.source", source)?;
    Ok(project_dir.join(source))
}

fn validate_relative_path(name: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        bail!("{name} must not be empty");
    }
    let path = Path::new(value);
    if path.is_absolute() {
        bail!("{name} must be relative: {value}");
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        bail!("{name} must stay within the project directory: {value}");
    }
    Ok(())
}

fn validate_binary_kind(kind: &str) -> Result<()> {
    // `builtin_bind` consumes `kind = "library"`; every other executable
    // binary is declared as `application`. No consumer validates a
    // `service` kind yet, so do not accept it until one does.
    if !matches!(kind, "application" | "library") {
        bail!("payload.kind must be one of application, library: {kind}");
    }
    Ok(())
}

fn validate_capability(value: &str) -> Result<()> {
    if value.is_empty()
        || value.len() > 128
        || !value.is_ascii()
        || value
            .bytes()
            .any(|byte| byte.is_ascii_control() || byte == b' ')
    {
        bail!("invalid capability name: {value:?}");
    }
    Ok(())
}

fn reject_nested_paths(paths: &BTreeSet<PathBuf>) -> Result<()> {
    for path in paths {
        let mut ancestor = path.parent();
        while let Some(parent) = ancestor {
            if paths.iter().any(|candidate| candidate.as_path() == parent) {
                bail!(
                    "payload path is both a file and a directory: {}",
                    parent.display()
                );
            }
            ancestor = parent.parent();
        }
    }
    Ok(())
}

fn sha256_file(path: &Path) -> Result<(String, u64)> {
    let mut file =
        fs::File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut size = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("failed to read {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size += u64::try_from(read).context("payload is too large")?;
    }
    Ok((hex(&hasher.finalize()), size))
}

fn hex(bytes: &[u8]) -> String {
    const TABLE: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(TABLE[(byte >> 4) as usize] as char);
        output.push(TABLE[(byte & 0x0f) as usize] as char);
    }
    output
}
