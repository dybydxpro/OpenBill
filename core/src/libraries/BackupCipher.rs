use argon2::{Algorithm, Argon2, Params, Version};
use base64::{Engine, engine::general_purpose::STANDARD};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hkdf::Hkdf;
use sha2::Sha256;
use x25519_dalek::{PublicKey, StaticSecret};

use crate::dto::EncryptedBackupHeader;
use crate::libraries::{Clock, CoreError, Result};
use crate::models::{BackupKey, Kdf};

pub struct BackupCipher;

impl BackupCipher {
    pub const MIN_PASSWORD_CHARS: usize = 8;
    const MAGIC: &'static [u8; 8] = b"OBCRYPT\x01";
    const HKDF_INFO: &'static [u8] = b"OpenBill backup v1";
    const DEFAULT_M_KIB: u32 = 64 * 1024;
    const DEFAULT_T: u32 = 3;
    const MAX_M_KIB: u32 = 1024 * 1024;
    const MAX_T: u32 = 16;
    const MAX_HEADER: usize = 64 * 1024;

    pub fn new_key(password: &str, confirm: &str) -> Result<BackupKey> {
        if password.chars().count() < Self::MIN_PASSWORD_CHARS {
            return CoreError::invalid(format!(
                "Use at least {} characters for the backup password.",
                Self::MIN_PASSWORD_CHARS
            ));
        }
        if password != confirm {
            return CoreError::invalid("The two passwords don't match.");
        }
        let mut salt = [0u8; 16];
        Self::random(&mut salt)?;
        let kdf = Kdf {
            m_kib: Self::DEFAULT_M_KIB,
            t: Self::DEFAULT_T,
            p: 1,
            salt: STANDARD.encode(salt),
        };
        let secret = Self::derive_secret(password, &kdf)?;
        Ok(BackupKey {
            public: STANDARD.encode(PublicKey::from(&secret).as_bytes()),
            kdf,
            created_at: Clock::now_string(),
        })
    }

    pub fn is_encrypted(bytes: &[u8]) -> bool {
        bytes.starts_with(Self::MAGIC)
    }

    pub fn created_at(bytes: &[u8]) -> Result<String> {
        Ok(Self::parse(bytes)?.0.created_at)
    }

    pub fn encrypt(plain: &[u8], key: &BackupKey, created_at: &str) -> Result<Vec<u8>> {
        let recipient = PublicKey::from(Self::decode32(&key.public)?);
        let mut eph_bytes = [0u8; 32];
        Self::random(&mut eph_bytes)?;
        let ephemeral = StaticSecret::from(eph_bytes);
        let eph_public = PublicKey::from(&ephemeral);
        let mut nonce = [0u8; 24];
        Self::random(&mut nonce)?;

        let header = EncryptedBackupHeader {
            app: "OpenBill".into(),
            created_at: created_at.into(),
            kdf: key.kdf.clone(),
            recipient: key.public.clone(),
            ephemeral: STANDARD.encode(eph_public.as_bytes()),
            nonce: STANDARD.encode(nonce),
        };
        let header_json = serde_json::to_vec(&header)?;
        let mut out = Vec::with_capacity(plain.len() + header_json.len() + 64);
        out.extend_from_slice(Self::MAGIC);
        out.extend_from_slice(&(header_json.len() as u32).to_le_bytes());
        out.extend_from_slice(&header_json);

        let cipher = Self::cipher_for(&ephemeral, &recipient, &eph_public, &recipient)?;
        let sealed = cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: plain,
                    aad: &out,
                },
            )
            .map_err(|_| CoreError::Crypto("Couldn't encrypt the backup.".into()))?;
        out.extend_from_slice(&sealed);
        Ok(out)
    }

    pub fn decrypt(bytes: &[u8], password: &str) -> Result<Vec<u8>> {
        let (header, body_start) = Self::parse(bytes)?;
        let kdf = &header.kdf;
        if kdf.m_kib > Self::MAX_M_KIB || kdf.t > Self::MAX_T || kdf.t == 0 || kdf.p != 1 {
            return Self::damaged();
        }
        let secret = Self::derive_secret(password, kdf)?;
        let recipient = PublicKey::from(&secret);
        if STANDARD.encode(recipient.as_bytes()) != header.recipient {
            return CoreError::invalid(
                "Wrong backup password. Use the password that was set when this backup was made.",
            );
        }
        let eph_public =
            PublicKey::from(Self::decode32(&header.ephemeral).or_else(|_| Self::damaged())?);
        let nonce: [u8; 24] = STANDARD
            .decode(&header.nonce)
            .ok()
            .and_then(|n| n.try_into().ok())
            .map_or_else(Self::damaged, Ok)?;
        let cipher = Self::cipher_for(&secret, &eph_public, &eph_public, &recipient)?;
        cipher
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: &bytes[body_start..],
                    aad: &bytes[..body_start],
                },
            )
            .or_else(|_| Self::damaged())
    }

    fn cipher_for(
        ours: &StaticSecret,
        theirs: &PublicKey,
        eph_public: &PublicKey,
        recipient: &PublicKey,
    ) -> Result<XChaCha20Poly1305> {
        let shared = ours.diffie_hellman(theirs);
        if !shared.was_contributory() {
            return Self::damaged();
        }
        let mut salt = Vec::with_capacity(64);
        salt.extend_from_slice(eph_public.as_bytes());
        salt.extend_from_slice(recipient.as_bytes());
        let mut key = [0u8; 32];
        Hkdf::<Sha256>::new(Some(&salt), shared.as_bytes())
            .expand(Self::HKDF_INFO, &mut key)
            .map_err(|_| CoreError::Crypto("Key derivation failed.".into()))?;
        Ok(XChaCha20Poly1305::new(&key.into()))
    }

    fn derive_secret(password: &str, kdf: &Kdf) -> Result<StaticSecret> {
        let salt = STANDARD.decode(&kdf.salt).or_else(|_| Self::damaged())?;
        let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(32))
            .map_err(|e| CoreError::Crypto(e.to_string()))?;
        let mut seed = [0u8; 32];
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, &mut seed)
            .map_err(|e| CoreError::Crypto(e.to_string()))?;
        Ok(StaticSecret::from(seed))
    }

    fn parse(bytes: &[u8]) -> Result<(EncryptedBackupHeader, usize)> {
        if !Self::is_encrypted(bytes) || bytes.len() < Self::MAGIC.len() + 4 {
            return CoreError::invalid("That file is not an encrypted OpenBill backup.");
        }
        let len_at = Self::MAGIC.len();
        let len = u32::from_le_bytes(bytes[len_at..len_at + 4].try_into().unwrap()) as usize;
        let start = len_at + 4;
        if len > Self::MAX_HEADER || bytes.len() < start + len {
            return Self::damaged();
        }
        let header: EncryptedBackupHeader =
            serde_json::from_slice(&bytes[start..start + len]).or_else(|_| Self::damaged())?;
        if header.app != "OpenBill" {
            return CoreError::invalid("This backup was made by a different app.");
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
        CoreError::invalid("The backup is damaged and can't be opened.")
    }
}
