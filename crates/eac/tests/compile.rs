use eac::{Source, compile};
use ed25519_dalek::SigningKey;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const IDL: &str = include_str!("fixtures/compiler/policy.idl");
const OPERATIONS: &str = include_str!("fixtures/compiler/operations.c");
const CONSTRAINTS: &str = include_str!("fixtures/compiler/constraints.c");

fn source<'a>(name: &'a str, text: &'a str) -> Source<'a> {
    Source { name, text }
}

fn artifact(idl: &str, operations: &str, constraints: &str) -> eac::Result<Vec<u8>> {
    compile(
        "::example",
        "1.2.3",
        &[source("policy.idl", idl)],
        &[
            source("operations.c", operations),
            source("constraints.c", constraints),
        ],
    )
}

fn run(directory: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_eac"))
        .current_dir(directory)
        .args(args)
        .output()
        .unwrap()
}

fn success(output: Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn compiles_checks_signs_and_verifies_through_the_cli() {
    let files = tempfile::tempdir().unwrap();
    let dir = files.path();
    for (name, data) in [
        ("policy.idl", IDL),
        ("operations.c", OPERATIONS),
        ("constraints.c", CONSTRAINTS),
    ] {
        fs::write(dir.join(name), data).unwrap();
    }
    let key = SigningKey::from_bytes(&[7; 32]);
    fs::write(dir.join("seed"), key.to_bytes()).unwrap();
    fs::write(dir.join("public"), key.verifying_key().as_bytes()).unwrap();
    let input = [
        "--module",
        "::example",
        "--version",
        "1.2.3",
        "--idl",
        "policy.idl",
        "--source",
        "operations.c",
        "--source",
        "constraints.c",
    ];
    success(run(dir, &[&["check"], &input[..]].concat()));
    assert!(!dir.join("unsigned.eam").exists());
    success(run(
        dir,
        &[&["compile"], &input[..], &["--output", "unsigned.eam"]].concat(),
    ));
    assert_eq!(
        fs::read(dir.join("unsigned.eam")).unwrap(),
        artifact(IDL, OPERATIONS, CONSTRAINTS).unwrap()
    );
    success(run(
        dir,
        &[
            "sign",
            "--input",
            "unsigned.eam",
            "--key",
            "seed",
            "--output",
            "signed.eam",
        ],
    ));
    success(run(
        dir,
        &["verify", "--input", "signed.eam", "--public-key", "public"],
    ));

    let mut bytes = fs::read(dir.join("signed.eam")).unwrap();
    bytes[128] ^= 1;
    fs::write(dir.join("broken.eam"), bytes).unwrap();
    assert_eq!(
        run(
            dir,
            &["verify", "--input", "broken.eam", "--public-key", "public"]
        )
        .status
        .code(),
        Some(1)
    );
    assert_eq!(
        run(
            dir,
            &[&["compile"], &input[..], &["--output", "policy.idl"]].concat()
        )
        .status
        .code(),
        Some(3)
    );
    assert_eq!(fs::read_to_string(dir.join("policy.idl")).unwrap(), IDL);
}

#[test]
fn policy_and_api_limits_have_distinct_types() {
    let limits = CONSTRAINTS.replace(
        "if (status != Ok)",
        "if (status == ApiLimitExceeded) return PolicyLimitExceeded;\n    if (status != Ok)",
    );
    artifact(IDL, OPERATIONS, &limits).unwrap();

    let wrong_result = limits.replace("return PolicyLimitExceeded;", "return ApiLimitExceeded;");
    assert!(artifact(IDL, OPERATIONS, &wrong_result).is_err());
    let wrong_status = limits.replace(
        "status == ApiLimitExceeded",
        "status == PolicyLimitExceeded",
    );
    assert!(artifact(IDL, OPERATIONS, &wrong_status).is_err());
}

#[test]
fn output_is_deterministic_and_tracks_policy_changes() {
    let idl = [source("policy.idl", IDL)];
    let check = |sources: &[Source<'_>]| compile("::example", "1.2.3", &idl, sources).unwrap();
    let orig = artifact(IDL, OPERATIONS, CONSTRAINTS).unwrap();
    assert_eq!(
        check(&[
            source("constraints.c", CONSTRAINTS),
            source("operations.c", OPERATIONS)
        ]),
        orig
    );

    let repeated = IDL.replace(
        "@ea::reads(\"::example::Record\")",
        "@ea::reads(\"::example::Record\") @ea::reads(\"::example::Record\")",
    );
    assert_eq!(artifact(&repeated, OPERATIONS, CONSTRAINTS).unwrap(), orig);

    let changed = OPERATIONS.replace("request->level > 4u", "request->level > 5u");
    let modified = artifact(IDL, &changed, CONSTRAINTS).unwrap();
    assert_ne!(modified, orig);
    assert_ne!(&modified[24..56], &orig[24..56]);
}

#[test]
fn rejects_unsupported_or_unverified_source_before_writing_an_eam() {
    let invalid = [
        (
            IDL.to_owned(),
            OPERATIONS.replace("request->enabled", "request->absent"),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.to_owned(),
            OPERATIONS.replace("const ea_context_t", "ea_context_t"),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.to_owned(),
            OPERATIONS.replace("ea_context_mode(ctx)", "ea_client_current()"),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.to_owned(),
            OPERATIONS.replace("uint32_t step = 0u;", "uint32_t step;"),
            CONSTRAINTS.to_owned(),
        ),
        (IDL.to_owned(), OPERATIONS.to_owned(), String::new()),
        (
            IDL.replace("@ea::reads(\"::example::Record\")", ""),
            OPERATIONS.to_owned(),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.replace("@ea::invariant", "@ea::query"),
            OPERATIONS.to_owned(),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.to_owned(),
            format!("#define Reject Pass\n{OPERATIONS}"),
            CONSTRAINTS.to_owned(),
        ),
        (
            IDL.replace("uint64 capacity;", "Record capacity;"),
            OPERATIONS.to_owned(),
            CONSTRAINTS.to_owned(),
        ),
    ];
    for (idl, operations, constraints) in invalid {
        assert!(artifact(&idl, &operations, &constraints).is_err());
    }

    let files = tempfile::tempdir().unwrap();
    let dir = files.path();
    fs::write(
        dir.join("bad.idl"),
        IDL.replace("::example::Record", "::example::Unknown"),
    )
    .unwrap();
    fs::write(dir.join("policy.c"), OPERATIONS).unwrap();
    let output = run(
        dir,
        &[
            "compile",
            "--module",
            "::example",
            "--version",
            "1.2.3",
            "--idl",
            "bad.idl",
            "--source",
            "policy.c",
            "--output",
            "failed.eam",
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(!dir.join("failed.eam").exists());
}
