use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use meshaix_agent::{Client, Connection, Reasoning, Server};
use meshaix_project::{random_name, remove_leftovers, replace_file};
use serde::{Deserialize, Serialize};

use crate::failure::{ConnectionErrorCode, Failure};
use crate::keeper::report;
use crate::keychain::Keychain;

/// What the user wrote about a connection, saved or not.
#[derive(Deserialize)]
pub struct Draft {
    /// The one that it changes, or none for a new one.
    id: Option<String>,
    name: String,
    address: String,
    model: String,
    /// None leaves it to the service.
    reasoning: Option<Reasoning>,
    /// None leaves the key that is already saved.
    key: Option<String>,
}

/// Every connection, as the page knows them. It never has a key.
#[derive(Debug, PartialEq, Serialize)]
pub struct ConnectionList {
    pub chosen: Option<String>,
    pub connections: Vec<ConnectionSummary>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ConnectionSummary {
    pub id: String,
    pub name: String,
    pub address: String,
    pub model: String,
    pub reasoning: Option<Reasoning>,
    pub key: KeyPlace,
}

/// Where the key of a connection is.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyPlace {
    None,
    Keychain,
    /// Only in the memory of the app, until it closes.
    Session,
}

#[derive(Default, Deserialize, Serialize)]
struct Saved {
    chosen: Option<String>,
    connections: Vec<SavedConnection>,
}

#[derive(Deserialize, Serialize)]
struct SavedConnection {
    id: String,
    name: String,
    address: String,
    model: String,
    /// A file of an older version does not have it.
    #[serde(default)]
    reasoning: Option<Reasoning>,
    /// The name of its key in the keychain. Each key gets its own, so a half-made change cannot
    /// leave a key with the address of another.
    key_name: Option<String>,
}

enum NewKey {
    InKeychain(String),
    InSession(String),
}

/// The connections that the user saved, in a file of the app, and their keys, in the keychain.
pub struct Connections {
    file: PathBuf,
    keychain: Box<dyn Keychain>,
    /// The keys that the keychain did not take, by connection.
    session_keys: HashMap<String, String>,
}

impl Draft {
    fn clean(self) -> Self {
        let trim = |text: String| text.trim().to_owned();
        Self {
            id: self.id,
            name: trim(self.name),
            address: trim(self.address),
            model: trim(self.model),
            reasoning: self.reasoning,
            key: self.key.map(trim).filter(|key| !key.is_empty()),
        }
    }
}

impl Connections {
    /// Uses the file, which may not exist yet.
    pub fn new(file: PathBuf, keychain: Box<dyn Keychain>) -> Self {
        Self {
            file,
            keychain,
            session_keys: HashMap::new(),
        }
    }

    /// Lists them without their keys.
    pub fn list(&self) -> Result<ConnectionList, Failure> {
        Ok(self.describe(self.read()?))
    }

    /// Adds a connection and chooses it, or changes one that was saved.
    pub fn save(&mut self, draft: Draft) -> Result<ConnectionList, Failure> {
        let draft = draft.clean();
        if draft.name.is_empty() || draft.model.is_empty() {
            return Err(fail(
                ConnectionErrorCode::Incomplete,
                "the name or the model is missing",
            ));
        }
        // Only to check the address and the key.
        Client::new(Connection::new(
            draft.address.clone(),
            draft.model.clone(),
            draft.key.clone(),
        ))?;
        let mut saved = self.read()?;
        let position = match &draft.id {
            Some(id) => Some(find(&saved, id)?),
            None => None,
        };
        let old = position.map(|position| &saved.connections[position]);
        let old_key = old.and_then(|old| old.key_name.clone());
        let keeps_key = old.is_some_and(|old| is_same_server(&old.address, &draft.address));
        let id = match draft.id {
            Some(id) => id,
            None => random_name().map_err(not_written)?,
        };

        let new_key = draft.key.map(|key| self.store_key(key)).transpose()?;
        let key_name = match &new_key {
            Some(NewKey::InKeychain(name)) => Some(name.clone()),
            Some(NewKey::InSession(_)) => None,
            None => old_key.clone().filter(|_| keeps_key),
        };
        let connection = SavedConnection {
            id: id.clone(),
            name: draft.name,
            address: draft.address,
            model: draft.model,
            reasoning: draft.reasoning,
            key_name: key_name.clone(),
        };
        match position {
            Some(position) => saved.connections[position] = connection,
            None => {
                saved.connections.push(connection);
                saved.chosen = Some(id.clone());
            }
        }
        if let Err(failure) = self.write(&saved) {
            if let Some(NewKey::InKeychain(name)) = new_key {
                self.discard_key(&name);
            }
            return Err(failure);
        }

        if let Some(old_key) = old_key.filter(|old_key| Some(old_key) != key_name.as_ref()) {
            self.discard_key(&old_key);
        }
        if let Some(NewKey::InSession(key)) = new_key {
            self.session_keys.insert(id, key);
        } else if new_key.is_some() || !keeps_key {
            self.session_keys.remove(&id);
        }
        Ok(self.describe(saved))
    }

    /// Picks the one to use.
    pub fn choose(&mut self, id: &str) -> Result<ConnectionList, Failure> {
        let mut saved = self.read()?;
        find(&saved, id)?;
        saved.chosen = Some(id.to_owned());
        self.write(&saved)?;
        Ok(self.describe(saved))
    }

    /// Deletes a connection with its key. If it was the chosen one, none is left chosen.
    pub fn delete(&mut self, id: &str) -> Result<ConnectionList, Failure> {
        let mut saved = self.read()?;
        let position = find(&saved, id)?;
        self.forget_key(&saved.connections[position])?;
        saved.connections.remove(position);
        // Another one could send the work of the user to a company that nobody picked.
        saved.chosen = saved.chosen.filter(|chosen| chosen != id);
        self.write(&saved)?;
        Ok(self.describe(saved))
    }

    /// Deletes only the key.
    pub fn delete_key(&mut self, id: &str) -> Result<ConnectionList, Failure> {
        let mut saved = self.read()?;
        let position = find(&saved, id)?;
        self.forget_key(&saved.connections[position])?;
        saved.connections[position].key_name = None;
        self.write(&saved)?;
        Ok(self.describe(saved))
    }

    /// Gives what a client needs to try a draft, with the saved key if it goes to the same server.
    pub fn prepare(&self, draft: Draft) -> Result<Connection, Failure> {
        let draft = draft.clean();
        let key = match (draft.key, &draft.id) {
            (Some(key), _) => Some(key),
            (None, Some(id)) => self.read_key(id, &draft.address)?,
            (None, None) => None,
        };
        let mut connection = Connection::new(draft.address, draft.model, key);
        connection.reasoning = draft.reasoning;
        Ok(connection)
    }

    /// Gives what a client needs to use the chosen connection.
    pub fn prepare_chosen(&self) -> Result<Connection, Failure> {
        let saved = self.read()?;
        let problem = "no connection is chosen";
        let id = saved
            .chosen
            .as_deref()
            .ok_or_else(|| fail(ConnectionErrorCode::MissingConnection, problem))?;
        let chosen = &saved.connections[find(&saved, id)?];
        let key = self.read_key(id, &chosen.address)?;
        let mut connection = Connection::new(chosen.address.clone(), chosen.model.clone(), key);
        connection.reasoning = chosen.reasoning;
        Ok(connection)
    }

    fn read_key(&self, id: &str, address: &str) -> Result<Option<String>, Failure> {
        let saved = self.read()?;
        let connection = &saved.connections[find(&saved, id)?];
        if !is_same_server(&connection.address, address) {
            return Ok(None);
        }
        if let Some(key) = self.session_keys.get(id) {
            return Ok(Some(key.clone()));
        }
        let Some(name) = &connection.key_name else {
            return Ok(None);
        };
        let missing = |problem: &str| fail(ConnectionErrorCode::MissingKey, problem);
        let key = self.keychain.read(name);
        key.map_err(|problem| missing(&problem))?
            .map(Some)
            .ok_or_else(|| missing("the key is not in the keychain anymore"))
    }

    fn store_key(&self, key: String) -> Result<NewKey, Failure> {
        let name = random_name().map_err(not_written)?;
        Ok(match self.keychain.write(&name, &key) {
            Ok(()) => NewKey::InKeychain(name),
            Err(problem) => {
                eprintln!("the key stays only until the app closes: {problem}");
                NewKey::InSession(key)
            }
        })
    }

    fn forget_key(&mut self, connection: &SavedConnection) -> Result<(), Failure> {
        if let Some(name) = &connection.key_name {
            let deleted = self.keychain.delete(name);
            deleted.map_err(|problem| fail(ConnectionErrorCode::KeyNotDeleted, &problem))?;
        }
        self.session_keys.remove(&connection.id);
        Ok(())
    }

    /// Deletes a key that no connection uses, so a problem with it does not stop anything.
    fn discard_key(&self, name: &str) {
        if let Err(problem) = self.keychain.delete(name) {
            eprintln!("an old key stays in the keychain: {problem}");
        }
    }

    fn describe(&self, saved: Saved) -> ConnectionList {
        let describe = |connection: SavedConnection| ConnectionSummary {
            key: if self.session_keys.contains_key(&connection.id) {
                KeyPlace::Session
            } else if connection.key_name.is_some() {
                KeyPlace::Keychain
            } else {
                KeyPlace::None
            },
            id: connection.id,
            name: connection.name,
            address: connection.address,
            model: connection.model,
            reasoning: connection.reasoning,
        };
        ConnectionList {
            chosen: saved.chosen,
            connections: saved.connections.into_iter().map(describe).collect(),
        }
    }

    /// Reads the file every time, because another window of the app may have changed it.
    fn read(&self) -> Result<Saved, Failure> {
        let bytes = match fs::read(&self.file) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Saved::default()),
            bytes => bytes
                .map_err(|error| fail(ConnectionErrorCode::SettingsNotRead, &error.to_string()))?,
        };
        serde_json::from_slice(&bytes).or_else(|error| {
            eprintln!("the connections are damaged: {error}");
            self.set_aside()
                .map_err(|error| fail(ConnectionErrorCode::SettingsNotRead, &error.to_string()))?;
            Ok(Saved::default())
        })
    }

    /// Keeps a file that cannot be read, so the user can start again without losing it.
    fn set_aside(&self) -> io::Result<()> {
        fs::rename(&self.file, self.file.with_extension("damaged.json"))
    }

    fn write(&self, saved: &Saved) -> Result<(), Failure> {
        write_file(&self.file, saved).map_err(not_written)?;
        report(remove_leftovers(&self.file));
        Ok(())
    }
}

fn write_file(file: &Path, saved: &Saved) -> io::Result<()> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    replace_file(file, &serde_json::to_vec_pretty(saved)?)
}

fn find(saved: &Saved, id: &str) -> Result<usize, Failure> {
    let position = saved.connections.iter().position(|other| other.id == id);
    position.ok_or_else(|| {
        fail(
            ConnectionErrorCode::MissingConnection,
            "another window may have deleted it",
        )
    })
}

fn is_same_server(one: &str, other: &str) -> bool {
    match (Server::read(one), Server::read(other)) {
        (Ok(one), Ok(other)) => one.origin == other.origin,
        _ => false,
    }
}

fn fail(code: ConnectionErrorCode, detail: &str) -> Failure {
    Failure::connection(code, detail)
}

fn not_written(error: io::Error) -> Failure {
    fail(ConnectionErrorCode::SettingsNotWritten, &error.to_string())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};

    use serde_json::{Value, json};

    use super::*;

    const KEY: &str = "sk-very-secret-0123456789";
    const OTHER_KEY: &str = "sk-another-secret-987654";

    /// A keychain in memory, which can be locked.
    #[derive(Clone, Default)]
    struct FakeKeychain {
        secrets: Arc<Mutex<HashMap<String, String>>>,
        is_locked: Arc<AtomicBool>,
    }

    impl FakeKeychain {
        fn open(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, String>>, String> {
            if self.is_locked.load(Ordering::Relaxed) {
                return Err("it is locked".to_owned());
            }
            Ok(self.secrets.lock().expect("secrets"))
        }

        fn lock(&self, is_locked: bool) {
            self.is_locked.store(is_locked, Ordering::Relaxed);
        }

        fn keys(&self) -> Vec<String> {
            let secrets = self.secrets.lock().expect("secrets");
            secrets.values().cloned().collect()
        }
    }

    impl Keychain for FakeKeychain {
        fn read(&self, name: &str) -> Result<Option<String>, String> {
            Ok(self.open()?.get(name).cloned())
        }

        fn write(&self, name: &str, secret: &str) -> Result<(), String> {
            self.open()?.insert(name.to_owned(), secret.to_owned());
            Ok(())
        }

        fn delete(&self, name: &str) -> Result<(), String> {
            self.open()?.remove(name);
            Ok(())
        }
    }

    struct App {
        connections: Connections,
        keychain: FakeKeychain,
    }

    impl App {
        fn start() -> Self {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let number = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("meshaix-connections-{}-{number}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let keychain = FakeKeychain::default();
            let file = folder.join("connections.json");
            let connections = Connections::new(file, Box::new(keychain.clone()));
            Self {
                connections,
                keychain,
            }
        }

        /// Forgets what is only in memory, as opening the app again does.
        fn restart(&mut self) {
            let file = self.connections.file.clone();
            self.connections = Connections::new(file, Box::new(self.keychain.clone()));
        }

        fn save(&mut self, draft: Draft) -> ConnectionSummary {
            let mut list = self
                .connections
                .save(draft)
                .unwrap_or_else(|f| panic!("{}", json!(f)));
            list.connections.pop().expect("a connection")
        }

        fn key_for(&self, id: &str, address: &str) -> Option<String> {
            let connection = self.connections.prepare(draft(Some(id), address, None));
            connection.unwrap_or_else(|f| panic!("{}", json!(f))).key
        }

        fn file(&self) -> String {
            fs::read_to_string(&self.connections.file).expect("file")
        }
    }

    impl Drop for App {
        fn drop(&mut self) {
            if let Some(folder) = self.connections.file.parent() {
                let _ = fs::remove_dir_all(folder);
            }
        }
    }

    const ADDRESS: &str = "https://api.example.com/v1";

    fn draft(id: Option<&str>, address: &str, key: Option<&str>) -> Draft {
        Draft {
            id: id.map(str::to_owned),
            name: " Example ".to_owned(),
            address: format!(" {address} "),
            model: "model".to_owned(),
            reasoning: None,
            key: key.map(str::to_owned),
        }
    }

    fn code<T>(result: Result<T, Failure>) -> Value {
        json!(result.err().expect("a problem"))["code"].take()
    }

    #[test]
    fn keeps_the_key_only_in_the_keychain() {
        let mut app = App::start();
        let saved = app.save(draft(None, ADDRESS, Some(&format!(" {KEY}\n"))));
        assert_eq!((&*saved.name, &*saved.address), ("Example", ADDRESS));
        assert_eq!(saved.key, KeyPlace::Keychain);
        assert_eq!(app.keychain.keys(), [KEY]);
        assert!(!app.file().contains(KEY));
        let list = app.connections.list().unwrap_or_else(|_| panic!("a list"));
        assert!(!json!(list).to_string().contains(KEY));
        assert_eq!(list.chosen, Some(saved.id.clone()));

        app.restart();
        assert_eq!(app.key_for(&saved.id, ADDRESS).as_deref(), Some(KEY));
    }

    #[test]
    fn keeps_how_much_to_think() {
        let mut app = App::start();
        let mut changed = draft(None, ADDRESS, None);
        changed.reasoning = Some(Reasoning::Low);
        assert_eq!(app.save(changed).reasoning, Some(Reasoning::Low));
        app.restart();
        let chosen = app.connections.prepare_chosen();
        let chosen = chosen.unwrap_or_else(|_| panic!("the chosen one"));
        assert_eq!(chosen.reasoning, Some(Reasoning::Low));

        let old = app.file().replace("\"reasoning\": \"low\",", "");
        assert!(!old.contains("reasoning"));
        fs::write(&app.connections.file, old).expect("a file of an older version");
        let list = app.connections.list().unwrap_or_else(|_| panic!("a list"));
        assert_eq!(list.connections[0].reasoning, None);
    }

    #[test]
    fn never_gives_a_key_to_another_server() {
        let mut app = App::start();
        let id = app.save(draft(None, ADDRESS, Some(KEY))).id;
        assert!(app.key_for(&id, "https://api.example.com/v2").is_some());
        for address in [
            "https://api.example.org/v1",
            "https://api.example.com:8443/v1",
            "https://api.example.com.evil.com/v1",
            "http://localhost:1/v1",
            "nonsense",
        ] {
            assert_eq!(app.key_for(&id, address), None, "{address}");
        }

        let moved = app.save(draft(Some(&id), "https://api.example.org/v1", None));
        assert_eq!(moved.key, KeyPlace::None);
        assert!(app.keychain.keys().is_empty());
    }

    #[test]
    fn replaces_and_deletes_the_key() {
        let mut app = App::start();
        let id = app.save(draft(None, ADDRESS, Some(KEY))).id;
        assert_eq!(
            app.save(draft(Some(&id), ADDRESS, None)).key,
            KeyPlace::Keychain
        );
        assert_eq!(
            app.save(draft(Some(&id), ADDRESS, Some(""))).key,
            KeyPlace::Keychain
        );
        app.save(draft(Some(&id), ADDRESS, Some(OTHER_KEY)));
        assert_eq!(app.keychain.keys(), [OTHER_KEY]);

        let list = app
            .connections
            .delete_key(&id)
            .unwrap_or_else(|_| panic!("a list"));
        assert_eq!(list.connections[0].key, KeyPlace::None);
        assert!(app.keychain.keys().is_empty());
        assert_eq!(app.key_for(&id, ADDRESS), None);
    }

    #[test]
    fn keeps_the_key_in_memory_without_a_keychain() {
        let mut app = App::start();
        app.keychain.lock(true);
        let saved = app.save(draft(None, ADDRESS, Some(KEY)));
        assert_eq!(saved.key, KeyPlace::Session);
        assert!(!app.file().contains(KEY));
        assert_eq!(app.key_for(&saved.id, ADDRESS).as_deref(), Some(KEY));
        assert_eq!(app.key_for(&saved.id, "https://api.example.org"), None);

        assert!(app.connections.delete_key(&saved.id).is_ok());
        assert_eq!(app.key_for(&saved.id, ADDRESS), None);

        app.save(draft(Some(&saved.id), ADDRESS, Some(KEY)));
        app.restart();
        assert_eq!(app.key_for(&saved.id, ADDRESS), None);
        let list = app.connections.list().unwrap_or_else(|_| panic!("a list"));
        assert_eq!(list.connections[0].key, KeyPlace::None);

        // With the keychain back, the key moves there.
        app.keychain.lock(false);
        let saved = app.save(draft(Some(&saved.id), ADDRESS, Some(KEY)));
        assert_eq!(saved.key, KeyPlace::Keychain);
    }

    #[test]
    fn says_that_a_key_cannot_be_read_or_deleted() {
        let mut app = App::start();
        let id = app.save(draft(None, ADDRESS, Some(KEY))).id;
        app.keychain.lock(true);
        let unread = app.connections.prepare(draft(Some(&id), ADDRESS, None));
        assert_eq!(code(unread), "missing_key");
        assert_eq!(code(app.connections.delete_key(&id)), "key_not_deleted");
        assert_eq!(code(app.connections.delete(&id)), "key_not_deleted");
        assert!(app.file().contains(&id));

        app.keychain.lock(false);
        app.keychain.secrets.lock().expect("secrets").clear();
        let gone = app.connections.prepare(draft(Some(&id), ADDRESS, None));
        assert_eq!(code(gone), "missing_key");
    }

    #[test]
    fn gives_the_chosen_connection_with_its_key() {
        let mut app = App::start();
        assert_eq!(code(app.connections.prepare_chosen()), "missing_connection");
        app.save(draft(None, ADDRESS, Some("sk-one")));
        let chosen = app.connections.prepare_chosen();
        let chosen = chosen.unwrap_or_else(|f| panic!("{}", json!(f)));
        assert_eq!((&*chosen.address, &*chosen.model), (ADDRESS, "model"));
        assert_eq!(chosen.key.as_deref(), Some("sk-one"));
    }

    #[test]
    fn chooses_and_deletes() {
        let mut app = App::start();
        let first = app.save(draft(None, ADDRESS, Some(KEY))).id;
        let second = app.save(draft(None, "http://localhost:11434/v1", None)).id;
        let chosen = |list: Result<ConnectionList, Failure>| {
            list.unwrap_or_else(|f| panic!("{}", json!(f))).chosen
        };
        assert_eq!(chosen(app.connections.list()), Some(second.clone()));
        assert_eq!(chosen(app.connections.choose(&first)), Some(first.clone()));
        // Changing another one does not choose it.
        let changed = app.connections.save(draft(Some(&second), ADDRESS, None));
        assert_eq!(chosen(changed), Some(first.clone()));

        assert_eq!(chosen(app.connections.delete(&first)), None);
        assert!(app.keychain.keys().is_empty());
        assert_eq!(code(app.connections.choose(&first)), "missing_connection");
    }

    #[test]
    fn rejects_what_cannot_work() {
        let mut app = App::start();
        let mut unnamed = draft(None, ADDRESS, None);
        unnamed.name = " ".to_owned();
        for (draft, expected) in [
            (unnamed, "incomplete"),
            (draft(None, "http://example.com", None), "invalid_address"),
            (draft(None, ADDRESS, Some("a\nb")), "invalid_key"),
            (draft(Some("gone"), ADDRESS, None), "missing_connection"),
        ] {
            assert_eq!(code(app.connections.save(draft)), expected);
        }
        assert!(app.keychain.keys().is_empty() && !app.connections.file.exists());
    }

    #[test]
    fn leaves_no_key_behind_if_the_file_cannot_be_written() {
        let mut app = App::start();
        let id = app.save(draft(None, ADDRESS, Some(KEY))).id;
        protect(&app.connections.file, true);
        for id in [None, Some(&*id)] {
            let saved = app.connections.save(draft(id, ADDRESS, Some(OTHER_KEY)));
            assert_eq!(code(saved), "settings_not_written");
            assert_eq!(app.keychain.keys(), [KEY]);
        }
        protect(&app.connections.file, false);
        assert_eq!(app.key_for(&id, ADDRESS).as_deref(), Some(KEY));
    }

    fn protect(file: &Path, is_protected: bool) {
        let mut permissions = fs::metadata(file).expect("file").permissions();
        permissions.set_readonly(is_protected);
        fs::set_permissions(file, permissions).expect("permissions");
    }

    #[test]
    fn sets_a_damaged_file_aside() {
        let mut app = App::start();
        app.save(draft(None, ADDRESS, None));
        fs::write(&app.connections.file, "{ \"chosen\": ").expect("file");
        let list = app.connections.list().unwrap_or_else(|_| panic!("a list"));
        assert!(list.connections.is_empty());
        assert!(app.connections.file.with_extension("damaged.json").exists());
        app.save(draft(None, ADDRESS, None));
    }
}
