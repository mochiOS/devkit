use eac::{Source, bind_c, bind_rust};
use std::fs;
use std::process::Command;

const QUERY: &str = include_str!("fixtures/compiler/query.idl");
const EFFECT: &str = include_str!("fixtures/transition/inventory.idl");

fn idl(text: &str) -> [Source<'_>; 1] {
    [Source {
        name: "module.idl",
        text,
    }]
}

#[test]
fn checks_enum_constants_against_emitted_c_names() {
    let declaration = |text: &str| format!("module names {{ {text} }};");
    let query = |text: &str| {
        QUERY.replace(
            "module measurement {",
            &format!("module measurement {{ {text}"),
        )
    };
    let effect =
        |text: &str| EFFECT.replace("module inventory {", &format!("module inventory {{ {text}"));
    for source in [
        declaration("enum Mode { t };"),
        declaration("enum A { b_c }; enum A_b { c };"),
        declaration("enum A { b_t }; struct A_b { uint64 value; };"),
        "module object { struct ref { uint64 id; }; };".to_owned(),
        query("enum Flags { decode };").replace("boolean accepted;", "Flags accepted;"),
        query("enum Flags { encode };").replace("boolean enabled;", "Flags enabled;"),
        query("enum Queries { report_submit };"),
        query("enum Queries { report_authorize };"),
        query("enum Queries { report_decode_reply };"),
        effect("enum Operations { revise_transition };"),
        effect("enum Item_ref { check };"),
    ] {
        let error = bind_c(None, &idl(&source), &[]).unwrap_err();
        assert!(error.to_string().contains("collid"), "{error}");
    }
    let unused = declaration("enum Mode { encode, decode, submit };");
    assert!(bind_c(None, &idl(&unused), &[]).is_ok());
}

#[test]
fn generates_native_policy_types_and_typed_client_wrappers() {
    let query = bind_c(None, &idl(QUERY), &[]).unwrap();
    let effect = bind_c(None, &idl(EFFECT), &[]).unwrap();
    assert!(query.contains("ea_measurement_Reading_t reading;"));
    assert!(query.contains("ea_measurement_Queries_report_query(const ea_context_t *context, const ea_measurement_Request_t *request, ea_measurement_Report_t *value);"));
    assert!(query.contains("ea_measurement_Queries_report_status("));
    assert!(query.contains("wire.remaining != 0"));
    assert!(effect.contains("typedef struct { ea_object_ref_t value; } ea_inventory_ItemRef_t;"));
    assert!(effect.contains("ea_inventory_Item_update(ea_transition_t *, ea_inventory_ItemRef_t, const ea_inventory_Item_t *);"));
    assert!(!effect.contains("ea_inventory_Operations_revise_status("));
}

#[test]
fn creates_a_header_without_replacing_existing_sources() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("module.idl"), QUERY).unwrap();
    let bind = || {
        Command::new(env!("CARGO_BIN_EXE_eac"))
            .current_dir(dir)
            .args([
                "bind",
                "--idl",
                "module.idl",
                "--lang",
                "c",
                "--out-dir",
                "generated",
            ])
            .output()
            .unwrap()
    };
    let result = bind();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let header = dir.join("generated/effect.h");
    assert_eq!(
        fs::read_to_string(&header).unwrap(),
        bind_c(None, &idl(QUERY), &[]).unwrap()
    );
    fs::write(&header, "existing native source").unwrap();
    assert_eq!(bind().status.code(), Some(3));
    assert_eq!(
        fs::read_to_string(&header).unwrap(),
        "existing native source"
    );
}

#[test]
fn writes_rust_types_and_checked_result_wrappers() {
    let expected = bind_rust(None, &idl(QUERY), &[]).unwrap();
    assert!(expected.contains("pub field_reading: ea_measurement_Reading_t"));
    assert!(expected.contains("pub fn ea_measurement_Queries_report_status"));
    assert!(expected.contains("reply.result.key != key"));
    assert!(expected.contains("wire.remaining.is_empty()"));
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path();
    fs::write(dir.join("module.idl"), QUERY).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_eac"))
        .current_dir(dir)
        .args([
            "bind",
            "--idl",
            "module.idl",
            "--lang",
            "rust",
            "--out-dir",
            "generated",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        fs::read_to_string(dir.join("generated/effect.rs")).unwrap(),
        expected
    );
}
