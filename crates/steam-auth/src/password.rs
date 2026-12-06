//! Password encryption for `BeginAuthSessionViaCredentials`.
//!
//! Steam sends an RSA public key as hex strings. The password is encrypted with
//! PKCS#1 v1.5 padding and sent base64-encoded.

use base64::Engine as _;
use rsa::{BoxedUint, PublicKey};

use crate::{Error, Result};

pub(crate) fn encrypt_password(modulus_hex: &str, exponent_hex: &str, password: &str) -> Result<String> {
    let key = public_key(modulus_hex, exponent_hex)?;
    let encrypted = key
        .pkcs1v15_encrypt(password.as_bytes())
        .map_err(|e| Error::Encrypt(e.to_string()))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(encrypted))
}

fn public_key(modulus_hex: &str, exponent_hex: &str) -> Result<PublicKey> {
    let n = hex_to_uint(modulus_hex)?;
    let e = hex_to_uint(exponent_hex)?;
    PublicKey::new(n, e).map_err(|e| Error::BadKey(e.to_string()))
}

fn hex_to_uint(hex: &str) -> Result<BoxedUint> {
    let bytes = decode_hex(hex).ok_or_else(|| Error::BadKey(format!("not hex: {hex:.16}…")))?;
    let bits = (bytes.len() as u32 * 8).max(64);
    BoxedUint::from_be_slice(&bytes, bits).map_err(|e| Error::BadKey(format!("{e:?}")))
}

fn decode_hex(hex: &str) -> Option<Vec<u8>> {
    let hex = hex.trim();
    // Left-pad odd-length strings such as "10001".
    let padded;
    let hex = if hex.len() % 2 == 1 {
        padded = format!("0{hex}");
        padded.as_str()
    } else {
        hex
    };
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use rsa::traits::PublicKeyParts;
    use rsa::{Generate, PrivateKey};

    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn hex_decoding() {
        assert_eq!(decode_hex("010001"), Some(vec![1, 0, 1]));
        assert_eq!(decode_hex("10001"), Some(vec![1, 0, 1]));
        assert_eq!(decode_hex("zz"), None);
    }

    #[test]
    fn encrypted_password_decrypts() {
        let private = PrivateKey::generate();
        let public = private.to_public_key();
        let n = to_hex(&public.n().to_be_bytes());
        let e = to_hex(&public.e().to_be_bytes());

        let b64 = encrypt_password(&n, &e, "hunter2").unwrap();
        let ciphertext = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        assert_eq!(private.pkcs1v15_decrypt(&ciphertext).unwrap(), b"hunter2");
    }

    #[test]
    fn rejects_garbage_key() {
        assert!(encrypt_password("nothex", "010001", "x").is_err());
    }
}
