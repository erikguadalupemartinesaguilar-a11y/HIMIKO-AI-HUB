//! Seguridad: almacén de secretos abstracto y redacción de claves.
pub mod keystore;

use aes_gcm::aead::{Aead, AeadCore, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use himiko_core::{HimikoError, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Almacén de credenciales cifradas. Las claves nunca van a SQLite en texto plano:
/// la base de datos solo guarda `secret_ref`.
pub trait SecretStore: Send + Sync {
    fn put(&self, secret_ref: &str, value: &str) -> Result<()>;
    fn get(&self, secret_ref: &str) -> Result<Option<String>>;
    fn delete(&self, secret_ref: &str) -> Result<()>;
}

/// Muestra una clave sin exponerla completa (para UI y logs).
pub fn mask_secret(secret: &str) -> String {
    let n = secret.chars().count();
    if n <= 8 {
        return "*".repeat(n);
    }
    let head: String = secret.chars().take(3).collect();
    let tail: String = secret.chars().skip(n - 4).collect();
    format!("{head}…{tail}")
}

/// Almacén cifrado en disco con AES-256-GCM. Cada valor usa un nonce aleatorio propio.
/// La clave maestra la aporta quien lo crea: en Android debe estar protegida por Android Keystore
/// (puente nativo `android-bridge`); en escritorio/servidor se usa `load_or_create_master_key`.
pub struct EncryptedFileStore {
    path: PathBuf,
    cipher: Aes256Gcm,
    lock: Mutex<()>,
}

/// Prefijo del formato actual de `master.key`: `v2:` + base64(clave protegida por el Keystore).
/// Los archivos antiguos (solo base64 de la clave en claro) se leen y se migran al formato v2.
const KEY_FILE_V2: &str = "v2:";

fn write_master_key_file(path: &Path, raw: [u8; 32]) -> Result<()> {
    let sec = |e: String| HimikoError::Security(e);
    let protected = keystore::protect_master_key(raw)?;
    if let Some(d) = path.parent() {
        fs::create_dir_all(d).map_err(|e| sec(e.to_string()))?;
    }
    // Escritura atómica: nunca queda un master.key a medias.
    let tmp = path.with_extension("key.tmp");
    fs::write(&tmp, format!("{KEY_FILE_V2}{}", B64.encode(protected)))
        .map_err(|e| sec(e.to_string()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path).map_err(|e| sec(e.to_string()))
}

/// Carga la clave maestra (o la crea). En Android el archivo contiene la clave cifrada con el
/// Android Keystore; en el resto de sistemas, la clave tal cual con permisos 0600.
pub fn load_or_create_master_key(path: &Path) -> Result<[u8; 32]> {
    let sec = |e: String| HimikoError::Security(e);
    if let Ok(text) = fs::read_to_string(path) {
        let text = text.trim();
        if let Some(b64) = text.strip_prefix(KEY_FILE_V2) {
            let protected = B64.decode(b64).map_err(|e| sec(e.to_string()))?;
            return keystore::unprotect_master_key(&protected);
        }
        // Formato antiguo: base64 de la clave en claro. Se migra al formato protegido.
        let raw: [u8; 32] = B64
            .decode(text)
            .map_err(|e| sec(e.to_string()))?
            .try_into()
            .map_err(|_| sec("clave maestra inválida".into()))?;
        write_master_key_file(path, raw)?;
        return Ok(raw);
    }
    let key: [u8; 32] = Aes256Gcm::generate_key(OsRng).into();
    write_master_key_file(path, key)?;
    Ok(key)
}

impl EncryptedFileStore {
    pub fn new(path: impl Into<PathBuf>, master_key: [u8; 32]) -> Self {
        Self {
            path: path.into(),
            cipher: Aes256Gcm::new(&master_key.into()),
            lock: Mutex::new(()),
        }
    }

    fn read_map(&self) -> Result<BTreeMap<String, String>> {
        match fs::read_to_string(&self.path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| HimikoError::Security(e.to_string())),
            Err(_) => Ok(BTreeMap::new()),
        }
    }

    fn write_map(&self, m: &BTreeMap<String, String>) -> Result<()> {
        let t = serde_json::to_string(m).map_err(|e| HimikoError::Security(e.to_string()))?;
        fs::write(&self.path, t).map_err(|e| HimikoError::Security(e.to_string()))
    }
}

impl SecretStore for EncryptedFileStore {
    fn put(&self, secret_ref: &str, value: &str) -> Result<()> {
        let _g = self.lock.lock().unwrap();
        let nonce = Aes256Gcm::generate_nonce(OsRng);
        let ct = self
            .cipher
            .encrypt(&nonce, value.as_bytes())
            .map_err(|_| HimikoError::Security("fallo al cifrar".into()))?;
        let mut blob = nonce.to_vec();
        blob.extend(ct);
        let mut m = self.read_map()?;
        m.insert(secret_ref.into(), B64.encode(blob));
        self.write_map(&m)
    }

    fn get(&self, secret_ref: &str) -> Result<Option<String>> {
        let _g = self.lock.lock().unwrap();
        let Some(enc) = self.read_map()?.get(secret_ref).cloned() else {
            return Ok(None);
        };
        let blob = B64
            .decode(enc)
            .map_err(|e| HimikoError::Security(e.to_string()))?;
        if blob.len() < 13 {
            return Err(HimikoError::Security("dato cifrado corrupto".into()));
        }
        let (nonce, ct) = blob.split_at(12);
        let pt = self
            .cipher
            .decrypt(Nonce::from_slice(nonce), ct)
            .map_err(|_| {
                HimikoError::Security(
                    "no se pudo descifrar (clave incorrecta o dato alterado)".into(),
                )
            })?;
        String::from_utf8(pt)
            .map(Some)
            .map_err(|e| HimikoError::Security(e.to_string()))
    }

    fn delete(&self, secret_ref: &str) -> Result<()> {
        let _g = self.lock.lock().unwrap();
        let mut m = self.read_map()?;
        m.remove(secret_ref);
        self.write_map(&m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_long_keys() {
        let m = mask_secret("sk-abcdefghijklmnop");
        assert!(m.starts_with("sk-") && m.ends_with("mnop"));
        assert!(!m.contains("defgh"));
    }

    #[test]
    fn masks_short_keys_fully() {
        assert_eq!(mask_secret("abcd"), "****");
    }

    #[test]
    fn encrypted_store_roundtrip_without_plaintext_on_disk() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.json");
        let key = load_or_create_master_key(&d.path().join("master.key")).unwrap();
        let st = EncryptedFileStore::new(&p, key);
        st.put("r1", "sk-super-secret-value").unwrap();
        assert_eq!(
            st.get("r1").unwrap().as_deref(),
            Some("sk-super-secret-value")
        );
        assert!(!fs::read_to_string(&p).unwrap().contains("super-secret"));
        assert_eq!(st.get("nope").unwrap(), None);
        st.delete("r1").unwrap();
        assert_eq!(st.get("r1").unwrap(), None);
    }

    #[test]
    fn wrong_key_or_tampering_fails() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("s.json");
        EncryptedFileStore::new(&p, [1u8; 32])
            .put("r", "v")
            .unwrap();
        assert!(EncryptedFileStore::new(&p, [2u8; 32]).get("r").is_err());
    }

    #[test]
    fn master_key_is_stable_across_loads() {
        let d = tempfile::tempdir().unwrap();
        let k = d.path().join("m.key");
        assert_eq!(
            load_or_create_master_key(&k).unwrap(),
            load_or_create_master_key(&k).unwrap()
        );
    }
}

#[cfg(test)]
mod master_key_tests {
    use super::*;

    #[test]
    fn archivo_nuevo_usa_formato_v2_y_es_estable() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("master.key");
        let a = load_or_create_master_key(&f).unwrap();
        let on_disk = fs::read_to_string(&f).unwrap();
        assert!(on_disk.starts_with("v2:"));
        assert_eq!(a, load_or_create_master_key(&f).unwrap());
        assert!(!f.with_extension("key.tmp").exists());
    }

    #[test]
    fn archivo_antiguo_en_claro_se_migra_sin_cambiar_la_clave() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("master.key");
        let raw = [7u8; 32];
        fs::write(&f, B64.encode(raw)).unwrap();
        assert_eq!(load_or_create_master_key(&f).unwrap(), raw);
        assert!(fs::read_to_string(&f).unwrap().starts_with("v2:"));
        assert_eq!(load_or_create_master_key(&f).unwrap(), raw);
    }

    #[test]
    fn archivo_corrupto_da_error_y_no_se_sobrescribe() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("master.key");
        fs::write(&f, "v2:!!!no-es-base64").unwrap();
        assert!(load_or_create_master_key(&f).is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "v2:!!!no-es-base64");
    }
}
