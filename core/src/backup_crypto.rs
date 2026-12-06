//! Backup encryption.
//!
//! The user picks a backup password once. From it (with Argon2id and a random
//! salt) we derive an X25519 key pair and keep only the **public** half and the
//! salt in the settings. Every backup is then sealed to that public key: a
//! fresh ephemeral key pair gives a shared secret, HKDF-SHA256 turns it into a
//! one-time key, and XChaCha20-Poly1305 encrypts the archive. So scheduled
//! backups need no secret on the device, and opening a backup needs the
//! password: nothing stored here (or on Google Drive) can decrypt one.
//!
//! File layout: `MAGIC`, header length (u32 little-endian), header JSON, then
//! the ciphertext with its tag. The magic and header are authenticated as
//! associated data, so neither can be changed without detection.

use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::db::{get_setting, now_string, set_setting};
use crate::error::{CoreError, Result, invalid};

/// Settings key of the stored [`BackupKey`]. Not a device setting: it travels
/// with the data, so a restored copy keeps sealing backups to the same password.
pub const KEY_SETTING: &str = "backup.key";
pub const MIN_PASSWORD_CHARS: usize = 8;
const MAGIC: &[u8; 8] = b"OBCRYPT\x01";
const HKDF_INFO: &[u8] = b"OpenBill backup v1";
/// Argon2id cost for new keys: 64 MiB, 3 passes.
const DEFAULT_M_KIB: u32 = 64 * 1024;
const DEFAULT_T: u32 = 3;
/// Limits on costs read from a file, so a crafted file can't exhaust memory.
const MAX_M_KIB: u32 = 1024 * 1024;
const MAX_T: u32 = 16;
const MAX_HEADER: usize = 64 * 1024;

/// How the key is derived from the password.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kdf {
    pub m_kib: u32,
    pub t: u32,
    pub p: u32,
    /// Base64.
    pub salt: String,
}

/// What the device keeps: enough to seal backups, nothing to open them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupKey {
    pub kdf: Kdf,
    /// X25519 public key, base64.
    pub public: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Header {
    app: String,
    created_at: String,
    kdf: Kdf,
    recipient: String,
    ephemeral: String,
    nonce: String,
}

/// The current backup key, if a backup password has been set.
pub fn get_key(conn: &Connection) -> Result<Option<BackupKey>> {
    match get_setting(conn, KEY_SETTING)? {
        Some(json) => Ok(Some(serde_json::from_str(&json)?)),
        None => Ok(None),
    }
}

/// Sets (or replaces) the backup password. Backups made earlier still need
/// the password they were made with.
pub fn set_password(conn: &Connection, password: &str, confirm: &str) -> Result<BackupKey> {
    let key = new_key(password, confirm)?;
    store_key(conn, &key)?;
    Ok(key)
}

/// Makes the key for a new backup password without storing it. This is the
/// slow part (Argon2), so front-ends can run it off the UI thread.
pub fn new_key(password: &str, confirm: &str) -> Result<BackupKey> {
    if password.chars().count() < MIN_PASSWORD_CHARS {
        return invalid(format!(
            "Use at least {MIN_PASSWORD_CHARS} characters for the backup password."
        ));
    }
    if password != confirm {
        return invalid("The two passwords don't match.");
    }
    let mut salt = [0u8; 16];
    random(&mut salt)?;
    let kdf = Kdf {
        m_kib: DEFAULT_M_KIB,
        t: DEFAULT_T,
        p: 1,
        salt: STANDARD.encode(salt),
    };
    let secret = derive_secret(password, &kdf)?;
    Ok(BackupKey {
        public: STANDARD.encode(PublicKey::from(&secret).as_bytes()),
        kdf,
        created_at: now_string(),
    })
}

pub fn store_key(conn: &Connection, key: &BackupKey) -> Result<()> {
    set_setting(conn, KEY_SETTING, &serde_json::to_string(key)?)
}

/// True when `bytes` (the start of a file is enough) is an encrypted backup.
pub fn is_encrypted(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// When an encrypted backup was made, read without the password.
pub fn created_at(bytes: &[u8]) -> Result<String> {
    Ok(parse(bytes)?.0.created_at)
}

/// Seals `plain` to `key`.
pub fn encrypt(plain: &[u8], key: &BackupKey, created_at: &str) -> Result<Vec<u8>> {
    let recipient = PublicKey::from(decode32(&key.public)?);
    let mut eph_bytes = [0u8; 32];
    random(&mut eph_bytes)?;
    let ephemeral = StaticSecret::from(eph_bytes);
    let eph_public = PublicKey::from(&ephemeral);
    let mut nonce = [0u8; 24];
    random(&mut nonce)?;

    let header = Header {
        app: "OpenBill".into(),
        created_at: created_at.into(),
        kdf: key.kdf.clone(),
        recipient: key.public.clone(),
        ephemeral: STANDARD.encode(eph_public.as_bytes()),
        nonce: STANDARD.encode(nonce),
    };
    let header_json = serde_json::to_vec(&header)?;
    let mut out = Vec::with_capacity(plain.len() + header_json.len() + 64);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(header_json.len() as u32).to_le_bytes());
    out.extend_from_slice(&header_json);

    let cipher = cipher_for(&ephemeral, &recipient, &eph_public, &recipient)?;
    let sealed = cipher
        .encrypt(&XNonce::from(nonce), Payload { msg: plain, aad: &out })
        .map_err(|_| CoreError::Crypto("Couldn't encrypt the backup.".into()))?;
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// Opens an encrypted backup with its password.
pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>> {
    let (header, body_start) = parse(bytes)?;
    let kdf = &header.kdf;
    if kdf.m_kib > MAX_M_KIB || kdf.t > MAX_T || kdf.t == 0 || kdf.p != 1 {
        return damaged();
    }
    let secret = derive_secret(password, kdf)?;
    let recipient = PublicKey::from(&secret);
    if STANDARD.encode(recipient.as_bytes()) != header.recipient {
        return invalid("Wrong backup password. Use the password that was set when this backup was made.");
    }
    let eph_public = PublicKey::from(decode32(&header.ephemeral).or_else(|_| damaged())?);
    let nonce: [u8; 24] = STANDARD
        .decode(&header.nonce)
        .ok()
        .and_then(|n| n.try_into().ok())
        .map_or_else(damaged, Ok)?;
    let cipher = cipher_for(&secret, &eph_public, &eph_public, &recipient)?;
    cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: &bytes[body_start..],
                aad: &bytes[..body_start],
            },
        )
        .or_else(|_| damaged())
}

/// One-time cipher from a Diffie-Hellman exchange between `ours` and
/// `theirs`. The HKDF salt binds both public keys (ephemeral, recipient), so
/// the sealing and the opening side derive the same key.
fn cipher_for(
    ours: &StaticSecret,
    theirs: &PublicKey,
    eph_public: &PublicKey,
    recipient: &PublicKey,
) -> Result<XChaCha20Poly1305> {
    let shared = ours.diffie_hellman(theirs);
    if !shared.was_contributory() {
        return damaged();
    }
    let mut salt = Vec::with_capacity(64);
    salt.extend_from_slice(eph_public.as_bytes());
    salt.extend_from_slice(recipient.as_bytes());
    let mut key = [0u8; 32];
    Hkdf::<Sha256>::new(Some(&salt), shared.as_bytes())
        .expand(HKDF_INFO, &mut key)
        .map_err(|_| CoreError::Crypto("Key derivation failed.".into()))?;
    Ok(XChaCha20Poly1305::new(&key.into()))
}

fn derive_secret(password: &str, kdf: &Kdf) -> Result<StaticSecret> {
    let salt = STANDARD.decode(&kdf.salt).or_else(|_| damaged())?;
    let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(32))
        .map_err(|e| CoreError::Crypto(e.to_string()))?;
    let mut seed = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), &salt, &mut seed)
        .map_err(|e| CoreError::Crypto(e.to_string()))?;
    Ok(StaticSecret::from(seed))
}

fn parse(bytes: &[u8]) -> Result<(Header, usize)> {
    if !is_encrypted(bytes) || bytes.len() < MAGIC.len() + 4 {
        return invalid("That file is not an encrypted OpenBill backup.");
    }
    let len_at = MAGIC.len();
    let len = u32::from_le_bytes(bytes[len_at..len_at + 4].try_into().unwrap()) as usize;
    let start = len_at + 4;
    if len > MAX_HEADER || bytes.len() < start + len {
        return damaged();
    }
    let header: Header = serde_json::from_slice(&bytes[start..start + len]).or_else(|_| damaged())?;
    if header.app != "OpenBill" {
        return invalid("This backup was made by a different app.");
    }
    Ok((header, start + len))
}

fn decode32(b64: &str) -> Result<[u8; 32]> {
    STANDARD
        .decode(b64)
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| CoreError::Crypto("Invalid backup key.".into()))
}

fn random(buf: &mut [u8]) -> Result<()> {
    getrandom::fill(buf).map_err(|e| CoreError::Crypto(e.to_string()))
}

fn damaged<T>() -> Result<T> {
    invalid("The backup is damaged and can't be opened.")
}
