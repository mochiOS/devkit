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

#[test]
fn candidate_view_requires_a_completed_transition() {
    let idl = IDL
        .replace(
            "@ea::effect",
            "@ea::effect\n        @ea::reads(\"::example::Record\")",
        )
        .replace(
            "ea::PolicyResult valid_level();",
            "@ea::reads(\"::example::Record\")\n        ea::PolicyResult valid_level();",
        );
    for (marker, allowed) in [
        ("if (!request->enabled", false),
        ("uint32_t level =", false),
        ("if (request->level !=", true),
    ] {
        assert!(OPERATIONS.contains(marker));
        let before = OPERATIONS.replace(
            marker,
            &format!("uint64_t n = 0u;\n    if (ea_example_Record_count(ea_context_before(ctx), &n) != Ok) return Error;\n    {marker}"),
        );
        artifact(&idl, &before, CONSTRAINTS).unwrap();
        let after = before.replace("ea_context_before", "ea_context_after");
        assert_eq!(artifact(&idl, &after, CONSTRAINTS).is_ok(), allowed);
    }
    artifact(
        &idl,
        OPERATIONS,
        &CONSTRAINTS.replace("ea_context_before", "ea_context_after"),
    )
    .unwrap();
}

#[test]
fn local_references_are_scoped_and_typed() {
    let compile_body = |body: &str| {
        let text = CONSTRAINTS.replace("if (count > 9u)", body);
        artifact(IDL, OPERATIONS, &text)
    };
    let code = compile_body("uint64_t *const p = &count; *p = *p + 1u; if (*p > 9u)").unwrap();
    assert!(code.windows(5).any(|w| w == [0x82, 4, 1, 0x81, 5]));
    assert!(code.windows(2).any(|w| w == [0x81, 6]));

    for body in [
        "uint32_t *const p = &count; if (*p > 9u)",
        "uint64_t *const p = &state; if (*p > 9u)",
        "uint64_t *const p = &count; if (p > 9u)",
        "uint64_t *const p = &count; p = &count; if (*p > 9u)",
        "const uint64_t *const p = &count; *p = 1u; if (*p > 9u)",
        "const uint64_t n = 0u; uint64_t *const p = &n; if (*p > 9u)",
        "{ uint64_t *const p = &count; } if (*p > 9u)",
    ] {
        assert!(compile_body(body).is_err(), "{body}");
    }
}

#[test]
fn checks_erased_object_references_against_declared_views() {
    let idl = IDL.replace(
        "struct Request {",
        r#"
        @ea::reference("::example::Record")
        struct RecordRef { ea::ObjectRef value; };
        struct Request {"#,
    );
    let c = CONSTRAINTS.replace(
        "if (count > 9u)",
        "
        ea_example_RecordRef_t ref;
        if (ea_example_Record_ref_at(state, 0u, &ref) != Ok) return Error;
        const ea_object_ref_t identity = ea_example_Record_ref_erase(ref);
        ea_example_RecordRef_t checked;
        if (ea_example_Record_ref_check(state, identity, &checked) != Ok) return Error;
        if (!ea_example_RecordRef_equal(ref, checked)) return Error;
        if (!ea_object_ref_equal(identity, ea_example_Record_ref_erase(checked))) return Error;
        bool seen = false;
        if (ea_example_Record_exists(state, checked, &seen) != Ok) return Error;
        if (count > 9u)",
    );
    artifact(&idl, OPERATIONS, &c).unwrap();
    for invalid in [
        c.replace(
            "RecordRef_equal(ref, checked)",
            "RecordRef_equal(ref, identity)",
        ),
        c.replace("ea_example_RecordRef_equal", "ea_object_ref_equal"),
        c.replace(
            "ea_object_ref_equal(identity,",
            "ea_object_ref_equal(checked,",
        ),
        c.replace("erase(ref)", "erase(count)"),
        c.replace("state, identity,", "state, ref,"),
        c.replace("state, identity,", "state, 1u,"),
        c.replace("identity, &checked", "identity, &count"),
        c.replace("ea_example_Record_ref_erase(ref)", "1u"),
        c.replace("state, checked,", "state, identity,"),
    ] {
        assert!(artifact(&idl, OPERATIONS, &invalid).is_err());
    }
}

#[test]
fn authority_check_keeps_the_static_target_type() {
    let idl = IDL.replace(
        "struct Request {",
        r#"
        @ea::reference("::example::Record")
        struct RecordRef { ea::ObjectRef value; };
        struct Request {"#,
    );
    let c = CONSTRAINTS.replace(
        "if (count > 7u)",
        "
        ea_example_RecordRef_t ref;
        if (ea_example_Record_ref_at(ea_context_before(ctx), 0u, &ref) != Ok) return Error;
        if (ea_authority_check(ctx, ea_example_Record_ref_erase(ref), 2u) != Pass)
            return Reject;
        if (count > 7u)",
    );
    let module = artifact(&idl, OPERATIONS, &c).unwrap();
    assert!(module.windows(5).any(|w| w == [0x83, 0x18, 0x34, 5, 0x81]));
    for invalid in [
        c.replace(
            "ea_example_Record_ref_erase(ref)",
            "ea_context_subject(ctx)",
        ),
        c.replace("ea_example_Record_ref_erase(ref)", "ref"),
        c.replace(
            "ea_authority_check(ctx,",
            "ea_authority_check(ea_context_before(ctx),",
        ),
        c.replace("ref), 2u)", "ref), ref)"),
    ] {
        assert!(artifact(&idl, OPERATIONS, &invalid).is_err());
    }
}

#[test]
fn memory_resources_are_read_only_and_distinct_from_objects() {
    let idl = r#"#include <effect.idl>
module ipm {
    @ea::object_type @ea::lifecycle(ea::EXPLICIT)
    struct MemoryRegion { uint64 state; };
    @ea::resource_record(ea::RESOURCE_MEMORY_BYTES)
    struct MemoryResource { uint64 extent; };
    @ea::resource_reference("::ipm::MemoryResource")
    struct MemoryResourceRef { ea::ResourceRef value; };
    interface Rules {
        @ea::resource_constraint("::ipm::MemoryRegion")
        @ea::reads("::ipm::MemoryResource")
        ea::PolicyResult mapping();
    };
};"#;
    let c = r#"#include <effect.h>
ea_policy_result_t ea_ipm_Rules_mapping_constraint(const ea_context_t *ctx)
{
    ea_ipm_MemoryResourceRef_t ref;
    bool overlap = false;
    if (ea_ipm_MemoryResource_ref_at(ea_context_before(ctx), 0u, &ref) != Ok)
        return Error;
    if (ea_ipm_MemoryResource_overlap(ea_context_after(ctx), ref, 0u, 2u, ref, 1u, 1u, &overlap) != Ok)
        return Error;
    if (overlap)
        return Pass;
    return Reject;
}"#;
    let build = |schema: &str, policy: &str| {
        compile(
            "::ipm",
            "1.0.0",
            &[source("test.idl", schema)],
            &[source("test.c", policy)],
        )
    };
    build(idl, c).unwrap();
    let sources = [source("test.idl", idl)];
    let header = eac::bind_c(None, &sources, &[]).unwrap();
    assert!(header.contains("ea_resource_ref_t value; } ea_ipm_MemoryResourceRef_t"));
    assert!(header.contains("ea_ipm_MemoryResource_overlap("));
    assert!(!header.contains("ea_ipm_MemoryResource_create("));
    assert!(!header.contains("ea_ipm_MemoryResource_ref_erase("));
    let rust = eac::bind_rust(None, &sources, &[]).unwrap();
    assert!(!rust.contains("MemoryResourceRef_t { pub value: ObjectRef"));

    for invalid in [
        idl.replace("ea::ResourceRef", "ea::ObjectRef"),
        idl.replace("RESOURCE_MEMORY_BYTES", "RESOURCE_STORAGE_BLOCKS"),
        idl.replace("@ea::reads", "@ea::writes"),
        idl.replace("uint64 extent", "uint64 base"),
        idl.replace(
            "reads(\"::ipm::MemoryResource",
            "reads(\"::ipm::MemoryRegion",
        ),
    ] {
        assert!(build(&invalid, c).is_err());
    }
    for invalid in [
        c.replace("ref, 1u", "0u, 1u"),
        c.replace("&overlap", "&ref"),
        c.replace(
            "bool overlap",
            "ea_ipm_MemoryResource_t fake = {1u}; bool overlap",
        ),
        c.replace(
            "bool overlap",
            "ea_ipm_MemoryResource_ref_erase(ref); bool overlap",
        ),
    ] {
        assert!(build(idl, &invalid).is_err());
    }
}

#[test]
fn resource_aliases_are_read_only_relations() {
    let idl = r#"#include <effect.idl>
module ipm {
    @ea::object_type @ea::lifecycle(ea::EXPLICIT)
    struct MemoryRegion { uint64 state; };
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
        @ea::resource_constraint("::ipm::MemoryRegion")
        @ea::reads("::ipm::ResourceAlias")
        ea::PolicyResult mapping();
    };
};"#;
    let c = r#"#include <effect.h>
ea_policy_result_t ea_ipm_Rules_mapping_constraint(const ea_context_t *ctx)
{
    ea_ipm_ResourceAliasRef_t edge;
    ea_ipm_ResourceAlias_t alias;
    ea_ipm_MemoryResourceRef_t first;
    ea_ipm_MemoryResourceRef_t second;
    uint64_t count = 0u;
    if (ea_ipm_ResourceAlias_ref_at(ea_context_before(ctx), NULL, NULL, 0u, &edge, &first, &second, &alias) != Ok)
        return Error;
    if (ea_ipm_ResourceAlias_count(ea_context_after(ctx), &first, &alias.target_ref, &count) != Ok)
        return Error;
    if (alias.length == 0u)
        return Reject;
    return Pass;
}"#;
    let build = |schema: &str, policy: &str| {
        compile(
            "::ipm",
            "1.0.0",
            &[source("alias.idl", schema)],
            &[source("alias.c", policy)],
        )
    };
    build(idl, c).unwrap();
    let sources = [source("alias.idl", idl)];
    let header = eac::bind_c(None, &sources, &[]).unwrap();
    assert!(header.contains("ea_ipm_ResourceAlias_count("));
    assert!(header.contains("ea_ipm_ResourceAlias_ref_at("));
    for op in ["link", "unlink", "create", "destroy", "update"] {
        assert!(!header.contains(&format!("ea_ipm_ResourceAlias_{op}(")));
    }
    let rust = eac::bind_rust(None, &sources, &[]).unwrap();
    assert!(!rust.contains("impl Value for ea_ipm_ResourceAlias"));
    for invalid in [
        idl.replace("uint64 length;", "uint32 length;"),
        idl.replace("uint64 source_offset;", "uint64 offset;"),
        idl.replace("ResourceAlias {", "ResourceAlias { uint64 extra;"),
        idl.replace("MemoryResourceRef source_ref;", "uint64 source_ref;"),
        idl.replace(
            "interface Rules",
            "struct Bad { ResourceAlias alias; }; interface Rules",
        ),
        idl.replace(
            "interface Rules",
            "struct Bad { ResourceAliasRef alias; }; interface Rules",
        ),
        idl.replace(
            "reads(\"::ipm::ResourceAlias",
            "reads(\"::ipm::MemoryResource",
        ),
    ] {
        assert!(build(&invalid, c).is_err());
    }
    for invalid in [
        c.replace("&first, &second", "&first, &first"),
        c.replace("&alias.target_ref", "&edge"),
        c.replace("ResourceAlias_count", "ResourceAlias_link"),
        c.replace("ResourceAlias_t alias;", "ResourceAlias_t alias = {0u};"),
    ] {
        assert!(build(idl, &invalid).is_err());
    }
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

#[test]
fn invariant_calls_are_bounded_and_acyclic() {
    let chain = |length: usize, last: &str| {
        let mut idl = String::from("module boot { interface Rules {");
        let mut body = String::from("#include <effect.h>\n");
        for index in 0..length {
            idl.push_str(&format!("@ea::invariant ea::PolicyResult check{index}();"));
            let result = if index == 0 {
                last.to_owned()
            } else {
                format!("ea_boot_Rules_check{}_invariant(state)", index - 1)
            };
            body.push_str(&format!(
                "ea_policy_result_t ea_boot_Rules_check{index}_invariant(const ea_state_t *state) {{ return {result}; }}\n"
            ));
        }
        idl.push_str("}; };");
        compile(
            "::boot",
            "1.0.0",
            &[source("boot.idl", &idl)],
            &[source("boot.c", &body)],
        )
    };

    chain(32, "Pass").unwrap();
    assert!(chain(33, "Pass").is_err());
    assert!(chain(1, "ea_boot_Rules_check0_invariant(state)").is_err());
    assert!(chain(2, "ea_boot_Rules_check1_invariant(state)").is_err());
}

#[test]
fn invariant_calls_cannot_expand_the_callers_reads() {
    let body = format!(
        "{CONSTRAINTS}
        ea_policy_result_t ea_example_Operations_check_invariant(const ea_state_t *state) {{
            return ea_example_Operations_bounded_count_invariant(state);
        }}"
    );
    let declared = IDL.replace(
        "ea::PolicyResult bounded_count();",
        "ea::PolicyResult bounded_count();
         @ea::invariant @ea::reads(\"::example::Record\") ea::PolicyResult check();",
    );
    artifact(&declared, OPERATIONS, &body).unwrap();

    let missing = declared.replace(
        "@ea::reads(\"::example::Record\") ea::PolicyResult check();",
        "ea::PolicyResult check();",
    );
    assert!(artifact(&missing, OPERATIONS, &body).is_err());
}

const RELATIONS: &str = r#"
    @ea::reference("::example::Record")
    struct RecordRef { ea::ObjectRef value; };

    @ea::object_type
    @ea::lifecycle(ea::EXPLICIT)
    struct Owner { uint64 state; };

    @ea::reference("::example::Owner")
    struct OwnerRef { ea::ObjectRef value; };

    @ea::relation(source = "::example::Owner", target = "::example::Record")
    @ea::dependency
    struct Binding { uint64 flags; };
"#;

#[test]
fn signed_relation_metadata_and_filtered_count() {
    let idl = IDL
        .replace(
            "struct Request",
            &format!("{RELATIONS}\n    struct Request"),
        )
        .replace(
            "@ea::invariant",
            "@ea::invariant\n        @ea::reads(\"::example::Binding\")",
        );
    let body = CONSTRAINTS.replace(
        "ea_example_Record_count(state, &count)",
        "ea_example_Binding_count(state, NULL, NULL, &count)",
    );
    let weak = artifact(&idl, OPERATIONS, &body).unwrap();
    let explicit = idl.replace(
        "@ea::dependency",
        "@ea::retention(ea::REF_RETENTION_WEAK) @ea::dependency",
    );
    assert_eq!(weak, artifact(&explicit, OPERATIONS, &body).unwrap());
    let strong = explicit.replace("REF_RETENTION_WEAK", "REF_RETENTION_STRONG");
    assert_ne!(weak, artifact(&strong, OPERATIONS, &body).unwrap());
    assert_ne!(
        weak,
        artifact(&idl.replace("@ea::dependency", ""), OPERATIONS, &body).unwrap()
    );

    let header = eac::bind_c(Some("::example"), &[source("policy.idl", &idl)], &[]).unwrap();
    assert!(header.contains("ea_example_Binding_count(const ea_state_t *, const ea_example_OwnerRef_t *, const ea_example_RecordRef_t *, uint64_t *)"));
    assert!(!header.contains("ea_example_Binding_create("));

    let read = body.replace("if (ea_example_Binding_count", "ea_example_RecordRef_t record;\n    if (ea_example_Record_ref_at(state, 0u, &record) != Ok) return Error;\n    if (ea_example_Binding_count")
        .replace("NULL, NULL", "NULL, &record");
    artifact(&idl, OPERATIONS, &read).unwrap();
    let swapped = read.replace("NULL, &record", "&record, NULL");
    assert!(artifact(&idl, OPERATIONS, &swapped).is_err());
    assert!(artifact(&idl, OPERATIONS, &body.replace("NULL, NULL, ", "")).is_err());
    assert!(
        artifact(
            &idl.replace("@ea::reads(\"::example::Binding\")", ""),
            OPERATIONS,
            &body
        )
        .is_err()
    );
}

#[test]
fn rejects_invalid_relations() {
    for invalid in [
        RELATIONS.replace("source =", "target ="),
        RELATIONS.replace(
            "source = \"::example::Owner\"",
            "source = \"::example::Request\"",
        ),
        RELATIONS.replace(
            "target = \"::example::Record\"",
            "target = \"::example::Binding\"",
        ),
        RELATIONS.replace("uint64 flags", "RecordRef flags"),
        RELATIONS.replace("@ea::dependency", "@ea::dependency @ea::dependency"),
        RELATIONS.replace("@ea::dependency", "@ea::retention(ea::EXPLICIT)"),
        RELATIONS.replace("@ea::dependency", "@ea::object_type"),
    ] {
        let idl = IDL.replace("struct Request", &format!("{invalid}\n    struct Request"));
        assert!(
            artifact(&idl, OPERATIONS, CONSTRAINTS).is_err(),
            "{invalid}"
        );
    }
}

#[test]
fn checks_relation_operations_and_all_outputs() {
    let idl = IDL.replace("struct Request", &format!("{RELATIONS}\n    struct Request"))
        .replace("@ea::effect", "@ea::effect\n        @ea::reads(\"::example::Binding\")\n        @ea::writes(\"::example::Binding\")");
    let operations = OPERATIONS.replace("uint32_t level = request->level;", r#"
    ea_example_BindingRef_t previous;
    ea_example_BindingRef_t created;
    ea_example_OwnerRef_t source;
    ea_example_RecordRef_t target;
    ea_example_Binding_t attrs;
    if (ea_example_Binding_ref_at(ea_context_before(ctx), NULL, NULL, 0u, &previous, &source, &target, &attrs) != Ok)
        return Error;
    if (ea_example_Binding_update(transition, previous, &attrs) != Ok)
        return Error;
    if (ea_example_Binding_unlink(transition, previous) != Ok)
        return Error;
    if (ea_example_Binding_link(transition, source, target, &attrs, &created) != Ok)
        return Error;
    uint32_t level = request->level;"#);
    artifact(&idl, OPERATIONS, CONSTRAINTS).unwrap();
    artifact(&idl, &operations, CONSTRAINTS).unwrap();

    for invalid in [
        operations.replace("source, target,", "target, source,"),
        operations.replace(
            "&attrs) != Ok)\n        return Error;",
            "&attrs) == Ok)\n        return Error;",
        ),
        operations.replace("unlink(transition, previous)", "unlink(transition, source)"),
        operations.replace("&created)", "&target)"),
        operations.replace("previous, &source, &target", "previous, &target, &source"),
    ] {
        assert!(artifact(&idl, &invalid, CONSTRAINTS).is_err());
    }
    let read_only = idl.replace("@ea::writes(\"::example::Binding\")", "");
    assert!(artifact(&read_only, &operations, CONSTRAINTS).is_err());
}
