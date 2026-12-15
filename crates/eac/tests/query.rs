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
            "out->reading.amount = EA_POLICY_PASS;",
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
        "if (!request->enabled) return EA_POLICY_REJECT; else *value = request->threshold;",
    );
    query(IDL, &early_failure).unwrap();
    let inverse = C.replace(
        "*value = request->threshold;",
        "if (request->enabled) *value = request->threshold; else return EA_POLICY_REJECT;",
    );
    query(IDL, &inverse).unwrap();
}
