use eac::{Source, compile_with_imports, sign, verify, verify_with_imports};
use ed25519_dalek::SigningKey;

const IDL: &str = include_str!("fixtures/transition/inventory.idl");
const C: &str = include_str!("fixtures/transition/inventory.c");

fn build(module: &str, idl: &str, c: &str, imports: &[&[u8]]) -> eac::Result<Vec<u8>> {
    compile_with_imports(
        module,
        "1.0.0",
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

fn inventory(idl: &str, c: &str) -> eac::Result<Vec<u8>> {
    build("::inventory", idl, c, &[])
}

#[test]
fn compiles_and_signs_object_updates_and_destruction_with_typed_references() {
    let key = SigningKey::from_bytes(&[7; 32]);
    let unsigned = inventory(IDL, C).unwrap();
    let signed = sign(&unsigned, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();

    let changed = C.replace(
        "request->value, {request->active, request->flags}",
        "12u, {request->active, request->flags}",
    );
    let changed = inventory(IDL, &changed).unwrap();
    assert_ne!(&unsigned[24..56], &changed[24..56]);
}

#[test]
fn requires_the_transition_role_declared_writes_and_exact_target_types() {
    let without_writes = IDL.replace("@ea::writes(\"::inventory::Item\")", "");
    assert!(
        inventory(&without_writes, C)
            .unwrap_err()
            .to_string()
            .contains("declared writes target")
    );

    let wrong_reference = C.replace("ref = request->target", "ref = request->other");
    assert!(
        inventory(IDL, &wrong_reference)
            .unwrap_err()
            .to_string()
            .contains("incompatible EA types")
    );

    let raw_integer_ref = C.replace(
        "destroy(transition, request->target)",
        "destroy(transition, request->value)",
    );
    assert!(
        inventory(IDL, &raw_integer_ref)
            .unwrap_err()
            .to_string()
            .contains("requires a reference to the declared target type")
    );

    let wrong_attributes = C.replace(
        "const ea_inventory_Item_t replacement",
        "const ea_inventory_Other_t replacement",
    );
    assert!(
        inventory(IDL, &wrong_attributes)
            .unwrap_err()
            .to_string()
            .contains("local attributes value of the target type")
    );

    let wrong_role = C.replace(
        "if (request->active)",
        "if (ea_inventory_Item_destroy(ctx, request->target) != Ok)",
    );
    assert!(
        inventory(IDL, &wrong_role)
            .unwrap_err()
            .to_string()
            .contains("requires a Transition")
    );
}

#[test]
fn rejects_untyped_wrappers_and_protected_nested_reference_attributes() {
    let bad_wrapper = IDL.replace(
        "struct ItemRef { ea::ObjectRef value; };",
        "struct ItemRef { uint64 value; };",
    );
    assert!(
        inventory(&bad_wrapper, C)
            .unwrap_err()
            .to_string()
            .contains("one ea::ObjectRef value field")
    );
    let bad_target = IDL.replace(
        "@ea::reference(\"::inventory::Item\")",
        "@ea::reference(\"::inventory::Details\")",
    );
    assert!(
        inventory(&bad_target, C)
            .unwrap_err()
            .to_string()
            .contains("must target a protected object")
    );
    let bad_attributes = IDL.replace("struct Details {", "struct Details { ItemRef owner;");
    assert!(
        inventory(&bad_attributes, C)
            .unwrap_err()
            .to_string()
            .contains("protected attributes cannot contain references")
    );
    let forged = C.replace(
        "const ea_inventory_ItemRef_t ref = request->target;",
        "const ea_inventory_ItemRef_t ref = { 1u, 2u };",
    );
    assert!(
        inventory(IDL, &forged)
            .unwrap_err()
            .to_string()
            .contains("brace initializer requires a record type")
    );
    let generic_member = C.replace("ref = request->target", "ref = request->target.value");
    assert!(
        inventory(IDL, &generic_member)
            .unwrap_err()
            .to_string()
            .contains("member access requires a record")
    );
}

#[test]
fn can_pin_a_foreign_object_and_its_reference_in_a_transition() {
    let owner = inventory(IDL, C).unwrap();
    let idl = r#"
        module maintenance {
            struct Request { ::inventory::ItemRef item; };
            interface Operations {
                @ea::effect
                @ea::writes("::inventory::Item")
                ea::OperationResult retire(in Request request);
            };
        };
    "#;
    let c = r#"
        ea_policy_result_t ea_maintenance_Operations_retire_authorize(
            const ea_context_t *ctx, const ea_maintenance_Request_t *request) {
            return Pass;
        }

        ea_policy_result_t ea_maintenance_Operations_retire_transition(
            const ea_context_t *ctx, const ea_maintenance_Request_t *request,
            ea_transition_t *transition) {
            if (ea_inventory_Item_destroy(transition, request->item) != Ok)
                return Error;
            return Pass;
        }
    "#;
    let key = SigningKey::from_bytes(&[3; 32]);
    let compiled = build("::maintenance", idl, c, &[&owner]).unwrap();
    let signed = sign(&compiled, &key).unwrap();
    verify_with_imports(&signed, key.verifying_key().as_bytes(), &[&owner]).unwrap();
}

#[test]
fn creates_a_typed_object_and_uses_the_reference_only_after_success() {
    let guarded = r#"
    ea_inventory_ItemRef_t created;
    if (ea_inventory_Item_create(transition, &replacement, &created) != Ok)
        return Error;
    if (ea_inventory_Item_update(transition, created, &replacement) != Ok)"#;
    let policy = C
        .replace(
            "    const ea_inventory_ItemRef_t ref = request->target;\n",
            "",
        )
        .replace(
            "    if (ea_inventory_Item_update(transition, ref, &replacement) != Ok)",
            guarded,
        );
    let artifact = inventory(IDL, &policy).unwrap();
    assert!(
        artifact
            .windows(4)
            .any(|instruction| instruction == [0x83, 0x18, 0x34, 20])
    );
    let key = SigningKey::from_bytes(&[7; 32]);
    let signed = sign(&artifact, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();

    let wrong_branch = policy.replace(
        "create(transition, &replacement, &created) != Ok",
        "create(transition, &replacement, &created) == Ok",
    );
    assert!(
        inventory(IDL, &wrong_branch)
            .unwrap_err()
            .to_string()
            .contains("reference may be uninitialized")
    );

    let ignored_status = policy.replace(
        "    if (ea_inventory_Item_create(transition, &replacement, &created) != Ok)\n        return Error;",
        "    ea_api_status_t status = ea_inventory_Item_create(transition, &replacement, &created);",
    );
    assert!(
        inventory(IDL, &ignored_status)
            .unwrap_err()
            .to_string()
            .contains("reference may be uninitialized")
    );

    let wrong_out = policy.replace(
        "ea_inventory_ItemRef_t created;",
        "ea_inventory_OtherRef_t created;",
    );
    assert!(
        inventory(IDL, &wrong_out)
            .unwrap_err()
            .to_string()
            .contains("mutable output of the target reference type")
    );
}

#[test]
fn compiles_declared_object_reads_with_typed_outputs() {
    let idl = IDL.replace(
        "        @ea::writes(\"::inventory::Item\")",
        "        @ea::writes(\"::inventory::Item\")\n        @ea::reads(\"::inventory::Item\")",
    );
    let anchor = "    if (request->flags > 5u)\n        return Reject;";
    let reads = r#"
    uint64_t size = 0;
    if (ea_inventory_Item_count(ea_context_before(ctx), &size) != Ok)
        return Error;
    if (size == 0u)
        return Reject;
    ea_inventory_ItemRef_t selected;
    if (ea_inventory_Item_ref_at(ea_context_before(ctx), 0u, &selected) != Ok)
        return Error;
    bool exists = false;
    if (ea_inventory_Item_exists(ea_context_before(ctx), selected, &exists) != Ok)
        return Error;
    ea_inventory_Item_t item = { 0u, { false, 0u } };
    if (ea_inventory_Item_read(ea_context_before(ctx), selected, &item) != Ok)
        return Error;
    if (!exists || item.value < request->value)
        return Reject;"#;
    let policy = C.replace(anchor, reads);
    let artifact = inventory(&idl, &policy).unwrap();
    for host in 10..=13 {
        assert!(
            artifact
                .windows(4)
                .any(|bytes| bytes == [0x83, 0x18, 0x34, host])
        );
    }
    let key = SigningKey::from_bytes(&[7; 32]);
    let signed = sign(&artifact, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();

    assert!(
        inventory(IDL, &policy)
            .unwrap_err()
            .to_string()
            .contains("declared reads target")
    );
    let unguarded = policy.replace(
        "_ref_at(ea_context_before(ctx), 0u, &selected) !=",
        "_ref_at(ea_context_before(ctx), 0u, &selected) ==",
    );
    assert!(
        inventory(&idl, &unguarded)
            .unwrap_err()
            .to_string()
            .contains("reference may be uninitialized")
    );
    let wrong_object = policy.replace(
        "_exists(ea_context_before(ctx), selected,",
        "_exists(ea_context_before(ctx), request->other,",
    );
    assert!(
        inventory(&idl, &wrong_object)
            .unwrap_err()
            .to_string()
            .contains("reference to its target type")
    );
    let wrong_output = policy.replace(
        "_read(ea_context_before(ctx), selected, &item)",
        "_read(ea_context_before(ctx), selected, &size)",
    );
    assert!(
        inventory(&idl, &wrong_output)
            .unwrap_err()
            .to_string()
            .contains("mutable output of the declared type")
    );
}

const OWNER: &str = r#"
    @ea::reference_field(
        role = ea::REF_ROLE_OWNER,
        retention = ea::REF_RETENTION_STRONG,
        has_dependency = FALSE,
        authority = ea::REF_AUTH_OWNER_INPUT,
        revocation = ea::REF_REVOKE_OWNER_BINDING)
    OtherRef owner;"#;

#[test]
fn reference_fields_are_signed_and_preserved_across_imports() {
    let idl = IDL.replace("struct Item {", &format!("struct Item {{ {OWNER}"));
    let c = C.replace(
        "request->value, {request->active",
        "request->other, request->value, {request->active",
    );
    let module = inventory(&idl, &c).unwrap();
    assert!(
        module
            .windows(8)
            .any(|w| w == [0x81, 0x86, 0, 1, 1, 0xf4, 1, 1])
    );
    let different = inventory(&idl.replace("FALSE", "TRUE"), &c).unwrap();
    assert_ne!(&module[24..56], &different[24..56]);
    let key = SigningKey::from_bytes(&[5; 32]);
    let signed = sign(&module, &key).unwrap();
    verify(&signed, key.verifying_key().as_bytes()).unwrap();

    let consumer = r#"module reader {
        interface Ops {
            @ea::invariant
            @ea::reads("::inventory::Item")
            ea::PolicyResult active();
        };
    };"#;
    let policy = r#"ea_policy_result_t ea_reader_Ops_active_invariant(const ea_state_t *state)
    {
        uint64_t count = 0u;
        if (ea_inventory_Item_count(state, &count) != Ok)
            return Error;
        return Pass;
    }"#;
    let linked = build("::reader", consumer, policy, &[&signed]).unwrap();
    assert!(
        linked
            .windows(8)
            .any(|w| w == [0x81, 0x86, 0, 1, 1, 0xf4, 1, 1])
    );
}

#[test]
fn rejects_invalid_reference_field_metadata() {
    for invalid in [
        OWNER.replace("OtherRef owner", "uint64 owner"),
        OWNER.replace("role =", "authority ="),
        OWNER.replace("FALSE", "1"),
        OWNER.replace("REF_ROLE_OWNER", "REF_AUTH_NONE"),
        OWNER.replace("REF_REVOKE_OWNER_BINDING", "UNKNOWN"),
        "OtherRef owner;".into(),
    ] {
        let idl = IDL.replace("struct Other {", &format!("struct Other {{ {invalid}"));
        assert!(inventory(&idl, C).is_err(), "{invalid}");
    }

    let plain = IDL.replace("struct Request {", &format!("struct Request {{ {OWNER}"));
    assert!(inventory(&plain, C).is_err());
}
