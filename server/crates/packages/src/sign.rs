//! Package signatures and the keys a user trusts (PRD 2.0 §4.1, §22).
//!
//! Each published version may carry `ingenious.package.sig` beside its
//! manifest: an Ed25519 signature over the manifest's exact bytes. The
//! manifest holds the archive's integrity, so the signature covers the
//! package's files, permissions and dependencies alike. A key is written
//! as the base64 of its 32 public bytes, and the user lists the keys they
//! trust, by name, in `trusted-keys.json` in the data folder.

use std::path::{Path, PathBuf};

use base64::Engine;
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::{Deserialize, Serialize};

/// The signature file beside a manifest.
pub const SIGNATURE_FILE: &str = "ingenious.package.sig";
/// The file, in the data folder, that lists the trusted keys.
pub const TRUST_FILE: &str = "trusted-keys.json";
/// The format of both files.
pub const SIGN_FORMAT: u32 = 1;

/// `ingenious.package.sig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignatureFile {
    pub format: u32,
    /// The signer's public key, base64.
    pub key: String,
    /// The Ed25519 signature over the manifest's bytes, base64.
    pub signature: String,
}

/// A key the user trusts, with the name they gave it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrustedKey {
    pub name: String,
    pub key: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TrustFile {
    format: u32,
    keys: Vec<TrustedKey>,
}

/// Which signers a store accepts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Trust {
    pub keys: Vec<TrustedKey>,
    /// Whether a package with no signature may be installed.
    pub allow_unsigned: bool,
}

impl Trust {
    /// The trusted key `key`, if any.
    pub fn key(&self, key: &str) -> Option<&TrustedKey> {
        self.keys.iter().find(|k| k.key == key)
    }
}

/// Why a signature or the trusted keys could not be used.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SignError {
    #[error("{path} is not a valid signature file: {error}")]
    File { path: PathBuf, error: String },
    #[error("`{0}` is not an Ed25519 public key (32 bytes, base64)")]
    Key(String),
    #[error("the signature does not match the manifest for key {0}")]
    Mismatch(String),
    #[error("could not use {path}: {error}")]
    Io { path: PathBuf, error: String },
}

fn engine() -> base64::engine::GeneralPurpose {
    base64::engine::general_purpose::STANDARD
}

/// Reads a signature file's text.
pub fn parse_signature(path: &Path, text: &str) -> Result<SignatureFile, SignError> {
    let file: SignatureFile = serde_json::from_str(text).map_err(|e| SignError::File {
        path: path.to_owned(),
        error: e.to_string(),
    })?;
    if file.format != SIGN_FORMAT {
        return Err(SignError::File {
            path: path.to_owned(),
            error: format!("format {} is not {SIGN_FORMAT}", file.format),
        });
    }
    Ok(file)
}

/// Checks that `signature` is `key`'s signature of `manifest`.
pub fn verify(manifest: &[u8], signature: &SignatureFile) -> Result<(), SignError> {
    let key = decode_key(&signature.key)?;
    let bytes = engine()
        .decode(&signature.signature)
        .map_err(|_| SignError::Mismatch(signature.key.clone()))?;
    UnparsedPublicKey::new(&ED25519, key)
        .verify(manifest, &bytes)
        .map_err(|_| SignError::Mismatch(signature.key.clone()))
}

/// Signs `manifest` with an Ed25519 key in PKCS#8 form.
pub fn sign(pkcs8: &[u8], manifest: &[u8]) -> Result<SignatureFile, SignError> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|e| SignError::Key(format!("the private key cannot be read ({e})")))?;
    Ok(SignatureFile {
        format: SIGN_FORMAT,
        key: engine().encode(pair.public_key().as_ref()),
        signature: engine().encode(pair.sign(manifest).as_ref()),
    })
}

/// A new Ed25519 key in PKCS#8 form, for a publisher.
pub fn generate_key() -> Vec<u8> {
    let random = ring::rand::SystemRandom::new();
    Ed25519KeyPair::generate_pkcs8(&random)
        .expect("the system random source works")
        .as_ref()
        .to_vec()
}

/// The public key of a PKCS#8 private key, base64.
pub fn public_key(pkcs8: &[u8]) -> Result<String, SignError> {
    let pair = Ed25519KeyPair::from_pkcs8(pkcs8)
        .map_err(|e| SignError::Key(format!("the private key cannot be read ({e})")))?;
    Ok(engine().encode(pair.public_key().as_ref()))
}

/// Checks that `key` is a base64 Ed25519 public key.
pub fn decode_key(key: &str) -> Result<Vec<u8>, SignError> {
    engine()
        .decode(key.trim())
        .ok()
        .filter(|bytes| bytes.len() == 32)
        .ok_or_else(|| SignError::Key(key.to_owned()))
}

/// The keys listed in `data_dir`'s trust file; none when it is missing.
pub fn load_trusted(data_dir: &Path) -> Result<Vec<TrustedKey>, SignError> {
    let path = data_dir.join(TRUST_FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => {
            return Err(SignError::Io {
                path,
                error: e.to_string(),
            })
        }
    };
    let file: TrustFile = serde_json::from_str(&text).map_err(|e| SignError::File {
        path: path.clone(),
        error: e.to_string(),
    })?;
    if file.format != SIGN_FORMAT {
        return Err(SignError::File {
            path,
            error: format!("format {} is not {SIGN_FORMAT}", file.format),
        });
    }
    Ok(file.keys)
}

/// Adds `key` under `name` to `data_dir`'s trust file, replacing the name
/// of a key already there.
pub fn add_trusted(data_dir: &Path, name: &str, key: &str) -> Result<(), SignError> {
    decode_key(key)?;
    let mut keys = load_trusted(data_dir)?;
    keys.retain(|k| k.key != key.trim());
    keys.push(TrustedKey {
        name: name.trim().to_owned(),
        key: key.trim().to_owned(),
    });
    keys.sort_by(|a, b| a.name.cmp(&b.name));
    let path = data_dir.join(TRUST_FILE);
    let io = |e: std::io::Error| SignError::Io {
        path: path.clone(),
        error: e.to_string(),
    };
    std::fs::create_dir_all(data_dir).map_err(io)?;
    let file = TrustFile {
        format: SIGN_FORMAT,
        keys,
    };
    let mut text = serde_json::to_string_pretty(&file).expect("the trust file serializes");
    text.push('\n');
    std::fs::write(&path, text).map_err(io)
}
