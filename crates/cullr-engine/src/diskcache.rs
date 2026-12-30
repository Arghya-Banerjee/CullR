//! Optional SQLite thumbnail cache with a single writer.

use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use crossbeam_channel::{Receiver, RecvTimeoutError, Sender, unbounded};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use xxhash_rust::xxh3::xxh3_128;

use crate::{ScannedEntry, scan::path_key};

const MAX_BYTES: i64 = 1024 * 1024 * 1024;
const VERSION: i64 = 1;

type Fingerprint = [u8; 16];

enum Message {
    Store {
        key: Fingerprint,
        width: u32,
        height: u32,
        bytes: Vec<u8>,
    },
    Touch(Fingerprint),
}

#[derive(Clone)]
pub(crate) struct Client {
    path: Arc<PathBuf>,
    enabled: Arc<AtomicBool>,
    sender: Sender<Message>,
}

thread_local! {
    static READER: RefCell<Option<(PathBuf, Connection)>> = const { RefCell::new(None) };
}

pub(crate) fn start(path: PathBuf) -> Option<(Client, JoinHandle<()>)> {
    let (sender, receiver) = unbounded();
    let path = Arc::new(path);
    let db = path.clone();
    let enabled = Arc::new(AtomicBool::new(false));
    let ready = enabled.clone();
    let worker = thread::Builder::new()
        .name("cullr-thumbdb".into())
        .spawn(move || {
            let result = run(&db, &ready, &receiver);
            ready.store(false, Ordering::Relaxed);
            if let Err(error) = result {
                tracing::warn!(%error, path = %db.display(), "thumbnail cache unavailable");
            }
        })
        .ok()?;
    Some((
        Client {
            path,
            enabled,
            sender,
        },
        worker,
    ))
}

impl Client {
    pub(crate) fn get(&self, entry: &ScannedEntry) -> Option<Vec<u8>> {
        if !self.enabled.load(Ordering::Relaxed) {
            return None;
        }
        let key = key(entry);
        let value = READER.with(|reader| {
            let mut reader = reader.borrow_mut();
            if reader
                .as_ref()
                .is_none_or(|(path, _)| path != self.path.as_ref())
            {
                let connection = Connection::open_with_flags(
                    self.path.as_ref(),
                    OpenFlags::SQLITE_OPEN_READ_ONLY,
                )
                .ok()?;
                *reader = Some((self.path.as_ref().clone(), connection));
            }
            reader
                .as_ref()?
                .1
                .query_row(
                    "SELECT data FROM thumbs WHERE key = ?1",
                    [key.as_slice()],
                    |row| row.get(0),
                )
                .optional()
                .ok()
                .flatten()
        });
        if value.is_some() {
            let _ = self.sender.send(Message::Touch(key));
        }
        value
    }

    pub(crate) fn put(&self, entry: &ScannedEntry, width: u32, height: u32, bytes: Vec<u8>) {
        if self.enabled.load(Ordering::Relaxed) {
            let _ = self.sender.send(Message::Store {
                key: key(entry),
                width,
                height,
                bytes,
            });
        }
    }
}

fn key(entry: &ScannedEntry) -> Fingerprint {
    let file = &entry.file;
    let mut data = path_key(&file.path).into_bytes();
    data.push(0);
    data.extend_from_slice(&file.size.to_le_bytes());
    let time = match file.modified.duration_since(UNIX_EPOCH) {
        Ok(time) => i128::try_from(time.as_nanos()).unwrap_or(i128::MAX),
        Err(error) => -i128::try_from(error.duration().as_nanos()).unwrap_or(i128::MAX),
    };
    data.extend_from_slice(&time.to_le_bytes());
    data.extend_from_slice(&512u32.to_le_bytes());
    xxh3_128(&data).to_le_bytes()
}

fn run(
    path: &Path,
    ready: &AtomicBool,
    receiver: &Receiver<Message>,
) -> Result<(), Box<dyn std::error::Error>> {
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        fs::create_dir_all(parent)?;
    }
    let mut connection = Connection::open(path)?;
    connection.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA temp_store=MEMORY;
         PRAGMA mmap_size=268435456; CREATE TABLE IF NOT EXISTS meta(version INTEGER NOT NULL);",
    )?;
    let version: Option<i64> = connection
        .query_row("SELECT version FROM meta LIMIT 1", [], |row| row.get(0))
        .optional()?;
    if version != Some(VERSION) {
        let tx = connection.transaction()?;
        tx.execute_batch(
            "DROP TABLE IF EXISTS thumbs; DELETE FROM meta;
             CREATE TABLE thumbs(key BLOB PRIMARY KEY, bucket INTEGER NOT NULL, width INTEGER NOT NULL,
             height INTEGER NOT NULL, data BLOB NOT NULL, last_access INTEGER NOT NULL) WITHOUT ROWID;
             CREATE INDEX thumbs_age ON thumbs(last_access);",
        )?;
        tx.execute("INSERT INTO meta VALUES(?1)", [VERSION])?;
        tx.commit()?;
    }
    trim(&connection)?;
    ready.store(true, Ordering::Relaxed);
    let mut stored = 0;
    while let Ok(first) = receiver.recv() {
        let mut batch = vec![first];
        let deadline = std::time::Instant::now() + Duration::from_millis(250);
        while batch.len() < 64 {
            match receiver.recv_deadline(deadline) {
                Ok(message) => batch.push(message),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        let tx = connection.transaction()?;
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let now = i64::try_from(now.as_millis()).unwrap_or(i64::MAX);
        for message in batch {
            match message {
                Message::Store {
                    key,
                    width,
                    height,
                    bytes,
                } => {
                    tx.execute(
                        "INSERT OR REPLACE INTO thumbs VALUES(?1, 512, ?2, ?3, ?4, ?5)",
                        params![key.as_slice(), width, height, bytes, now],
                    )?;
                    stored += 1;
                }
                Message::Touch(key) => {
                    tx.execute(
                        "UPDATE thumbs SET last_access=?1 WHERE key=?2",
                        params![now, key.as_slice()],
                    )?;
                }
            }
        }
        tx.commit()?;
        if stored >= 500 {
            trim(&connection)?;
            stored = 0;
        }
    }
    Ok(())
}

fn trim(connection: &Connection) -> rusqlite::Result<()> {
    let mut used: i64 = connection.query_row(
        "SELECT COALESCE(SUM(length(data)), 0) FROM thumbs",
        [],
        |row| row.get(0),
    )?;
    while used > MAX_BYTES {
        let oldest = connection
            .query_row(
                "SELECT key, length(data) FROM thumbs ORDER BY last_access LIMIT 1",
                [],
                |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, i64>(1)?)),
            )
            .optional()?;
        let Some((key, bytes)) = oldest else { break };
        connection.execute("DELETE FROM thumbs WHERE key = ?1", [key])?;
        used -= bytes;
    }
    Ok(())
}
