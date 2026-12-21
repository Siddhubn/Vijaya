//! Encrypted portable credentials, accessible only through the native secure form.
use super::*;
use argon2::{Algorithm, Argon2, Params, Version};
use base64::{engine::general_purpose::STANDARD, Engine};
use chacha20poly1305::{
    aead::{Aead, Payload},
    KeyInit, XChaCha20Poly1305, XNonce,
};
use rand_core::{OsRng, RngCore};
use std::{
    path::PathBuf,
    sync::{Mutex, OnceLock},
    time::Instant,
};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const AAD: &[u8] = b"vijaya.asuras.vault/v1";
const TTL: Duration = Duration::from_secs(15 * 60);
const FILE: &str = "state/asura-vault.json";
const LIMIT: u64 = 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: String,
    salt: String,
    nonce: String,
    ciphertext: String,
}
#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
struct Record {
    label: String,
    secret: String,
}
struct Session {
    root: PathBuf,
    key: Zeroizing<[u8; 32]>,
    salt: [u8; 16],
    touched: Instant,
}
fn session() -> &'static Mutex<Option<Session>> {
    static SESSION: OnceLock<Mutex<Option<Session>>> = OnceLock::new();
    SESSION.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(30));
            let mut guard = session().lock().unwrap();
            if guard.as_ref().is_some_and(|s| s.touched.elapsed() > TTL) {
                *guard = None;
            }
        });
        Mutex::new(None)
    })
}
pub fn lock() {
    *session().lock().unwrap() = None;
}
pub(super) fn lock_for(root: &PortableRoot) {
    let mut guard = session().lock().unwrap();
    if guard.as_ref().is_some_and(|s| s.root == root.path) {
        *guard = None;
    }
}
fn path(root: &PortableRoot) -> Result<PathBuf> {
    root.validate_identity()?;
    let p = root.resolve(FILE)?;
    if let Ok(meta) = fs::symlink_metadata(&p) {
        ensure!(
            meta.is_file() && !meta.file_type().is_symlink() && meta.len() <= LIMIT,
            "Invalid vault file"
        );
    }
    Ok(p)
}
fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    OsRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| anyhow::anyhow!("Secure randomness unavailable"))?;
    Ok(bytes)
}
fn derive(pass: &str, salt: &[u8; 16]) -> Result<Zeroizing<[u8; 32]>> {
    ensure!(
        (12..=1024).contains(&pass.len()),
        "Use a passphrase of at least 12 bytes"
    );
    let params = Params::new(65536, 3, 1, Some(32))
        .map_err(|_| anyhow::anyhow!("Invalid vault parameters"))?;
    let mut key = Zeroizing::new([0; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(pass.as_bytes(), salt, &mut *key)
        .map_err(|_| anyhow::anyhow!("Could not unlock vault"))?;
    Ok(key)
}
fn envelope(p: &Path) -> Result<Envelope> {
    let e: Envelope = serde_json::from_slice(&fs::read(p)?)?;
    ensure!(e.schema == "asuras.vault/v1", "Unsupported vault format");
    Ok(e)
}
fn bytes<const N: usize>(s: &str) -> Result<[u8; N]> {
    STANDARD
        .decode(s)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid vault metadata"))
}
fn decrypt(e: &Envelope, key: &[u8; 32]) -> Result<Vec<Record>> {
    let nonce: [u8; 24] = bytes(&e.nonce)?;
    let cipher = XChaCha20Poly1305::new(key.into());
    let plain = Zeroizing::new(
        cipher
            .decrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: &STANDARD.decode(&e.ciphertext)?,
                    aad: AAD,
                },
            )
            .map_err(|_| anyhow::anyhow!("Wrong passphrase or damaged vault"))?,
    );
    Ok(serde_json::from_slice(&plain)?)
}
fn write(p: &Path, key: &[u8; 32], salt: &[u8; 16], records: &[Record]) -> Result<()> {
    let nonce = random::<24>()?;
    let plain = Zeroizing::new(serde_json::to_vec(records)?);
    ensure!(plain.len() <= 65536, "Vault exceeds size limit");
    let cipher = XChaCha20Poly1305::new(key.into());
    let ciphertext = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plain,
                aad: AAD,
            },
        )
        .map_err(|_| anyhow::anyhow!("Vault encryption failed"))?;
    let e = Envelope {
        schema: "asuras.vault/v1".into(),
        salt: STANDARD.encode(salt),
        nonce: STANDARD.encode(nonce),
        ciphertext: STANDARD.encode(ciphertext),
    };
    crate::storage::atomic_write(p, &serde_json::to_vec(&e)?)
}
fn live<'a>(guard: &'a mut Option<Session>, root: &PortableRoot) -> Result<&'a mut Session> {
    if guard
        .as_ref()
        .is_some_and(|s| s.root != root.path || s.touched.elapsed() > TTL)
    {
        *guard = None;
    }
    let s = guard.as_mut().context("Vault is locked")?;
    s.touched = Instant::now();
    Ok(s)
}
fn perform(root: &PortableRoot, action: &str, v: &Value) -> Result<Value> {
    let p = path(root)?;
    let mut guard = session().lock().unwrap();
    match action {
        "status" => {
            let unlocked = live(&mut guard, root).is_ok();
            Ok(json!({"exists":p.exists(),"unlocked":unlocked}))
        }
        "lock" => {
            *guard = None;
            Ok(json!({"unlocked":false}))
        }
        "create" => {
            ensure!(
                v["confirm"] == true && !p.exists(),
                "Confirm creation of a new vault"
            );
            let salt = random::<16>()?;
            let key = derive(field(v, "passphrase", 1024)?, &salt)?;
            write(&p, &key, &salt, &[])?;
            *guard = Some(Session {
                root: root.path.clone(),
                key,
                salt,
                touched: Instant::now(),
            });
            Ok(json!({"unlocked":true}))
        }
        "unlock" => {
            *guard = None;
            let e = envelope(&p)?;
            let salt = bytes(&e.salt)?;
            let key = derive(field(v, "passphrase", 1024)?, &salt)?;
            let _records = decrypt(&e, &key)?;
            *guard = Some(Session {
                root: root.path.clone(),
                key,
                salt,
                touched: Instant::now(),
            });
            Ok(json!({"unlocked":true}))
        }
        "list" | "put" | "delete" => {
            let sess = live(&mut guard, root)?;
            let e = envelope(&p)?;
            ensure!(
                bytes::<16>(&e.salt)? == sess.salt,
                "Vault changed; unlock it again"
            );
            let mut records = decrypt(&e, &sess.key)?;
            if action == "list" {
                return Ok(
                    json!({"labels":records.iter().map(|r|r.label.as_str()).collect::<Vec<_>>()}),
                );
            }
            ensure!(v["confirm"] == true, "Confirm vault change");
            let label = field(v, "label", 100)?;
            reject_secrets(label)?;
            if action == "put" {
                let secret = field(v, "secret", 16000)?;
                if label == "github" {
                    Store::open(root)?.set_setting("asuras.github.repositories", "[]")?;
                }
                records.retain(|r| r.label != label);
                ensure!(records.len() < 64, "Too many vault records");
                records.push(Record {
                    label: label.into(),
                    secret: secret.into(),
                });
            } else {
                let old = records.len();
                records.retain(|r| r.label != label);
                ensure!(records.len() != old, "Credential not found");
                if label == "github" {
                    Store::open(root)?.set_setting("asuras.github.repositories", "[]")?;
                }
            }
            write(&p, &sess.key, &sess.salt, &records)?;
            Ok(json!({"ok":true}))
        }
        _ => bail!("Unknown vault action"),
    }
}
/// Call only from a dedicated trusted native credential form. Never expose this
/// through the generic Asuras operation dispatcher or model tool registry.
pub fn native_action(root: &PortableRoot, action: &str, mut payload: Value) -> Result<Value> {
    let result = (|| {
        require(&Store::open(root)?)?;
        perform(root, action, &payload)
    })();
    for key in ["passphrase", "secret"] {
        if let Some(Value::String(value)) = payload.get_mut(key) {
            value.zeroize();
        }
    }
    result
}
/// Credentials are returned only to a connector implementation, never to a model.
pub(super) fn secret(root: &PortableRoot, label: &str) -> Result<Zeroizing<String>> {
    let p = path(root)?;
    let mut guard = session().lock().unwrap();
    let sess = live(&mut guard, root)?;
    let e = envelope(&p)?;
    ensure!(
        bytes::<16>(&e.salt)? == sess.salt,
        "Vault changed; unlock it again"
    );
    let records = decrypt(&e, &sess.key)?;
    let record = records
        .iter()
        .find(|r| r.label == label)
        .context("Credential not found")?;
    Ok(Zeroizing::new(record.secret.clone()))
}
