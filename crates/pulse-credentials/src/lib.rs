use std::{collections::HashMap, sync::Mutex};

use thiserror::Error;

const SERVICE: &str = "org.linxira.pulse";

#[derive(Debug, Error)]
pub enum CredentialError {
    #[error("credential store operation failed: {0}")]
    Backend(#[from] keyring::Error),
    #[error("credential store state is unavailable")]
    StateUnavailable,
}

pub trait CredentialStore: Send + Sync {
    /// Stores or replaces a secret under an opaque reference.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform credential backend cannot store it.
    fn set(&self, reference: &str, secret: &str) -> Result<(), CredentialError>;

    /// Reads a secret by opaque reference.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform credential backend cannot be queried.
    fn get(&self, reference: &str) -> Result<Option<String>, CredentialError>;

    /// Removes a secret by opaque reference.
    ///
    /// # Errors
    ///
    /// Returns an error if the platform credential backend cannot remove it.
    fn delete(&self, reference: &str) -> Result<(), CredentialError>;
}

#[derive(Debug, Default)]
pub struct SystemCredentialStore;

impl CredentialStore for SystemCredentialStore {
    fn set(&self, reference: &str, secret: &str) -> Result<(), CredentialError> {
        keyring::Entry::new(SERVICE, reference)?.set_password(secret)?;
        Ok(())
    }

    fn get(&self, reference: &str) -> Result<Option<String>, CredentialError> {
        match keyring::Entry::new(SERVICE, reference)?.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }

    fn delete(&self, reference: &str) -> Result<(), CredentialError> {
        match keyring::Entry::new(SERVICE, reference)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }
}

#[derive(Debug, Default)]
pub struct MemoryCredentialStore {
    secrets: Mutex<HashMap<String, String>>,
}

impl CredentialStore for MemoryCredentialStore {
    fn set(&self, reference: &str, secret: &str) -> Result<(), CredentialError> {
        self.secrets
            .lock()
            .map_err(|_| CredentialError::StateUnavailable)?
            .insert(reference.into(), secret.into());
        Ok(())
    }

    fn get(&self, reference: &str) -> Result<Option<String>, CredentialError> {
        Ok(self
            .secrets
            .lock()
            .map_err(|_| CredentialError::StateUnavailable)?
            .get(reference)
            .cloned())
    }

    fn delete(&self, reference: &str) -> Result<(), CredentialError> {
        self.secrets
            .lock()
            .map_err(|_| CredentialError::StateUnavailable)?
            .remove(reference);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{CredentialStore, MemoryCredentialStore};

    #[test]
    fn memory_store_round_trips_and_deletes_secrets() {
        let store = MemoryCredentialStore::default();
        store
            .set("provider-1", "secret")
            .expect("secret should store");
        assert_eq!(
            store.get("provider-1").expect("secret should load"),
            Some("secret".into())
        );
        store.delete("provider-1").expect("secret should delete");
        assert_eq!(store.get("provider-1").expect("store should load"), None);
    }
}
