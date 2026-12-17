//! Secrets stored on the local server (PRD §6.2 Settings, §7 Security;
//! ADRs 0008 and 0028): in the OS keychain where one works, otherwise
//! encrypted with AES-256-GCM, a fresh nonce per secret, the key in a
//! private file beside the database.

use std::{
    io::Write,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::Path,
    sync::Arc,
};

use aes_gcm::{
    aead::{Aead, AeadCore, KeyInit, OsRng},
    Aes256Gcm, Key, Nonce,
};
use sqlx::SqlitePool;

#[derive(Clone)]
pub struct SecretStore {
    pool: SqlitePool,
    cipher: Arc<Aes256Gcm>,
    /// Kept current with every stored value, so the values are masked in
    /// session events.
    masker: Option<crate::mask::SharedMasker>,
    /// Where values go when it works; `None` keeps them in the database.
    keychain: Option<Arc<dyn Keychain>>,
    /// Tells this host's keychain entries apart from another's.
    instance: String,
}

/// Where a secret's value lives.
const IN_STORE: &str = "store";
const IN_KEYCHAIN: &str = "keychain";

/// A place outside the database that keeps secrets by name (ADR 0028).
pub trait Keychain: Send + Sync {
    /// What it is called in logs.
    fn label(&self) -> &'static str;
    fn get(&self, account: &str) -> Result<Option<String>, String>;
    fn set(&self, account: &str, value: &str) -> Result<(), String>;
    /// False when there was nothing to remove.
    fn remove(&self, account: &str) -> Result<bool, String>;
}

/// The operating system's keychain when it answers a probe: the macOS
/// Keychain or the Windows Credential Manager. `None` elsewhere.
pub fn os_keychain() -> Option<Arc<dyn Keychain>> {
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        let keychain: Arc<dyn Keychain> = Arc::new(os::OsKeychain);
        let probe = "ingenious-keychain-probe";
        let works = keychain.set(probe, "probe").is_ok()
            && keychain.get(probe).ok().flatten().as_deref() == Some("probe")
            && keychain.remove(probe).is_ok();
        if works {
            return Some(keychain);
        }
        tracing::warn!("the OS keychain did not answer; secrets stay in the encrypted store");
    }
    None
}

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod os {
    /// The service every Ingenious entry is filed under.
    const SERVICE: &str = "Ingenious";

    pub struct OsKeychain;

    fn entry(account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, account).map_err(|e| e.to_string())
    }

    impl super::Keychain for OsKeychain {
        fn label(&self) -> &'static str {
            if cfg!(target_os = "macos") {
                "macOS Keychain"
            } else {
                "Windows Credential Manager"
            }
        }

        fn get(&self, account: &str) -> Result<Option<String>, String> {
            match entry(account)?.get_password() {
                Ok(value) => Ok(Some(value)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        }

        fn set(&self, account: &str, value: &str) -> Result<(), String> {
            entry(account)?
                .set_password(value)
                .map_err(|e| e.to_string())
        }

        fn remove(&self, account: &str) -> Result<bool, String> {
            match entry(account)?.delete_credential() {
                Ok(()) => Ok(true),
                Err(keyring::Error::NoEntry) => Ok(false),
                Err(e) => Err(e.to_string()),
            }
        }
    }
}

impl SecretStore {
    /// Opens the store, creating the key file (mode 0600) the first time.
    /// An existing key file that other users can read is refused.
    pub fn open(pool: SqlitePool, key_file: &Path) -> Result<Self, String> {
        let key = match std::fs::read(key_file) {
            Ok(bytes) if bytes.len() == 32 => {
                let mode = std::fs::metadata(key_file)
                    .map_err(|e| format!("cannot read {}: {e}", key_file.display()))?
                    .permissions()
                    .mode();
                if mode & 0o077 != 0 {
                    return Err(format!(
                        "{} can be read by other users (mode {:o}); run `chmod 600 {}` and restart Ingenious",
                        key_file.display(),
                        mode & 0o777,
                        key_file.display()
                    ));
                }
                bytes
            }
            Ok(_) => return Err(format!("{} is not a valid key file", key_file.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let key = Aes256Gcm::generate_key(OsRng).to_vec();
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(key_file)
                    .map_err(|e| format!("cannot create {}: {e}", key_file.display()))?;
                file.write_all(&key)
                    .map_err(|e| format!("cannot write {}: {e}", key_file.display()))?;
                key
            }
            Err(e) => return Err(format!("cannot read {}: {e}", key_file.display())),
        };
        Ok(Self {
            pool,
            cipher: Arc::new(Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key))),
            masker: None,
            keychain: None,
            instance: instance_of(key_file),
        })
    }

    /// Keeps values in `keychain` from now on, and moves the values kept
    /// in the database there; a value that cannot be moved stays where it
    /// is. Gives the number moved.
    pub async fn use_keychain(&mut self, keychain: Arc<dyn Keychain>) -> usize {
        self.keychain = Some(keychain);
        self.move_to_keychain().await
    }

    /// Where values are kept: the keychain's name, or `None` for the
    /// encrypted store.
    pub fn keychain_label(&self) -> Option<&'static str> {
        self.keychain.as_ref().map(|k| k.label())
    }

    fn account(&self, name: &str) -> String {
        format!("{name}@{}", self.instance)
    }

    async fn move_to_keychain(&self) -> usize {
        let Some(keychain) = &self.keychain else {
            return 0;
        };
        let rows: Vec<(String,)> =
            match sqlx::query_as("SELECT name FROM secrets WHERE location = ?1")
                .bind(IN_STORE)
                .fetch_all(&self.pool)
                .await
            {
                Ok(rows) => rows,
                Err(err) => {
                    tracing::warn!(%err, "cannot list secrets to move to the keychain");
                    return 0;
                }
            };
        let mut moved = 0;
        for (name,) in rows {
            let Ok(Some(value)) = self.get(&name).await else {
                continue;
            };
            let account = self.account(&name);
            let copied = keychain.set(&account, &value).is_ok()
                && keychain.get(&account).ok().flatten().as_deref() == Some(value.as_str());
            if !copied {
                tracing::warn!(secret = %name, keychain = keychain.label(), "cannot move a secret to the keychain");
                continue;
            }
            let done = sqlx::query(
                "UPDATE secrets SET location = ?2, nonce = x'', ciphertext = x''
                 WHERE name = ?1 AND location = ?3",
            )
            .bind(&name)
            .bind(IN_KEYCHAIN)
            .bind(IN_STORE)
            .execute(&self.pool)
            .await;
            match done {
                Ok(_) => moved += 1,
                Err(err) => tracing::warn!(%err, secret = %name, "cannot record a moved secret"),
            }
        }
        if moved > 0 {
            tracing::info!(
                moved,
                keychain = keychain.label(),
                "moved secrets to the keychain"
            );
        }
        moved
    }

    /// Writes every value kept in the keychain into the `secrets` table of
    /// the database copy at `snapshot`, encrypted with this store's key,
    /// so a backup restores them all (ADR 0028).
    pub async fn seal_into(&self, snapshot: &SqlitePool) -> Result<(), String> {
        let rows: Vec<(String,)> = sqlx::query_as("SELECT name FROM secrets WHERE location = ?1")
            .bind(IN_KEYCHAIN)
            .fetch_all(snapshot)
            .await
            .map_err(|e| e.to_string())?;
        for (name,) in rows {
            let value = self.get(&name).await?.unwrap_or_default();
            let (nonce, ciphertext) = self.seal(&value)?;
            sqlx::query(
                "UPDATE secrets SET location = ?2, nonce = ?3, ciphertext = ?4 WHERE name = ?1",
            )
            .bind(&name)
            .bind(IN_STORE)
            .bind(nonce)
            .bind(ciphertext)
            .execute(snapshot)
            .await
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn seal(&self, value: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let ciphertext = self
            .cipher
            .encrypt(&nonce, value.as_bytes())
            .map_err(|_| "cannot encrypt the secret".to_string())?;
        Ok((nonce.to_vec(), ciphertext))
    }

    /// Keeps `masker` current with every stored value, starting with
    /// those stored now.
    pub async fn mask_with(mut self, masker: crate::mask::SharedMasker) -> Self {
        let values = self.all().await.unwrap_or_default();
        {
            let mut masker = masker.write().unwrap_or_else(|e| e.into_inner());
            for value in values.iter().filter_map(|(_, v)| v.as_deref()) {
                masker.add(value);
            }
        }
        self.masker = Some(masker);
        self
    }

    fn masking(&self, f: impl FnOnce(&mut crate::mask::Masker)) {
        if let Some(masker) = &self.masker {
            f(&mut masker.write().unwrap_or_else(|e| e.into_inner()));
        }
    }

    /// Saves `name`, in the keychain when it works, otherwise encrypted
    /// in the database.
    pub async fn set(&self, name: &str, value: &str) -> Result<(), String> {
        let in_keychain = match &self.keychain {
            Some(keychain) => match keychain.set(&self.account(name), value) {
                Ok(()) => true,
                Err(err) => {
                    tracing::warn!(%err, secret = %name, "the keychain refused a secret; keeping it in the encrypted store");
                    false
                }
            },
            None => false,
        };
        let (location, nonce, ciphertext) = if in_keychain {
            (IN_KEYCHAIN, Vec::new(), Vec::new())
        } else {
            let (nonce, ciphertext) = self.seal(value)?;
            (IN_STORE, nonce, ciphertext)
        };
        sqlx::query(
            "INSERT INTO secrets (name, nonce, ciphertext, location) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(name) DO UPDATE SET nonce = ?2, ciphertext = ?3, location = ?4",
        )
        .bind(name)
        .bind(nonce)
        .bind(ciphertext)
        .bind(location)
        .execute(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        if !in_keychain {
            // An older copy in the keychain would otherwise linger.
            if let Some(keychain) = &self.keychain {
                let _ = keychain.remove(&self.account(name));
            }
        }
        self.masking(|m| m.add(value));
        Ok(())
    }

    /// The secret `name`, `None` when unset. An error when it cannot be
    /// read, such as after the key file changed or the keychain refused.
    pub async fn get(&self, name: &str) -> Result<Option<String>, String> {
        let row: Option<(Vec<u8>, Vec<u8>, String)> =
            sqlx::query_as("SELECT nonce, ciphertext, location FROM secrets WHERE name = ?1")
                .bind(name)
                .fetch_optional(&self.pool)
                .await
                .map_err(|e| e.to_string())?;
        let Some((nonce, ciphertext, location)) = row else {
            return Ok(None);
        };
        if location == IN_KEYCHAIN {
            let Some(keychain) = &self.keychain else {
                return Err(format!(
                    "the {name} secret is in the OS keychain, which cannot be reached; enter it again"
                ));
            };
            return keychain.get(&self.account(name)).map_err(|_| {
                format!(
                    "cannot read the {name} secret from the {}",
                    keychain.label()
                )
            });
        }
        if nonce.len() != 12 {
            return Err(format!("the stored {name} secret is damaged"));
        }
        let plain = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce), ciphertext.as_ref())
            .map_err(|_| format!("cannot decrypt the stored {name} secret; enter it again"))?;
        String::from_utf8(plain)
            .map(Some)
            .map_err(|_| format!("the stored {name} secret is damaged"))
    }

    /// Every stored secret's name with its value, `None` where it cannot
    /// be decrypted. Used to redact exports; never sent anywhere.
    pub async fn all(&self) -> Result<Vec<(String, Option<String>)>, String> {
        let names: Vec<(String,)> = sqlx::query_as("SELECT name FROM secrets ORDER BY name")
            .fetch_all(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(names.len());
        for (name,) in names {
            let value = self.get(&name).await.ok().flatten();
            out.push((name, value));
        }
        Ok(out)
    }

    /// Forgets `name`; false when it was not set.
    pub async fn remove(&self, name: &str) -> Result<bool, String> {
        let old = self.get(name).await.ok().flatten();
        let done = sqlx::query("DELETE FROM secrets WHERE name = ?1")
            .bind(name)
            .execute(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        if let Some(keychain) = &self.keychain {
            if let Err(err) = keychain.remove(&self.account(name)) {
                tracing::warn!(%err, secret = %name, "cannot remove a secret from the keychain");
            }
        }
        if let Some(old) = old {
            self.masking(|m| m.remove(&old));
        }
        Ok(done.rows_affected() > 0)
    }
}

/// A short, stable name for the host whose key file is `key_file`.
fn instance_of(key_file: &Path) -> String {
    let path = key_file
        .canonicalize()
        .unwrap_or_else(|_| key_file.to_path_buf());
    let digest = ring::digest::digest(&ring::digest::SHA256, path.to_string_lossy().as_bytes());
    digest.as_ref()[..6]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// What the browser may see of a secret: its last four characters.
pub fn hint(secret: &str) -> String {
    let chars: Vec<char> = secret.chars().collect();
    if chars.len() <= 4 {
        return "…".into();
    }
    format!("…{}", chars[chars.len() - 4..].iter().collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::HashMap, sync::Mutex};

    /// A keychain in memory that can be told to refuse.
    #[derive(Default)]
    pub(crate) struct FakeKeychain {
        pub entries: Mutex<HashMap<String, String>>,
        pub refuse: std::sync::atomic::AtomicBool,
    }

    impl Keychain for FakeKeychain {
        fn label(&self) -> &'static str {
            "test keychain"
        }
        fn get(&self, account: &str) -> Result<Option<String>, String> {
            Ok(self.entries.lock().unwrap().get(account).cloned())
        }
        fn set(&self, account: &str, value: &str) -> Result<(), String> {
            if self.refuse.load(std::sync::atomic::Ordering::SeqCst) {
                return Err("refused".into());
            }
            self.entries
                .lock()
                .unwrap()
                .insert(account.into(), value.into());
            Ok(())
        }
        fn remove(&self, account: &str) -> Result<bool, String> {
            Ok(self.entries.lock().unwrap().remove(account).is_some())
        }
    }

    async fn store() -> (SecretStore, std::path::PathBuf) {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ingenious-secrets-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let pool = db::connect(dir.join("db.sqlite").to_str().unwrap())
            .await
            .unwrap();
        (
            SecretStore::open(pool, &dir.join("secret.key")).unwrap(),
            dir,
        )
    }

    async fn location(store: &SecretStore, name: &str) -> (String, usize) {
        let (location, ciphertext): (String, Vec<u8>) =
            sqlx::query_as("SELECT location, ciphertext FROM secrets WHERE name = ?1")
                .bind(name)
                .fetch_one(&store.pool)
                .await
                .unwrap();
        (location, ciphertext.len())
    }

    #[tokio::test]
    async fn stored_secrets_move_to_the_keychain() {
        let (mut store, _dir) = store().await;
        store
            .set("providers.anthropic", "sk-ant-first")
            .await
            .unwrap();
        assert_eq!(location(&store, "providers.anthropic").await.0, "store");
        let keychain = Arc::new(FakeKeychain::default());
        assert_eq!(store.use_keychain(keychain.clone()).await, 1);
        let (place, cipher_len) = location(&store, "providers.anthropic").await;
        assert_eq!((place.as_str(), cipher_len), ("keychain", 0));
        assert_eq!(
            store.get("providers.anthropic").await.unwrap().as_deref(),
            Some("sk-ant-first")
        );
        assert_eq!(keychain.entries.lock().unwrap().len(), 1);
        // New ones go straight there; the names stay listed.
        store.set("github-token", "ghp_second").await.unwrap();
        assert_eq!(location(&store, "github-token").await.0, "keychain");
        let all = store.all().await.unwrap();
        assert_eq!(all.len(), 2);
        assert!(store.remove("github-token").await.unwrap());
        assert_eq!(keychain.entries.lock().unwrap().len(), 1);
        assert_eq!(store.get("github-token").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_refusing_keychain_falls_back_to_the_encrypted_store() {
        let (mut store, _dir) = store().await;
        let keychain = Arc::new(FakeKeychain::default());
        store.use_keychain(keychain.clone()).await;
        keychain
            .refuse
            .store(true, std::sync::atomic::Ordering::SeqCst);
        store
            .set("providers.openai", "sk-proj-fallback")
            .await
            .unwrap();
        let (place, cipher_len) = location(&store, "providers.openai").await;
        assert_eq!(place, "store");
        assert!(cipher_len > 0);
        assert_eq!(
            store.get("providers.openai").await.unwrap().as_deref(),
            Some("sk-proj-fallback")
        );
    }

    #[tokio::test]
    async fn a_backup_copy_holds_keychain_values_encrypted() {
        let (mut store, dir) = store().await;
        store.use_keychain(Arc::new(FakeKeychain::default())).await;
        store
            .set("providers.anthropic", "sk-ant-backed-up")
            .await
            .unwrap();
        let copy = dir.join("copy.sqlite");
        sqlx::query("VACUUM INTO ?1")
            .bind(copy.to_string_lossy().into_owned())
            .execute(&store.pool)
            .await
            .unwrap();
        let snapshot = db::connect(copy.to_str().unwrap()).await.unwrap();
        store.seal_into(&snapshot).await.unwrap();
        // The copy, opened with the same key and no keychain, reads it.
        let restored = SecretStore::open(snapshot, &dir.join("secret.key")).unwrap();
        assert_eq!(
            restored
                .get("providers.anthropic")
                .await
                .unwrap()
                .as_deref(),
            Some("sk-ant-backed-up")
        );
    }
}
