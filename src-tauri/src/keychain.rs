use keyring::{Entry, Error};

/// How the keychain of the system names the app.
const SERVICE: &str = "com.francodelport.meshaix";

/// Keeps secrets by name. A problem is a text without the secret.
pub trait Keychain: Send {
    fn read(&self, name: &str) -> Result<Option<String>, String>;
    fn write(&self, name: &str, secret: &str) -> Result<(), String>;
    /// Works too if there was nothing to delete.
    fn delete(&self, name: &str) -> Result<(), String>;
}

/// The keychain of the system. Any call may wait for the user to unlock it.
pub struct SystemKeychain;

impl Keychain for SystemKeychain {
    fn read(&self, name: &str) -> Result<Option<String>, String> {
        ignore_missing(open(name).and_then(|entry| entry.get_password()))
    }

    fn write(&self, name: &str, secret: &str) -> Result<(), String> {
        open(name)
            .and_then(|entry| entry.set_password(secret))
            .map_err(|error| error.to_string())
    }

    fn delete(&self, name: &str) -> Result<(), String> {
        ignore_missing(open(name).and_then(|entry| entry.delete_credential())).map(|_| ())
    }
}

fn open(name: &str) -> Result<Entry, Error> {
    Entry::new(SERVICE, name)
}

fn ignore_missing<T>(result: Result<T, Error>) -> Result<Option<T>, String> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}
