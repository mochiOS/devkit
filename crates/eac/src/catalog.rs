use crate::{
    Envelope, Error, MAX_IMPORT_BYTES, MAX_IMPORTS, Result, cbor,
    linkage::{Imports, Pin},
    verify_envelope,
};
use std::collections::BTreeMap;

/// Build the canonical module catalog consumed by the trusted boot loader.
/// Each signed artifact is matched with a public key supplied by the caller.
pub fn create_boot_catalog(modules: &[(&[u8], &[u8; 32])]) -> Result<Vec<u8>> {
    if modules.is_empty()
        || modules.len() > MAX_IMPORTS
        || modules
            .iter()
            .try_fold(0usize, |len, (data, _)| len.checked_add(data.len()))
            .is_none_or(|len| len > MAX_IMPORT_BYTES)
    {
        return Err(Error::Limit);
    }
    let mut keys = BTreeMap::new();
    for &(data, key) in modules {
        let envelope = Envelope::parse(data)?;
        verify_envelope(data, key, &envelope)?;
        let [name, ..] = cbor::decode(envelope.payload)?.array()?.fields::<9>()?;
        let name = name.text()?;
        if name.len() > 255 {
            return Err(Error::Limit);
        }
        if keys.insert(name, key).is_some() {
            return Err(Error::Source(format!("duplicate EAM module {name}")));
        }
    }

    let files: Vec<_> = modules.iter().map(|&(data, _)| data).collect();
    let imports = Imports::read(&files)?;
    // Treat the catalog as a reserved root importing every boot module.
    imports.check_inputs("::ea")?;
    let mut output = cbor::Encoder::default();
    output.array(modules.len());
    for (name, Pin { version, hash }) in imports.pins() {
        output.array(4);
        output.text(name);
        output.array(3);
        for part in version {
            output.uint(part);
        }
        output.bytes(&hash);
        output.bytes(keys[name]);
    }
    Ok(output.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{digest, encode_unsigned, sign};
    use ed25519_dalek::SigningKey;

    fn signed(
        name: &str,
        key: &SigningKey,
        required: Option<(&str, [u8; 32])>,
    ) -> (Vec<u8>, [u8; 32]) {
        let mut payload = cbor::Encoder::default();
        payload.array(9);
        payload.text(name);
        payload.array(3);
        for part in [1_u16, 0, 0] {
            payload.uint(part);
        }
        if let Some((name, hash)) = required {
            payload.array(1);
            payload.array(3);
            payload.text(name);
            payload.array(3);
            for part in [1_u16, 0, 0] {
                payload.uint(part);
            }
            payload.bytes(&hash);
        } else {
            payload.array(0);
        }
        for _ in 0..6 {
            payload.array(0);
        }
        let payload = payload.finish();
        (
            sign(&encode_unsigned(&payload).unwrap(), key).unwrap(),
            digest(&payload),
        )
    }

    #[test]
    fn catalog_is_canonical_and_verifies_the_complete_signed_dependency_set() {
        let a_key = SigningKey::from_bytes(&[7; 32]);
        let z_key = SigningKey::from_bytes(&[8; 32]);
        let (a, a_hash) = signed("::a", &a_key, None);
        let (z, z_hash) = signed("::z", &z_key, Some(("::a", a_hash)));
        let a_entry = (a.as_slice(), a_key.verifying_key().to_bytes());
        let z_entry = (z.as_slice(), z_key.verifying_key().to_bytes());
        let catalog =
            create_boot_catalog(&[(z_entry.0, &z_entry.1), (a_entry.0, &a_entry.1)]).unwrap();
        assert_eq!(
            catalog,
            create_boot_catalog(&[(a_entry.0, &a_entry.1), (z_entry.0, &z_entry.1)]).unwrap()
        );
        let entries = cbor::decode(&catalog).unwrap().array().unwrap();
        assert_eq!(entries.len(), 2);
        for (entry, (name, hash, key)) in entries
            .values()
            .zip([("::a", a_hash, a_entry.1), ("::z", z_hash, z_entry.1)])
        {
            let [module, version, digest, signer] =
                entry.unwrap().array().unwrap().fields().unwrap();
            assert_eq!(module.text().unwrap(), name);
            let version = version
                .array()
                .unwrap()
                .fields::<3>()
                .unwrap()
                .map(|part| part.uint().unwrap());
            assert_eq!(version, [1, 0, 0]);
            assert_eq!(digest.bytes().unwrap(), hash);
            assert_eq!(signer.bytes().unwrap(), key);
        }
        assert!(matches!(
            create_boot_catalog(&[(z_entry.0, &z_entry.1)]),
            Err(Error::Source(_))
        ));
        assert!(matches!(
            create_boot_catalog(&[(a_entry.0, &a_entry.1); 2]),
            Err(Error::Source(_))
        ));
        assert_eq!(
            create_boot_catalog(&[(a_entry.0, &z_entry.1)]),
            Err(Error::Signature)
        );
        let (wrong, _) = signed("::z", &z_key, Some(("::a", z_hash)));
        assert!(matches!(
            create_boot_catalog(&[(a_entry.0, &a_entry.1), (&wrong, &z_entry.1)]),
            Err(Error::Source(_))
        ));
    }
}
