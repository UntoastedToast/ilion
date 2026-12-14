use serde::{Deserialize, Serialize};

/// No `Debug`/`Display` on purpose, so the password can never be logged.
#[derive(Serialize, Deserialize)]
pub struct Credentials {
    pub user: String,
    pub password: String,
}

const INVALID: &str = "Ungültige Anmeldedaten";
const KEYRING_ERR: &str = "Schlüsselbund nicht verfügbar";

/// One keyring entry per instance, so two instances never share credentials.
fn account(instance_id: &str) -> String {
    format!("ilias-login:{instance_id}")
}

fn entry() -> keyring::Result<keyring::Entry> {
    keyring::Entry::new("ilion", &account(&crate::shell::instance::active().id))
}

pub fn load() -> Option<Credentials> {
    load_from(|| entry()?.get_password())
}

pub fn store(c: &Credentials) -> Result<(), String> {
    store_to(c, |json| entry()?.set_password(json))
}

pub fn forget() {
    let _ = entry().and_then(|e| e.delete_credential());
}

// Test seam: tests pass an in-memory store instead of the real keyring.
pub(crate) fn load_from<E>(get: impl FnOnce() -> Result<String, E>) -> Option<Credentials> {
    serde_json::from_str(&get().ok()?).ok()
}

pub(crate) fn store_to<E>(c: &Credentials, set: impl FnOnce(&str) -> Result<(), E>) -> Result<(), String> {
    let json = serde_json::to_string(c).map_err(|_| KEYRING_ERR)?;
    set(&json).map_err(|_| KEYRING_ERR.into())
}

pub fn checked(user: String, password: String) -> Result<Credentials, String> {
    if user.trim().is_empty() || password.is_empty() || user.len() > 256 || password.len() > 1024 {
        return Err(INVALID.into());
    }
    Ok(Credentials { user: user.trim().into(), password })
}

/// Test helper; dummy values only.
#[cfg(test)]
pub(crate) fn creds(user: &str, password: &str) -> Credentials {
    Credentials { user: user.into(), password: password.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test] fn credentials_require_user_and_password() {
        assert!(checked("".into(), "dummy-password-not-real".into()).is_err());
        assert!(checked("  ".into(), "dummy-password-not-real".into()).is_err());
        assert!(checked("testuser".into(), "".into()).is_err());
        assert!(checked("u".repeat(257), "x".into()).is_err());
        assert!(checked("testuser".into(), "x".repeat(1025)).is_err());
        let c = checked(" testuser ".into(), " dummy ".into()).ok().unwrap();
        assert!(c.user == "testuser" && c.password == " dummy ");
    }
    #[test] fn account_is_per_instance() {
        assert_ne!(account("a"), account("b"));
        assert_eq!(account("uni-koeln"), "ilias-login:uni-koeln");
    }
    #[test] fn keyring_roundtrip_with_fake_store() {
        let fake: RefCell<Option<String>> = RefCell::new(None);
        let c = creds("testuser", "dummy-password-not-real");
        assert!(store_to(&c, |json| -> Result<(), ()> { *fake.borrow_mut() = Some(json.into()); Ok(()) }).is_ok());
        let back = load_from(|| fake.borrow().clone().ok_or(())).unwrap();
        assert!(back.user == c.user && back.password == c.password);
        assert!(load_from(|| Err::<String, _>(())).is_none());
        assert!(load_from(|| Ok::<_, ()>("kein json".into())).is_none());
    }
    #[test] fn keyring_error_reveals_nothing() {
        let err = store_to(&creds("testuser", "dummy-password-not-real"), |_| Err(())).err().unwrap();
        assert_eq!(err, "Schlüsselbund nicht verfügbar");
    }
}
