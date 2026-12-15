use ed25519_dalek::SigningKey;
use std::{fs, path::Path, process::Command};

const PAYLOAD: &[u8] = b"\x89\x66::test\x83\x01\x00\x00\x80\x80\x80\x80\x80\x80\x80";

fn sign(input: &Path, key: &Path, output: &Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_eac"))
        .arg("sign")
        .arg("--input")
        .arg(input)
        .arg("--key")
        .arg(key)
        .arg("--output")
        .arg(output)
        .output()
        .unwrap()
}

#[test]
fn signs_and_verifies_without_replacing_an_existing_output() {
    let directory = tempfile::tempdir().unwrap();
    let unsigned = directory.path().join("unsigned.eam");
    let seed = directory.path().join("seed");
    let public = directory.path().join("public");
    let signed = directory.path().join("signed.eam");
    fs::write(&unsigned, eac::encode_unsigned(PAYLOAD).unwrap()).unwrap();
    fs::write(&seed, [7; 32]).unwrap();
    fs::write(
        &public,
        SigningKey::from_bytes(&[7; 32]).verifying_key().as_bytes(),
    )
    .unwrap();
    let result = sign(&unsigned, &seed, &signed);
    assert!(result.status.success(), "{result:?}");
    let result = Command::new(env!("CARGO_BIN_EXE_eac"))
        .arg("verify")
        .arg("--input")
        .arg(&signed)
        .arg("--public-key")
        .arg(&public)
        .output()
        .unwrap();
    assert!(result.status.success(), "{result:?}");

    let original = fs::read(&unsigned).unwrap();
    let result = sign(&unsigned, &seed, &unsigned);
    assert_eq!(result.status.code(), Some(3));
    assert_eq!(fs::read(&unsigned).unwrap(), original);
    assert!(fs::read_dir(directory.path()).unwrap().all(|entry| {
        !entry
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".eac-")
    }));
}

#[test]
fn rejects_invalid_key_size_with_no_output_and_returns_usage_status() {
    let directory = tempfile::tempdir().unwrap();
    let unsigned = directory.path().join("unsigned.eam");
    let seed = directory.path().join("seed");
    let signed = directory.path().join("signed.eam");
    fs::write(&unsigned, eac::encode_unsigned(PAYLOAD).unwrap()).unwrap();
    for size in [31, 33] {
        fs::write(&seed, vec![0; size]).unwrap();
        assert_eq!(sign(&unsigned, &seed, &signed).status.code(), Some(1));
        assert!(!signed.exists());
    }
    assert_eq!(
        Command::new(env!("CARGO_BIN_EXE_eac"))
            .output()
            .unwrap()
            .status
            .code(),
        Some(2)
    );
}
