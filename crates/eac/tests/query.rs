use eac::{Source, compile, sign, verify};
use ed25519_dalek::SigningKey;

const IDL: &str = include_str!("fixtures/compiler/query.idl");
const C: &str = include_str!("fixtures/compiler/query.c");

fn query(idl: &str, c: &str) -> eac::Result<Vec<u8>> {
    compile(
        "::measurement",
        "1.0.0",
        &[Source {
            name: "query.idl",
            text: idl,
        }],
        &[Source {
            name: "query.c",
            text: c,
        }],
    )
}

#[test]
fn query_cannot_read_a_transition_candidate() {
    query(IDL, C).unwrap();
    assert!(query(IDL, &C.replace("ea_context_before", "ea_context_after")).is_err());

    let idl = IDL.replace(
        "interface Queries {",
        r#"interface Queries {
        @ea::operation_constraint("::measurement::Queries::report")
        @ea::reads("::measurement::Sample")
        ea::PolicyResult gate();"#,
    );
    let gate = r#"
ea_policy_result_t ea_measurement_Queries_gate_constraint(
    const ea_context_t *ctx, const ea_measurement_Request_t *request)
{
    uint64_t n = 0u;
    if (ea_measurement_Sample_count(ea_context_before(ctx), &n) != Ok) return Error;
    return Pass;
}"#;
    query(&idl, &format!("{C}{gate}")).unwrap();
    let invalid = gate.replace("ea_context_before", "ea_context_after");
    assert!(query(&idl, &format!("{C}{invalid}")).is_err());
}

#[test]
fn compiles_signs_and_verifies_scalar_and_nested_record_queries() {
    let unsigned = query(IDL, C).unwrap();
    let key = SigningKey::from_bytes(&[2; 32]);
    let signed = sign(&unsigned, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();
    let different = query(
        IDL,
        &C.replace(
            "out->reading.amount = count;",
            "out->reading.amount = request->threshold;",
        ),
    )
    .unwrap();
    assert_ne!(&different[24..56], &unsigned[24..56]);
}

#[test]
fn requires_typed_query_outputs_and_valid_positive_budgets() {
    for idl in [
        IDL.replace("@ea::return_budget(deliveries = 1, bytes = 32)", ""),
        IDL.replace("bytes = 32", "bytes = 0"),
        IDL.replace("bytes = 32", "bytes = \"32\""),
        IDL.replace("bytes = 32", "deliveries = 32"),
        IDL.replace("@ea::reads", "@ea::writes"),
        IDL.replace("Report report", "Sample report"),
    ] {
        assert!(query(&idl, C).is_err(), "{idl}");
    }
    for c in [
        C.replace("uint64_t *value", "uint32_t *value"),
        C.replace("uint64_t *value", "const uint64_t *value"),
        C.replace(
            "out->reading.amount = count;",
            "out->reading.amount = Pass;",
        ),
        C.replace(
            "out->reading.amount = count;",
            "out->reading.amount = out->reading.amount;",
        ),
    ] {
        assert!(query(IDL, &c).is_err(), "{c}");
    }
}

#[test]
fn checks_output_initialization_on_every_success_path() {
    for c in [
        C.replace("out->reading.high = false;", ""),
        C.replace(
            "out->reading.amount = count;",
            "if (request->enabled) out->reading.amount = count;",
        ),
        C.replace(
            "out->reading.amount = count;",
            "while (request->enabled) out->reading.amount = count;",
        ),
        C.replace(
            "*value = request->threshold;",
            "if (request->enabled) *value = request->threshold;",
        ),
    ] {
        assert!(
            query(IDL, &c)
                .unwrap_err()
                .to_string()
                .contains("must be initialized")
        );
    }

    let early_failure = C.replace(
        "*value = request->threshold;",
        "if (!request->enabled) return Reject; else *value = request->threshold;",
    );
    query(IDL, &early_failure).unwrap();
    let inverse = C.replace(
        "*value = request->threshold;",
        "if (request->enabled) *value = request->threshold; else return Reject;",
    );
    query(IDL, &inverse).unwrap();
}

#[test]
fn subject_is_an_opaque_reference() {
    let compile_subject = |body: &str| query(IDL, &C.replace("*value = request->threshold;", body));
    let bytes = compile_subject(
        "const ea_object_ref_t subject = ea_context_subject(ctx); *value = request->threshold;",
    )
    .unwrap();
    assert!(bytes.windows(5).any(|w| w == [0x83, 0x18, 0x34, 1, 0x80]));
    for body in [
        "*value = ea_context_subject(ctx);",
        "*value = ea_context_subject(ctx).id;",
        "const ea_object_ref_t subject = ea_context_subject(request); *value = 0u;",
    ] {
        assert!(compile_subject(body).is_err(), "{body}");
    }
}

#[test]
fn reads_request_key_from_context() {
    let compile_key = |body: &str| query(IDL, &C.replace("*value = request->threshold;", body));
    let bytes = compile_key(
        "const ea_request_key_t key = ea_context_request_key(ctx); *value = key.serial;",
    )
    .unwrap();
    assert!(bytes.windows(5).any(|w| w == [0x83, 0x18, 0x34, 6, 0x80]));
    let signer = SigningKey::from_bytes(&[3; 32]);
    verify(
        &sign(&bytes, &signer).unwrap(),
        signer.verifying_key().as_bytes(),
    )
    .unwrap();
    compile_key("*value = ea_context_request_key(ctx).serial;").unwrap();
    for body in [
        "*value = ea_context_request_key(ctx).scope;",
        "*value = ea_context_request_key(ctx).scope.id;",
        "*value = ea_context_request_key(request).serial;",
        "ea_request_key_t key = {0u, 1u}; *value = key.serial;",
    ] {
        assert!(compile_key(body).is_err(), "{body}");
    }
}

#[test]
fn writes_nested_arrays_of_records() {
    let idl = IDL.replace(
        "struct Report {",
        "struct Cell { uint64 amount; boolean valid; };
         typedef Cell Row[2]; typedef Row Grid[1]; struct Report { Grid grid;",
    );
    let body = "out->grid[0][1].amount = count;
        out->grid[0][0].valid = request->enabled;
        out->grid[0][0].amount = request->threshold;
        out->grid[0][1].valid = request->enabled;";
    let c = C.replace(
        "out->reading.amount = count;",
        &format!("out->reading.amount = count; {body}"),
    );
    let module = query(&idl, &c).unwrap();
    let key = SigningKey::from_bytes(&[2; 32]);
    verify(
        &sign(&module, &key).unwrap(),
        key.verifying_key().as_bytes(),
    )
    .unwrap();

    for target in [
        "[0][0].amount",
        "[0][2].amount",
        "[1][1].amount",
        "[0][count].amount",
        "[0][1].other",
    ] {
        assert!(
            query(&idl, &c.replace("[0][1].amount", target)).is_err(),
            "{target}"
        );
    }
}

#[test]
fn checks_fixed_array_types_and_output_coverage() {
    let idl = IDL
        .replace(
            "struct Request {",
            "typedef uint64 Tags[2]; struct Request { Tags tags;",
        )
        .replace("struct Report {", "struct Report { Tags tags;");
    let c = C.replace(
        "out->reading.amount = count;",
        "out->reading.amount = count;
        out->tags[0] = request->tags[request->threshold];
        out->tags[1] = request->tags[0];",
    );
    let module = query(&idl, &c).unwrap();
    let key = SigningKey::from_bytes(&[2; 32]);
    verify(
        &sign(&module, &key).unwrap(),
        key.verifying_key().as_bytes(),
    )
    .unwrap();

    for length in ["0", "65537", "true", "\"2\""] {
        assert!(query(&idl.replace("Tags[2]", &format!("Tags[{length}]")), &c).is_err());
    }
    for element in ["Tags", "Sample", "Unknown"] {
        assert!(query(&idl.replace("uint64 Tags", &format!("{element} Tags")), &c).is_err());
    }
    for index in ["0", "2", "count", "\"1\""] {
        assert!(
            query(
                &idl,
                &c.replace("out->tags[1]", &format!("out->tags[{index}]"))
            )
            .is_err()
        );
    }
}
