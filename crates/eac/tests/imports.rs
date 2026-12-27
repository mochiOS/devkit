use eac::{Source, compile_with_imports, sign, verify, verify_with_imports};
use ed25519_dalek::SigningKey;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const CONTRACT_IDL: &str = include_str!("fixtures/imports/contract.idl");
const CONTRACT_C: &str = include_str!("fixtures/imports/contract.c");
const CONSUMER_IDL: &str = include_str!("fixtures/imports/consumer.idl");
const CONSUMER_C: &str = include_str!("fixtures/imports/consumer.c");

fn build(
    module: &str,
    version: &str,
    idl: &str,
    c: &str,
    imports: &[&[u8]],
) -> eac::Result<Vec<u8>> {
    compile_with_imports(
        module,
        version,
        &[Source {
            name: "module.idl",
            text: idl,
        }],
        &[Source {
            name: "policy.c",
            text: c,
        }],
        imports,
    )
}

fn provider(version: &str, source: &str, key: &SigningKey) -> Vec<u8> {
    let unsigned = build("::contract", version, CONTRACT_IDL, source, &[]).unwrap();
    sign(&unsigned, key).unwrap()
}

fn consumer(imports: &[&[u8]]) -> eac::Result<Vec<u8>> {
    build("::consumer", "1.0.0", CONSUMER_IDL, CONSUMER_C, imports)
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
fn signs_shared_values_without_an_executable_policy() {
    let files = tempfile::tempdir().unwrap();
    let dir = files.path();
    let idl = format!("{} }};", CONTRACT_IDL.split_once("interface").unwrap().0);
    fs::write(dir.join("types.idl"), idl).unwrap();
    let args = [
        "compile",
        "--module",
        "::contract",
        "--version",
        "1.0.0",
        "--idl",
        "types.idl",
        "--output",
        "types.eam",
    ];
    success(run(dir, &args));

    let key = SigningKey::from_bytes(&[16; 32]);
    let public = key.verifying_key().to_bytes();
    let shared = sign(&fs::read(dir.join("types.eam")).unwrap(), &key).unwrap();
    let query = sign(&consumer(&[&shared]).unwrap(), &key).unwrap();
    eac::create_boot_catalog(&[(&shared, &public), (&query, &public)]).unwrap();

    for invalid in [
        "module contract {};",
        "module contract { @ea::object_type @ea::lifecycle(ea::EXPLICIT) struct Item { uint64 state; }; };",
        CONTRACT_IDL,
    ] {
        fs::write(dir.join("types.idl"), invalid).unwrap();
        let mut check = args[..7].to_vec();
        check[0] = "check";
        assert!(!run(dir, &check).status.success());
    }
}

#[test]
fn enum_constants_cannot_shadow_another_modules_policy() {
    let key = SigningKey::from_bytes(&[14; 32]);
    let public = key.verifying_key().to_bytes();
    let first = provider("1.0.0", CONTRACT_C, &key);
    let idl = "module contract_Rules {
        enum loaded { invariant };
        interface Local { @ea::invariant ea::PolicyResult ready(); };
    };";
    let source = "ea_policy_result_t ea_contract_Rules_Local_ready_invariant(const ea_state_t *state) { return Pass; }";
    let second = build("::contract_Rules", "1.0.0", idl, source, &[]).unwrap();
    let second = sign(&second, &key).unwrap();
    for (a, b) in [(&first, &second), (&second, &first)] {
        let error = eac::create_boot_catalog(&[(a, &public), (b, &public)]).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("ea_contract_Rules_loaded_invariant")
        );
    }
    let error = build("::contract_Rules", "1.0.0", idl, source, &[&first]).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("ea_contract_Rules_loaded_invariant")
    );
}

#[test]
fn rejects_colliding_bindings_across_signed_modules() {
    let key = SigningKey::from_bytes(&[12; 32]);
    let public = key.verifying_key().to_bytes();
    let source =
        "ea_policy_result_t ea_a_b_C_ok_invariant(const ea_state_t *state) { return Pass; }";
    let first = "module a_b { interface C { @ea::invariant ea::PolicyResult ok(); }; };";
    let second = "module a { interface b_C { @ea::invariant ea::PolicyResult ok(); }; };";
    let a = sign(&build("::a_b", "1.0.0", first, source, &[]).unwrap(), &key).unwrap();
    let b = sign(&build("::a", "1.0.0", second, source, &[]).unwrap(), &key).unwrap();

    for (left, right) in [(&a, &b), (&b, &a)] {
        let result = eac::create_boot_catalog(&[(left, &public), (right, &public)]);
        assert!(matches!(result, Err(eac::Error::Source(message)) if message.contains("collid")));
    }

    let idl = [Source {
        name: "a.idl",
        text: second,
    }];
    let collision = |error: eac::Error| assert!(error.to_string().contains("collid"), "{error}");
    collision(eac::bind_c(Some("::a"), &idl, &[&a]).unwrap_err());
    collision(eac::bind_rust(Some("::a"), &idl, &[&a]).unwrap_err());
    collision(build("::a", "1.0.0", second, source, &[&a]).unwrap_err());
    collision(verify_with_imports(&b, &public, &[&a]).unwrap_err());
}

#[test]
fn checks_module_guards_and_type_names_without_merging_unrelated_declarations() {
    let key = SigningKey::from_bytes(&[13; 32]);
    let public = key.verifying_key().to_bytes();
    let module = |owner: &str, record: &str, rule: &str| {
        let idl = format!(
            "module {owner} {{ struct {record} {{ uint64 value; }};
             interface Rules {{ @ea::invariant ea::PolicyResult {rule}(); }}; }};"
        );
        let source = format!(
            "ea_policy_result_t ea_{owner}_Rules_{rule}_invariant(const ea_state_t *state) {{ return Pass; }}"
        );
        let unsigned = build(&format!("::{owner}"), "1.0.0", &idl, &source, &[]).unwrap();
        sign(&unsigned, &key).unwrap()
    };
    let first = module("a_b", "Point", "first");
    let catalog = |second: &[u8]| eac::create_boot_catalog(&[(&first, &public), (second, &public)]);
    assert!(catalog(&module("a", "Point", "second")).is_ok());
    for second in [
        module("a", "b_Point", "second"),
        module("A_B", "Other", "second"),
    ] {
        assert!(
            matches!(catalog(&second), Err(eac::Error::Source(message)) if message.contains("collid"))
        );
    }
}

#[test]
fn compiles_signs_and_verifies_pinned_imports_through_the_cli() {
    let files = tempfile::tempdir().unwrap();
    let dir = files.path();
    let provider_key = SigningKey::from_bytes(&[32; 32]);
    let consumer_key = SigningKey::from_bytes(&[45; 32]);
    let dependency = provider("2.7.4", CONTRACT_C, &provider_key);
    fs::write(dir.join("contract.eam"), &dependency).unwrap();
    fs::write(
        dir.join("contract.pub"),
        provider_key.verifying_key().as_bytes(),
    )
    .unwrap();
    fs::write(dir.join("consumer.seed"), consumer_key.to_bytes()).unwrap();
    fs::write(
        dir.join("consumer.pub"),
        consumer_key.verifying_key().as_bytes(),
    )
    .unwrap();
    fs::write(dir.join("consumer.idl"), CONSUMER_IDL).unwrap();
    fs::write(dir.join("consumer.c"), CONSUMER_C).unwrap();
    success(run(
        dir,
        &[
            "verify",
            "--input",
            "contract.eam",
            "--public-key",
            "contract.pub",
        ],
    ));
    let sources = [
        "--module",
        "::consumer",
        "--version",
        "1.0.0",
        "--idl",
        "consumer.idl",
        "--source",
        "consumer.c",
        "--import",
        "contract.eam",
    ];
    success(run(dir, &[&["check"], &sources[..]].concat()));
    success(run(
        dir,
        &[&["compile"], &sources[..], &["--output", "unsigned.eam"]].concat(),
    ));
    success(run(
        dir,
        &[
            "sign",
            "--input",
            "unsigned.eam",
            "--key",
            "consumer.seed",
            "--output",
            "consumer.eam",
        ],
    ));
    success(run(
        dir,
        &[
            "verify",
            "--input",
            "consumer.eam",
            "--public-key",
            "consumer.pub",
            "--import",
            "contract.eam",
        ],
    ));

    let compiled = fs::read(dir.join("unsigned.eam")).unwrap();
    assert_eq!(compiled, consumer(&[&dependency]).unwrap());
    assert!(
        compiled
            .windows(b"::contract::Limit".len())
            .any(|window| window == b"::contract::Limit")
    );
    assert!(
        !compiled
            .windows(b"::contract::Unrelated".len())
            .any(|window| window == b"::contract::Unrelated")
    );

    let wrong = provider("2.7.5", CONTRACT_C, &provider_key);
    fs::write(dir.join("wrong.eam"), wrong).unwrap();
    let result = run(
        dir,
        &[
            "verify",
            "--input",
            "consumer.eam",
            "--public-key",
            "consumer.pub",
            "--import",
            "wrong.eam",
        ],
    );
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&result.stderr).contains("different version or payload hash"));
}

#[test]
fn rejects_a_different_payload_at_the_same_name_and_version() {
    let key = SigningKey::from_bytes(&[2; 32]);
    let original = provider("2.0.0", CONTRACT_C, &key);
    let changed = provider("2.0.0", &CONTRACT_C.replace("Pass", "Reject"), &key);
    let output = sign(&consumer(&[&original]).unwrap(), &key).unwrap();
    assert!(
        verify_with_imports(&output, key.verifying_key().as_bytes(), &[&changed])
            .unwrap_err()
            .to_string()
            .contains("payload hash")
    );
    assert!(
        verify_with_imports(&output, key.verifying_key().as_bytes(), &[])
            .unwrap_err()
            .to_string()
            .contains("missing EAM import")
    );
    assert!(
        consumer(&[])
            .unwrap_err()
            .to_string()
            .contains("unresolved IDL type")
    );
    assert!(
        consumer(&[&original, &original])
            .unwrap_err()
            .to_string()
            .contains("duplicate EAM import")
    );
    let mut corrupt = original.clone();
    corrupt[128] ^= 1;
    assert_eq!(consumer(&[&corrupt]), Err(eac::Error::Hash));

    let other_key = SigningKey::from_bytes(&[3; 32]);
    let resigned = provider("2.0.0", CONTRACT_C, &other_key);
    assert_ne!(resigned, original);
    assert_eq!(
        consumer(&[&resigned]).unwrap(),
        consumer(&[&original]).unwrap()
    );
    verify_with_imports(&output, key.verifying_key().as_bytes(), &[&resigned]).unwrap();
}

#[test]
fn links_transitive_dependencies_deterministically() {
    let key = SigningKey::from_bytes(&[4; 32]);
    let contract = provider("1.0.0", CONTRACT_C, &key);
    let relay_idl = r#"
        module relay {
            struct Request { ::contract::Request source; };
            interface Rules {
                @ea::invariant ea::PolicyResult loaded();
            };
        };
    "#;
    let relay_c = "ea_policy_result_t ea_relay_Rules_loaded_invariant(const ea_state_t *state) { return Pass; }";
    let relay = build("::relay", "1.0.0", relay_idl, relay_c, &[&contract]).unwrap();
    let first = consumer(&[&relay, &contract]).unwrap();
    assert_eq!(first, consumer(&[&contract, &relay]).unwrap());
    let signed = sign(&first, &key).unwrap();
    verify_with_imports(
        &signed,
        key.verifying_key().as_bytes(),
        &[&relay, &contract],
    )
    .unwrap();
    assert!(
        verify_with_imports(&signed, key.verifying_key().as_bytes(), &[&relay])
            .unwrap_err()
            .to_string()
            .contains("missing EAM import ::contract")
    );
}

#[test]
fn rejects_modified_imported_descriptors_even_when_the_signature_matches() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let dependency = provider("1.0.0", CONTRACT_C, &key);
    let mut unsigned = consumer(&[&dependency]).unwrap();
    let expected = b"accepted\x6a::ea::Bool";
    let offset = unsigned
        .windows(expected.len())
        .position(|window| window == expected)
        .unwrap();
    let field = offset + b"accepted\x6a".len();
    unsigned[field..field + b"::ea::View".len()].copy_from_slice(b"::ea::View");
    let hash = Sha256::digest(&unsigned[128..unsigned.len() - 64]);
    unsigned[24..56].copy_from_slice(&hash);
    let signed = sign(&unsigned, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();
    assert!(
        verify_with_imports(&signed, key.verifying_key().as_bytes(), &[&dependency])
            .unwrap_err()
            .to_string()
            .contains("imported descriptor ::contract::Decision differs")
    );
}

fn object_provider() -> Vec<u8> {
    let provider = CONTRACT_IDL.replace(
        "struct Limit",
        r#"
        @ea::object_type
        @ea::lifecycle(ea::EXPLICIT)
        struct Item { uint64 state; };
        @ea::reference("::contract::Item")
        struct Handle { ea::ObjectRef value; };

        @ea::relation(source = "::contract::Item", target = "::contract::Item")
        struct Pair { uint64 weight; };

        struct Limit"#,
    );
    let unsigned = build("::contract", "1.0.0", &provider, CONTRACT_C, &[]).unwrap();
    sign(&unsigned, &SigningKey::from_bytes(&[7; 32])).unwrap()
}

#[test]
fn imported_object_resolves_its_declared_reference_without_a_relation() {
    let signed = object_provider();
    let idl = CONSUMER_IDL.replace(
        "@ea::query",
        "@ea::query\n        @ea::reads(\"::contract::Item\")",
    );
    let body = CONSUMER_C.replace(
        "out->observed = request->actual;",
        r#"
    ea_contract_Handle_t selected;
    if (ea_contract_Item_ref_at(ea_context_before(ctx), 0u, &selected) != Ok)
        return Error;
    ea_contract_Item_t item = {0u};
    if (ea_contract_Item_read(ea_context_before(ctx), selected, &item) != Ok)
        return Error;
    out->observed = item.state;"#,
    );
    build("::consumer", "1.0.0", &idl, &body, &[&signed]).unwrap();
    let header = eac::bind_c(
        Some("::consumer"),
        &[Source {
            name: "consumer.idl",
            text: &idl,
        }],
        &[&signed],
    )
    .unwrap();
    assert!(header.contains("ea_contract_Handle_t"));
    assert!(!header.contains("ea_contract_PairRef_t"));
}

#[test]
fn imported_memory_and_alias_keep_their_reference_kinds() {
    let idl = r#"#include <effect.idl>
module ipm {
    @ea::resource_record(ea::RESOURCE_MEMORY_BYTES)
    struct MemoryResource { uint64 extent; };
    @ea::resource_reference("::ipm::MemoryResource")
    struct MemoryResourceRef { ea::ResourceRef value; };
    @ea::resource_alias("::ipm::MemoryResource")
    struct ResourceAlias {
        MemoryResourceRef source_ref;
        MemoryResourceRef target_ref;
        uint64 source_offset;
        uint64 target_offset;
        uint64 length;
    };
    interface Rules {
        @ea::invariant
        ea::PolicyResult loaded();
    };
};"#;
    let key = SigningKey::from_bytes(&[7; 32]);
    let body = CONTRACT_C.replace("ea_contract_", "ea_ipm_");
    let provider = build("::ipm", "1.0.0", idl, &body, &[]).unwrap();
    let signed = sign(&provider, &key).unwrap();
    let consumer = r#"#include <effect.idl>
module audit {
    interface Rules {
        @ea::invariant
        @ea::reads("::ipm::ResourceAlias,::ipm::MemoryResource")
        ea::PolicyResult inspect();
    };
};"#;
    let check = r#"#include <effect.h>
ea_policy_result_t ea_audit_Rules_inspect_invariant(const ea_state_t *state)
{
    ea_ipm_MemoryResourceRef_t source;
    ea_ipm_MemoryResourceRef_t target;
    ea_ipm_ResourceAliasRef_t edge;
    ea_ipm_ResourceAlias_t span;
    ea_ipm_MemoryResource_t record;
    if (ea_ipm_ResourceAlias_ref_at(state, NULL, NULL, 0u, &edge, &source, &target, &span) != Ok)
        return Error;
    if (ea_ipm_MemoryResource_read(state, target, &record) != Ok)
        return Error;
    return Pass;
}"#;
    let result = build("::audit", "1.0.0", consumer, check, &[&signed]).unwrap();
    let artifact = sign(&result, &key).unwrap();
    verify_with_imports(&artifact, key.verifying_key().as_bytes(), &[&signed]).unwrap();
    assert!(build("::audit", "1.0.0", consumer, check, &[]).is_err());
    let missing = consumer.replace(",::ipm::MemoryResource", "");
    assert!(build("::audit", "1.0.0", &missing, check, &[&signed]).is_err());
}

#[test]
fn imported_relation_resolves_the_declared_endpoint_wrappers() {
    let signed = object_provider();
    let idl = CONSUMER_IDL.replace(
        "@ea::query",
        "@ea::query\n        @ea::reads(\"::contract::Pair\")",
    );
    let body = CONSUMER_C.replace(
        "out->observed = request->actual;",
        r#"
    uint64_t count = 0u;
    if (ea_contract_Pair_count(ea_context_before(ctx), NULL, NULL, &count) != Ok)
        return Error;
    out->observed = count;"#,
    );
    build("::consumer", "1.0.0", &idl, &body, &[&signed]).unwrap();
    let header = eac::bind_c(
        Some("::consumer"),
        &[Source {
            name: "consumer.idl",
            text: &idl,
        }],
        &[&signed],
    )
    .unwrap();
    assert!(header.contains("const ea_contract_Handle_t *, const ea_contract_Handle_t *"));
    assert!(header.contains("ea_contract_PairRef_t"));
}
