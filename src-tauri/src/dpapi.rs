use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{compiler_fence, Ordering};

use serde::{Deserialize, Serialize};

const SECRETS_FILE: &str = "scrobble-secrets.dpapi.json";
const ENTROPY: &[u8] = b"KMusic.ScrobbleSecrets.v1";
const MAX_SECRET_BYTES: usize = 16 * 1024;
const MAX_ENCRYPTED_FILE_BYTES: u64 = 64 * 1024;

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScrobbleSecrets {
    #[serde(default)]
    pub lastfm_api_key: String,
    #[serde(default)]
    pub lastfm_api_secret: String,
    #[serde(default)]
    pub lastfm_session_key: String,
    #[serde(default)]
    pub listenbrainz_token: String,
}

impl ScrobbleSecrets {
    pub fn has_lastfm(&self) -> bool {
        !self.lastfm_api_key.trim().is_empty()
            && !self.lastfm_api_secret.trim().is_empty()
            && !self.lastfm_session_key.trim().is_empty()
    }

    pub fn has_listenbrainz(&self) -> bool {
        !self.listenbrainz_token.trim().is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.lastfm_api_key.trim().is_empty()
            && self.lastfm_api_secret.trim().is_empty()
            && self.lastfm_session_key.trim().is_empty()
            && self.listenbrainz_token.trim().is_empty()
    }
}

impl fmt::Debug for ScrobbleSecrets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ScrobbleSecrets")
            .field("has_lastfm_api_key", &(!self.lastfm_api_key.is_empty()))
            .field("has_lastfm_api_secret", &(!self.lastfm_api_secret.is_empty()))
            .field("has_lastfm_session_key", &(!self.lastfm_session_key.is_empty()))
            .field("has_listenbrainz_token", &(!self.listenbrainz_token.is_empty()))
            .finish()
    }
}

impl Drop for ScrobbleSecrets {
    fn drop(&mut self) {
        zeroize_string(&mut self.lastfm_api_key);
        zeroize_string(&mut self.lastfm_api_secret);
        zeroize_string(&mut self.lastfm_session_key);
        zeroize_string(&mut self.listenbrainz_token);
    }
}

fn zeroize_bytes(buf: &mut [u8]) {
    for byte in buf.iter_mut() {
        // SAFETY: `byte` is a valid mutable reference to an initialized u8 within `buf`.
        unsafe {
            ptr::write_volatile(byte, 0);
        }
    }
    compiler_fence(Ordering::SeqCst);
}

fn zeroize_string(s: &mut String) {
    // SAFETY: Replacing all bytes with 0x00 produces valid UTF-8, then `clear()` sets len to 0.
    unsafe {
        zeroize_bytes(s.as_bytes_mut());
    }
    s.clear();
}

#[derive(Serialize, Deserialize)]
struct EncryptedSecretsFile {
    version: u8,
    ciphertext_b64: String,
}

pub fn secrets_path(config_dir: &Path) -> PathBuf {
    config_dir.join(SECRETS_FILE)
}

pub fn is_supported() -> bool {
    cfg!(target_os = "windows")
}

#[cfg(target_os = "windows")]
pub fn protect_bytes(plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    if plaintext.is_empty() {
        return Err("plaintext cannot be empty".into());
    }
    if plaintext.len() > MAX_SECRET_BYTES {
        return Err("secret payload exceeds size limit".into());
    }

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(plaintext.len()).map_err(|_| "payload too large".to_string())?,
        pbData: plaintext.as_ptr().cast_mut(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(entropy.len()).map_err(|_| "entropy too large".to_string())?,
        pbData: entropy.as_ptr().cast_mut(),
    };
    let entropy_opt = if entropy.is_empty() { None } else { Some(&entropy_blob as *const _) };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` and `entropy_blob` point to valid read-only slices for the duration of the
    // synchronous DPAPI call; `data_out` is allocated by Windows and freed via `LocalFree` below.
    unsafe {
        CryptProtectData(
            &data_in,
            PCWSTR::null(),
            entropy_opt,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .map_err(|e| format!("DPAPI CryptProtectData failed: {e}"))?;

        if data_out.pbData.is_null() || data_out.cbData == 0 {
            return Err("DPAPI returned an empty buffer".into());
        }
        let slice = std::slice::from_raw_parts(data_out.pbData, data_out.cbData as usize);
        let out = slice.to_vec();
        let _ = LocalFree(Some(HLOCAL(data_out.pbData.cast())));
        Ok(out)
    }
}

#[cfg(target_os = "windows")]
pub fn unprotect_bytes(ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, String> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };

    if ciphertext.is_empty() {
        return Err("ciphertext cannot be empty".into());
    }
    if ciphertext.len() > MAX_ENCRYPTED_FILE_BYTES as usize {
        return Err("ciphertext exceeds size limit".into());
    }

    let data_in = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(ciphertext.len()).map_err(|_| "ciphertext too large".to_string())?,
        pbData: ciphertext.as_ptr().cast_mut(),
    };
    let entropy_blob = CRYPT_INTEGER_BLOB {
        cbData: u32::try_from(entropy.len()).map_err(|_| "entropy too large".to_string())?,
        pbData: entropy.as_ptr().cast_mut(),
    };
    let entropy_opt = if entropy.is_empty() { None } else { Some(&entropy_blob as *const _) };
    let mut data_out = CRYPT_INTEGER_BLOB::default();

    // SAFETY: `data_in` and `entropy_blob` point to valid read-only slices for the call; `data_out`
    // is allocated by Windows, zeroized before freeing, and released with `LocalFree`.
    unsafe {
        CryptUnprotectData(
            &data_in,
            None,
            entropy_opt,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut data_out,
        )
        .map_err(|e| format!("DPAPI CryptUnprotectData failed: {e}"))?;

        if data_out.pbData.is_null() || data_out.cbData == 0 {
            return Err("DPAPI returned an empty plaintext buffer".into());
        }
        let slice = std::slice::from_raw_parts_mut(data_out.pbData, data_out.cbData as usize);
        let out = slice.to_vec();
        zeroize_bytes(slice);
        let _ = LocalFree(Some(HLOCAL(data_out.pbData.cast())));
        Ok(out)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn protect_bytes(_plaintext: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
    Err("Windows DPAPI is only available on Windows".into())
}

#[cfg(not(target_os = "windows"))]
pub fn unprotect_bytes(_ciphertext: &[u8], _entropy: &[u8]) -> Result<Vec<u8>, String> {
    Err("Windows DPAPI is only available on Windows".into())
}

pub fn load_secrets(config_dir: &Path) -> ScrobbleSecrets {
    let path = secrets_path(config_dir);
    let Ok(meta) = fs::metadata(&path) else {
        return ScrobbleSecrets::default();
    };
    if !meta.is_file() || meta.len() > MAX_ENCRYPTED_FILE_BYTES {
        tracing::warn!("scrobble secrets file invalid or oversized; ignoring");
        return ScrobbleSecrets::default();
    }

    let Ok(raw) = fs::read_to_string(&path) else {
        tracing::warn!("failed to read encrypted scrobble secrets file");
        return ScrobbleSecrets::default();
    };
    let Ok(wrapper) = serde_json::from_str::<EncryptedSecretsFile>(&raw) else {
        tracing::warn!("failed to parse encrypted scrobble secrets wrapper");
        return ScrobbleSecrets::default();
    };
    if wrapper.version != 1 {
        tracing::warn!(version = wrapper.version, "unsupported scrobble secrets version");
        return ScrobbleSecrets::default();
    }

    let Ok(ciphertext) = decode_base64(&wrapper.ciphertext_b64) else {
        tracing::warn!("invalid base64 in encrypted scrobble secrets file");
        return ScrobbleSecrets::default();
    };
    let Ok(mut plaintext) = unprotect_bytes(&ciphertext, ENTROPY) else {
        tracing::warn!("could not decrypt scrobble secrets with Windows DPAPI");
        return ScrobbleSecrets::default();
    };

    let parsed = serde_json::from_slice::<ScrobbleSecrets>(&plaintext).unwrap_or_else(|_| {
        tracing::warn!("decrypted scrobble secrets JSON malformed; ignoring");
        ScrobbleSecrets::default()
    });
    zeroize_bytes(&mut plaintext);
    parsed
}

pub fn save_secrets(config_dir: &Path, secrets: &ScrobbleSecrets) -> Result<(), String> {
    let target = secrets_path(config_dir);
    if secrets.is_empty() {
        if target.exists() {
            fs::remove_file(&target).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }

    let mut json_bytes = serde_json::to_vec(secrets).map_err(|e| e.to_string())?;
    let protected = protect_bytes(&json_bytes, ENTROPY);
    zeroize_bytes(&mut json_bytes);
    let ciphertext = protected?;

    let wrapper = EncryptedSecretsFile { version: 1, ciphertext_b64: encode_base64(&ciphertext) };
    let serialized = serde_json::to_string_pretty(&wrapper).map_err(|e| e.to_string())?;

    fs::create_dir_all(config_dir).map_err(|e| e.to_string())?;
    let tmp = config_dir.join(format!("{SECRETS_FILE}.tmp"));
    fs::write(&tmp, serialized).map_err(|e| e.to_string())?;
    fs::rename(tmp, target).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    let mut i = 0;
    while i < input.len() {
        let b0 = input[i];
        let b1 = if i + 1 < input.len() { input[i + 1] } else { 0 };
        let b2 = if i + 2 < input.len() { input[i + 2] } else { 0 };

        out.push(TABLE[(b0 >> 2) as usize] as char);
        out.push(TABLE[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < input.len() {
            out.push(TABLE[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < input.len() {
            out.push(TABLE[(b2 & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() % 4 != 0 {
        return Err("invalid base64 length".into());
    }

    let bytes = trimmed.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    let mut i = 0;
    while i < bytes.len() {
        let a = b64_val(bytes[i])?;
        let b = b64_val(bytes[i + 1])?;
        let c_pad = bytes[i + 2] == b'=';
        let d_pad = bytes[i + 3] == b'=';

        if c_pad && !d_pad {
            return Err("invalid base64 padding".into());
        }
        if (c_pad || d_pad) && i + 4 != bytes.len() {
            return Err("unexpected base64 padding before end".into());
        }

        let c = if c_pad { 0 } else { b64_val(bytes[i + 2])? };
        let d = if d_pad { 0 } else { b64_val(bytes[i + 3])? };

        out.push((a << 2) | (b >> 4));
        if !c_pad {
            out.push((b << 4) | (c >> 2));
        }
        if !d_pad {
            out.push((c << 6) | d);
        }
        i += 4;
    }
    Ok(out)
}

fn b64_val(b: u8) -> Result<u8, String> {
    match b {
        b'A'..=b'Z' => Ok(b - b'A'),
        b'a'..=b'z' => Ok(b - b'a' + 26),
        b'0'..=b'9' => Ok(b - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err("invalid base64 character".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_round_trip_and_rejection() {
        for sample in [b"".as_slice(), b"f", b"fo", b"foo", b"foobar", &[0u8, 1, 254, 255]] {
            let encoded = encode_base64(sample);
            if sample.is_empty() {
                assert!(encoded.is_empty());
                assert!(decode_base64(&encoded).is_err());
            } else {
                let decoded = decode_base64(&encoded).expect("decode base64");
                assert_eq!(decoded, sample);
            }
        }

        assert!(decode_base64("abc").is_err());
        assert!(decode_base64("ab=d").is_err());
        assert!(decode_base64("aa==AAAA").is_err());
        assert!(decode_base64("!!!!").is_err());
    }

    #[test]
    fn debug_formatting_redacts_secrets() {
        let secrets = ScrobbleSecrets {
            lastfm_api_key: "super-secret-api-key".into(),
            lastfm_api_secret: "super-secret-api-secret".into(),
            lastfm_session_key: "super-secret-session".into(),
            listenbrainz_token: "super-secret-lb-token".into(),
        };
        let dbg = format!("{secrets:?}");
        assert!(!dbg.contains("super-secret"));
        assert!(dbg.contains("has_lastfm_api_key: true"));
        assert!(dbg.contains("has_listenbrainz_token: true"));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn dpapi_protects_unprotects_and_persists_round_trip() {
        let dir = std::env::temp_dir().join(format!("kmusic_dpapi_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);

        let raw = b"sensitive-scrobbler-token";
        let ct = protect_bytes(raw, ENTROPY).expect("protect bytes");
        assert_ne!(ct, raw);
        let pt = unprotect_bytes(&ct, ENTROPY).expect("unprotect bytes");
        assert_eq!(pt, raw);
        assert!(unprotect_bytes(&ct, b"wrong-entropy").is_err());

        let secrets = ScrobbleSecrets {
            lastfm_api_key: "key123".into(),
            lastfm_api_secret: "sec456".into(),
            lastfm_session_key: "sess789".into(),
            listenbrainz_token: "lb-tok-abc".into(),
        };
        save_secrets(&dir, &secrets).expect("save dpapi secrets");
        let file_text = fs::read_to_string(secrets_path(&dir)).expect("read encrypted file");
        assert!(!file_text.contains("key123"));
        assert!(!file_text.contains("sec456"));
        assert!(!file_text.contains("sess789"));
        assert!(!file_text.contains("lb-tok-abc"));

        let loaded = load_secrets(&dir);
        assert_eq!(loaded, secrets);

        save_secrets(&dir, &ScrobbleSecrets::default()).expect("clear secrets");
        assert!(!secrets_path(&dir).exists());
        assert_eq!(load_secrets(&dir), ScrobbleSecrets::default());

        let _ = fs::remove_dir_all(&dir);
    }
}
