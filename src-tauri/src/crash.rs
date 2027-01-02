use std::any::Any;
use std::backtrace::Backtrace;
use std::env::consts::{ARCH, OS};
use std::fs::{self, File};
use std::io::{self, Seek, Write};
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

const KEPT_RECORDS: usize = 10;
const UNKNOWN_CAUSE: &str = "The app closed without telling why. \
    The system may have stopped it, or a library may have failed.";
const HIDDEN_MESSAGE: &str = "not written here, because it may have data of the project";

/// A file that stays in the folder of the app only if the app does not close well.
///
/// It exists from the start, because a library that fails gives no time to write it.
pub struct CrashRecord {
    path: PathBuf,
    file: Mutex<File>,
    has_cause: AtomicBool,
}

impl CrashRecord {
    /// Creates the file of this run, writes there any failure from now on and deletes the old files.
    pub fn start(folder: &Path) -> io::Result<Arc<Self>> {
        fs::create_dir_all(folder)?;
        let record = Arc::new(Self::create(folder)?);
        let hooked = Arc::clone(&record);
        let print = panic::take_hook();
        panic::set_hook(Box::new(move |failure| {
            print(failure);
            if let Err(error) = hooked.write_cause(&describe(failure)) {
                eprintln!("could not write the crash record: {error}");
            }
        }));
        if let Err(error) = delete_old(folder) {
            eprintln!("could not delete the old crash records: {error}");
        }
        Ok(record)
    }

    /// Deletes the file, because the app closes well. A failure that was written stays.
    pub fn close(&self) -> io::Result<()> {
        if self.has_cause.load(Ordering::Acquire) {
            return Ok(());
        }
        fs::remove_file(&self.path)
    }

    fn create(folder: &Path) -> io::Result<Self> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let milliseconds = now.map_or(0, |time| time.as_millis());
        // The names sort by date.
        let path = folder.join(format!("{milliseconds:015}-{}.txt", process::id()));
        let file = File::create_new(&path)?;
        // The system frees it if the app dies, so a locked file belongs to an open app.
        file.try_lock()?;
        let record = Self {
            path,
            file: Mutex::new(file),
            has_cause: AtomicBool::new(false),
        };
        record.write(UNKNOWN_CAUSE)?;
        Ok(record)
    }

    fn write_cause(&self, cause: &str) -> io::Result<()> {
        self.has_cause.store(true, Ordering::Release);
        self.write(cause)
    }

    fn write(&self, cause: &str) -> io::Result<()> {
        let version = env!("CARGO_PKG_VERSION");
        let text = format!("MeshAIX {version}, {OS} {ARCH}\n\n{cause}\n");
        let mut file = self.file.lock().unwrap_or_else(PoisonError::into_inner);
        file.set_len(0)?;
        file.rewind()?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    }
}

fn describe(failure: &PanicHookInfo) -> String {
    let message = fixed_message(failure.payload()).unwrap_or(HIDDEN_MESSAGE);
    let place = failure
        .location()
        .map_or_else(|| "unknown".to_owned(), ToString::to_string);
    let current = thread::current();
    let thread = current.name().unwrap_or("unnamed");
    let calls = Backtrace::force_capture();
    format!("Message: {message}\nPlace: {place}\nThread: {thread}\n\n{calls}")
}

/// Gives the message only if it is a text of the code, which cannot have keys or names.
fn fixed_message(payload: &(dyn Any + Send)) -> Option<&'static str> {
    payload.downcast_ref::<&'static str>().copied()
}

/// Keeps the newest records, and the ones of the apps that are still open.
fn delete_old(folder: &Path) -> io::Result<()> {
    let mut paths = fs::read_dir(folder)?
        .map(|entry| entry.map(|entry| entry.path()))
        .collect::<io::Result<Vec<_>>>()?;
    paths.sort();
    paths.reverse();
    for path in paths.iter().skip(KEPT_RECORDS) {
        if File::open(path)?.try_lock().is_ok() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::process::{Command, Stdio};

    use super::*;

    const FOLDER: &str = "MESHAIX_TEST_CRASHES";
    const ENDING: &str = "MESHAIX_TEST_ENDING";

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder = env::temp_dir().join(format!("meshaix-{name}-{}", process::id()));
            fs::create_dir_all(&folder).expect("folder");
            Self(folder)
        }

        /// The records, the oldest first.
        fn records(&self) -> Vec<String> {
            let entries = fs::read_dir(&self.0).expect("folder");
            let mut paths: Vec<_> = entries.map(|entry| entry.expect("entry").path()).collect();
            paths.sort();
            let read = |path: &PathBuf| fs::read_to_string(path).expect("record");
            paths.iter().map(read).collect()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).expect("folder");
        }
    }

    /// Runs `ends_as_asked` in another process, because a failure affects all of it.
    fn end_with(ending: &str) -> Vec<String> {
        let folder = Folder::new(ending);
        Command::new(env::current_exe().expect("this test"))
            .args(["--exact", "crash::tests::ends_as_asked"])
            .env(FOLDER, &folder.0)
            .env(ENDING, ending)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .expect("a process");
        folder.records()
    }

    /// Does nothing, unless another test runs it.
    #[test]
    fn ends_as_asked() {
        let Some(folder) = env::var_os(FOLDER) else {
            return;
        };
        let record = CrashRecord::start(Path::new(&folder)).expect("record");
        let secret = "sk-secret";
        let fail = |ending: &str| match ending {
            "fixed" => panic!("a fixed message"),
            "data" => panic!("wrong part: {secret}"),
            "abort" => process::abort(),
            _ => {}
        };
        let ending = env::var(ENDING).expect("an ending");
        // The app that closes after a failure must not delete what it wrote.
        let _ = panic::catch_unwind(|| fail(&ending));
        record.close().expect("close");
    }

    #[test]
    fn leaves_nothing_when_the_app_closes_well() {
        assert_eq!(end_with("well"), [""; 0]);
    }

    #[test]
    fn writes_the_cause_of_a_failure() {
        let records = end_with("fixed");
        let [record] = &records[..] else {
            panic!("one record: {records:?}");
        };
        assert!(record.starts_with("MeshAIX "), "{record}");
        assert!(record.contains("Message: a fixed message\n"), "{record}");
        assert!(record.contains("crash.rs:"), "{record}");
        assert!(record.contains("Thread: "), "{record}");
        assert!(record.contains("ends_as_asked::"), "the calls: {record}");
        assert!(!record.contains(UNKNOWN_CAUSE), "{record}");
    }

    #[test]
    fn hides_a_message_that_may_have_data() {
        let record = end_with("data").concat();
        assert!(record.contains(HIDDEN_MESSAGE), "{record}");
        assert!(record.contains("crash.rs:"), "{record}");
        assert!(!record.contains("sk-secret"), "{record}");
        assert!(!record.contains("wrong part"), "{record}");
    }

    #[test]
    fn leaves_a_record_when_there_is_no_time_to_write_it() {
        let record = end_with("abort").concat();
        assert!(record.contains(UNKNOWN_CAUSE), "{record}");
    }

    #[test]
    fn deletes_the_old_records_but_not_the_ones_in_use() {
        let folder = Folder::new("old");
        for number in 0..KEPT_RECORDS + 3 {
            let path = folder.0.join(format!("{number:015}-1.txt"));
            fs::write(path, number.to_string()).expect("record");
        }
        let in_use = File::open(folder.0.join(format!("{:015}-1.txt", 0))).expect("record");
        in_use.lock().expect("lock");
        delete_old(&folder.0).expect("clean");
        // Windows does not read a file that is locked.
        drop(in_use);
        let kept = folder.records();
        assert_eq!(kept.len(), KEPT_RECORDS + 1);
        assert_eq!(kept[..2], ["0", "3"]);
    }
}
