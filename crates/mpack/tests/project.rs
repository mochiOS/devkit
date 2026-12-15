use std::{
    fs,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Output},
};

use sha2::{Digest, Sha256};

struct Fixture {
    directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            directory: tempfile::tempdir().unwrap(),
        }
    }

    fn path(&self) -> &Path {
        self.directory.path()
    }

    fn write(&self, relative: &str, contents: &[u8]) -> PathBuf {
        let path = self.path().join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&path, contents).unwrap();
        path
    }

    fn config(&self, contents: &str) -> PathBuf {
        self.write("mochios-package.toml", contents.as_bytes())
    }

    fn run(&self, config: &Path, output: &Path, force: bool) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_mpack"));
        command
            .arg("project")
            .arg("--config")
            .arg(config)
            .arg("--output")
            .arg(output);
        if force {
            command.arg("--force");
        }
        command.output().unwrap()
    }
}

fn binary_config(payloads: &str) -> String {
    format!(
        r#"format = 1

[package]
id = "org.mochios.hello"
name = "hello"
version = "1.0.0"
vendor = "mochiOS Project"
kind = "binary"
architecture = "x86_64"
abi = "mochios-1"

{payloads}
"#
    )
}

fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
    assert_eq!(&bytes[..4], b"MPKG");
    assert_eq!(u16::from_le_bytes([bytes[4], bytes[5]]), 1);
    assert_eq!(u16::from_le_bytes([bytes[6], bytes[7]]), 0);
    assert_eq!(u16::from_le_bytes([bytes[8], bytes[9]]), 32);
    assert!(bytes[10..12].iter().all(|byte| *byte == 0));
    assert!(bytes[20..32].iter().all(|byte| *byte == 0));
    assert_eq!(
        u64::from_le_bytes(bytes[12..20].try_into().unwrap()) as usize,
        bytes.len() - 32
    );

    let mut archive = tar::Archive::new(Cursor::new(&bytes[32..]));
    archive
        .entries()
        .unwrap()
        .map(|entry| {
            let mut entry = entry.unwrap();
            let path = entry.path().unwrap().to_string_lossy().into_owned();
            let mut data = Vec::new();
            entry.read_to_end(&mut data).unwrap();
            (path, data)
        })
        .collect()
}

fn entry<'a>(entries: &'a [(String, Vec<u8>)], path: &str) -> &'a [u8] {
    entries
        .iter()
        .find(|(name, _)| name == path)
        .map(|(_, data)| data.as_slice())
        .unwrap_or_else(|| panic!("missing MPKG entry: {path}"))
}

fn manifest(entries: &[(String, Vec<u8>)]) -> toml::Value {
    toml::from_str(std::str::from_utf8(entry(entries, "manifest.toml")).unwrap()).unwrap()
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn assert_failure(output: &Output, needle: &str) {
    assert!(!output.status.success(), "mpack unexpectedly succeeded");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(needle),
        "stderr did not contain {needle:?}:\n{stderr}"
    );
}

#[test]
fn binary_project_generates_deterministic_mpkg() {
    let fixture = Fixture::new();
    let tool = b"tool-bytes";
    let library = b"library";
    fixture.write("tool.bin", tool);
    fixture.write("libtool.so", library);
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "tool.bin"
path = "/bin/hello"
mode = "0755"
binary = true
requires = ["process.basic"]

[[payload]]
source = "libtool.so"
path = "/libraries/libtool.so"
mode = "0644"

[release]
repository = "mochiOS/app-distribution-test"
tag = "v{version}"
asset = "{id}-{version}-{architecture}.mpkg"
min_os_version = "26.0.0"
"#,
    ));
    let first = fixture.path().join("first.mpkg");
    let second = fixture.path().join("second.mpkg");

    let output = fixture.run(&config, &first, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = fixture.run(&config, &second, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let first_bytes = fs::read(&first).unwrap();
    assert_eq!(first_bytes, fs::read(&second).unwrap());

    let archive = entries(&first_bytes);
    let paths = archive
        .iter()
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        vec![
            "manifest.toml".to_string(),
            "payload/root/bin/hello".to_string(),
            "payload/root/libraries/libtool.so".to_string(),
        ]
    );
    assert_eq!(entry(&archive, "payload/root/bin/hello"), tool);
    assert_eq!(
        entry(&archive, "payload/root/libraries/libtool.so"),
        library
    );

    let manifest = manifest(&archive);
    assert_eq!(manifest["format"].as_integer(), Some(1));
    assert_eq!(
        manifest["package"]["id"].as_str(),
        Some("org.mochios.hello")
    );
    assert_eq!(manifest["package"]["name"].as_str(), Some("hello"));
    assert_eq!(manifest["package"]["version"].as_str(), Some("1.0.0"));
    assert_eq!(manifest["package"]["kind"].as_str(), Some("binary"));
    assert_eq!(manifest["package"]["architecture"].as_str(), Some("x86_64"));
    assert_eq!(manifest["package"]["abi"].as_str(), Some("mochios-1"));

    let files = manifest["file"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    assert_eq!(files[0]["path"].as_str(), Some("$/hello"));
    let tool_digest = format!("sha256:{}", sha256_hex(tool));
    assert_eq!(files[0]["digest"].as_str(), Some(tool_digest.as_str()));
    assert_eq!(files[0]["size"].as_integer(), Some(tool.len() as i64));
    assert_eq!(files[0]["mode"].as_str(), Some("0755"));
    assert_eq!(files[1]["path"].as_str(), Some("/libraries/libtool.so"));
    assert_eq!(files[1]["mode"].as_str(), Some("0644"));

    let binaries = manifest["binary"].as_array().unwrap();
    assert_eq!(binaries.len(), 1);
    assert_eq!(binaries[0]["path"].as_str(), Some("/bin/hello"));
    assert_eq!(binaries[0]["file"].as_str(), files[0]["id"].as_str());
    assert_eq!(
        binaries[0]["requires"].as_array().unwrap()[0].as_str(),
        Some("process.basic")
    );
}

#[test]
fn application_project_uses_bundle_paths() {
    let fixture = Fixture::new();
    fixture.write("entry.elf", b"entry");
    fixture.write("appicon.png", b"icon");
    let config = fixture.config(
        r#"format = 1

[package]
id = "org.mochios.hello"
name = "Hello"
version = "1.0.0"
vendor = "mochiOS Project"
kind = "application"
architecture = "x86_64"
abi = "mochios-1"

[[payload]]
source = "entry.elf"
path = "/applications/Hello.app/entry.elf"
mode = "0755"
binary = true

[[payload]]
source = "appicon.png"
path = "/applications/Hello.app/appicon.png"
mode = "0644"
"#,
    );
    let output_path = fixture.path().join("hello.mpkg");

    let output = fixture.run(&config, &output_path, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let archive = entries(&fs::read(&output_path).unwrap());
    let paths = archive
        .iter()
        .map(|(path, _)| path.clone())
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        vec![
            "manifest.toml".to_string(),
            "payload/bundle/appicon.png".to_string(),
            "payload/bundle/entry.elf".to_string(),
        ]
    );

    let manifest = manifest(&archive);
    assert_eq!(manifest["package"]["kind"].as_str(), Some("application"));
    assert_eq!(manifest["application"]["entry"].as_str(), Some("entry.elf"));
    assert_eq!(
        manifest["application"]["icon"].as_str(),
        Some("appicon.png")
    );
    let files = manifest["file"].as_array().unwrap();
    assert_eq!(files[0]["path"].as_str(), Some("$/entry.elf"));
    assert_eq!(files[1]["path"].as_str(), Some("$/appicon.png"));
    let binaries = manifest["binary"].as_array().unwrap();
    assert_eq!(
        binaries[0]["path"].as_str(),
        Some("/applications/Hello.app/entry.elf")
    );
}

#[test]
fn payload_kind_is_emitted_for_binaries() {
    let fixture = Fixture::new();
    fixture.write("library", b"library");
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "library"
path = "/libraries/libhello.so"
mode = "0644"
binary = true
kind = "library"
requires = []
"#,
    ));
    let output_path = fixture.path().join("out.mpkg");

    let output = fixture.run(&config, &output_path, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let archive = entries(&fs::read(&output_path).unwrap());
    let manifest = manifest(&archive);
    let binaries = manifest["binary"].as_array().unwrap();
    assert_eq!(binaries[0]["kind"].as_str(), Some("library"));
}

#[test]
fn rejects_invalid_or_misplaced_payload_kind() {
    let fixture = Fixture::new();
    fixture.write("tool", b"tool");
    for kind in ["driver", "service"] {
        let invalid = fixture.config(&binary_config(&format!(
            r#"[[payload]]
source = "tool"
path = "/bin/hello"
mode = "0755"
binary = true
kind = "{kind}"
"#
        )));
        let output = fixture.run(&invalid, &fixture.path().join("invalid.mpkg"), false);
        assert_failure(&output, "payload.kind");
    }

    let misplaced = fixture.config(&binary_config(
        r#"[[payload]]
source = "tool"
path = "/bin/hello"
mode = "0755"
kind = "library"
"#,
    ));
    let output = fixture.run(&misplaced, &fixture.path().join("misplaced.mpkg"), false);
    assert_failure(&output, "only valid when binary = true");
}

#[test]
fn rejects_duplicate_payload_paths() {
    let fixture = Fixture::new();
    fixture.write("one", b"one");
    fixture.write("two", b"two");
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "one"
path = "/bin/hello"
mode = "0755"

[[payload]]
source = "two"
path = "/bin/hello"
mode = "0644"
"#,
    ));

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "duplicate payload path");
}

#[test]
fn rejects_file_and_directory_payload_conflict() {
    let fixture = Fixture::new();
    fixture.write("one", b"one");
    fixture.write("two", b"two");
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "one"
path = "/bin/hello"
mode = "0755"

[[payload]]
source = "two"
path = "/bin/hello/extra"
mode = "0644"
"#,
    ));

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "both a file and a directory");
}

#[test]
fn rejects_missing_payload_source() {
    let fixture = Fixture::new();
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "missing"
path = "/bin/hello"
mode = "0755"
"#,
    ));

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "payload source");
}

#[test]
fn rejects_invalid_modes() {
    for mode in ["1777", "888", "0"] {
        let fixture = Fixture::new();
        fixture.write("tool", b"tool");
        let config = fixture.config(&binary_config(&format!(
            r#"[[payload]]
source = "tool"
path = "/bin/hello"
mode = "{mode}"
"#
        )));

        let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
        assert_failure(&output, "mode");
    }
}

#[test]
fn rejects_invalid_payload_paths() {
    let cases = [
        ("bin/hello", "absolute"),
        ("/etc/hello", "install roots"),
        ("/bin/../hello", "normalized"),
        ("/applications/Hello.app/entry.elf", "install roots"),
    ];
    for (path, needle) in cases {
        let fixture = Fixture::new();
        fixture.write("tool", b"tool");
        let config = fixture.config(&binary_config(&format!(
            r#"[[payload]]
source = "tool"
path = "{path}"
mode = "0755"
"#
        )));

        let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
        assert_failure(&output, needle);
    }
}

#[test]
fn rejects_project_without_payloads() {
    let fixture = Fixture::new();
    let config = fixture.config(&binary_config(""));

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "at least one [[payload]]");
}

#[test]
fn rejects_requires_without_binary() {
    let fixture = Fixture::new();
    fixture.write("tool", b"tool");
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "tool"
path = "/bin/hello"
mode = "0755"
requires = ["process.basic"]
"#,
    ));

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "only valid when binary = true");
}

#[test]
fn rejects_application_without_binary_entry() {
    let fixture = Fixture::new();
    fixture.write("icon", b"icon");
    let config = fixture.config(
        r#"format = 1

[package]
id = "org.mochios.hello"
name = "Hello"
version = "1.0.0"
vendor = "mochiOS Project"
kind = "application"
architecture = "x86_64"
abi = "mochios-1"

[[payload]]
source = "icon"
path = "/applications/Hello.app/appicon.png"
mode = "0644"
"#,
    );

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "entry payload with binary = true");
}

#[test]
fn rejects_invalid_package_id() {
    let fixture = Fixture::new();
    fixture.write("tool", b"tool");
    let config = fixture.config(
        r#"format = 1

[package]
id = "Org.Mochios.Hello"
name = "hello"
version = "1.0.0"
vendor = "mochiOS Project"
kind = "binary"
architecture = "x86_64"
abi = "mochios-1"

[[payload]]
source = "tool"
path = "/bin/hello"
mode = "0755"
"#,
    );

    let output = fixture.run(&config, &fixture.path().join("out.mpkg"), false);
    assert_failure(&output, "lowercase");
}

#[test]
fn existing_output_requires_force() {
    let fixture = Fixture::new();
    fixture.write("tool", b"tool");
    let config = fixture.config(&binary_config(
        r#"[[payload]]
source = "tool"
path = "/bin/hello"
mode = "0755"
"#,
    ));
    let output_path = fixture.path().join("out.mpkg");

    let output = fixture.run(&config, &output_path, false);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let output = fixture.run(&config, &output_path, false);
    assert_failure(&output, "already exists");

    let output = fixture.run(&config, &output_path, true);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}
