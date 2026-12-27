//! App-owned single-instance IPC over a Unix-domain socket.
//!
//! The warm instance listens on `$XDG_RUNTIME_DIR/poe2-overlay.sock`; a
//! short-lived forwarder (`poe2-overlay --price-check`, etc.) sends its flag and
//! exits. Each message is one newline-terminated flag line parsed with the same
//! CLI grammar as argv.

use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

use crate::cli::{parse_args, Cli, CliError, Flag};

pub const SOCKET_NAME: &str = "poe2-overlay.sock";

#[derive(Debug)]
pub enum IpcError {
    MissingRuntimeDir,
    /// No warm instance answered the socket.
    NoServer(PathBuf),
    /// Another live listener already owns the socket.
    AlreadyRunning(PathBuf),
    BadMessage(String),
    Io(std::io::Error),
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::MissingRuntimeDir => f.write_str("XDG_RUNTIME_DIR is not set"),
            IpcError::NoServer(path) => {
                write!(f, "no warm poe2-overlay is listening at {}", path.display())
            }
            IpcError::AlreadyRunning(path) => {
                write!(f, "another poe2-overlay owns {}", path.display())
            }
            IpcError::BadMessage(message) => write!(f, "bad IPC message: {message}"),
            IpcError::Io(error) => write!(f, "IPC socket error: {error}"),
        }
    }
}

impl std::error::Error for IpcError {}

impl From<std::io::Error> for IpcError {
    fn from(error: std::io::Error) -> Self {
        IpcError::Io(error)
    }
}

/// Socket path inside a runtime directory, or the missing-directory error.
pub fn socket_path_in(runtime_dir: Option<&Path>) -> Result<PathBuf, IpcError> {
    match runtime_dir {
        Some(dir) if !dir.as_os_str().is_empty() => Ok(dir.join(SOCKET_NAME)),
        _ => Err(IpcError::MissingRuntimeDir),
    }
}

/// Socket path from `$XDG_RUNTIME_DIR`.
pub fn default_socket_path() -> Result<PathBuf, IpcError> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from);
    socket_path_in(dir.as_deref())
}

/// Send one flag to the warm instance and return as soon as the socket write
/// succeeds. A missing listener is a clean [`IpcError::NoServer`].
pub fn forward(socket_path: &Path, flag: Flag) -> Result<(), IpcError> {
    let mut stream = match UnixStream::connect(socket_path) {
        Ok(stream) => stream,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Err(IpcError::NoServer(socket_path.to_path_buf()));
        }
        Err(error) => return Err(IpcError::Io(error)),
    };
    stream.write_all(flag.as_str().as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    Ok(())
}

/// Forward through the default XDG runtime socket.
pub fn forward_to_warm(flag: Flag) -> Result<(), IpcError> {
    let path = default_socket_path()?;
    forward(&path, flag)
}

/// The warm instance's listener. Dropping it removes the socket file.
pub struct Listener {
    path: PathBuf,
    listener: UnixListener,
}

impl Listener {
    /// Bind the socket, recovering a stale file left by a crashed instance. A
    /// live listener at the path yields [`IpcError::AlreadyRunning`] rather
    /// than being clobbered.
    pub fn bind(path: &Path) -> Result<Self, IpcError> {
        if path.exists() {
            match UnixStream::connect(path) {
                Ok(_) => return Err(IpcError::AlreadyRunning(path.to_path_buf())),
                Err(_) => {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        let listener = UnixListener::bind(path)?;
        Ok(Self { path: path.to_path_buf(), listener })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Accept one connection and read its flag. Per-connection errors leave
    /// the listener alive for the next client.
    pub fn accept_one(&self) -> Result<Flag, IpcError> {
        let (stream, _) = self.listener.accept()?;
        read_flag(stream)
    }

    /// Blocking serve loop; `handler` runs on the listener thread, so callers
    /// should be fast (spawn work onto a worker queue).
    pub fn serve(self, mut handler: impl FnMut(Flag)) -> ! {
        loop {
            match self.accept_one() {
                Ok(flag) => handler(flag),
                Err(error) => eprintln!("[ipc] {error}"),
            }
        }
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn read_flag(stream: UnixStream) -> Result<Flag, IpcError> {
    let mut line = String::new();
    let mut reader = BufReader::new(stream);
    let read = reader.read_line(&mut line)?;
    if read == 0 {
        return Err(IpcError::BadMessage("empty connection".into()));
    }
    match parse_args(line.split_whitespace()) {
        Ok(Cli::Action(flag)) => Ok(flag),
        Ok(Cli::Run) => Err(IpcError::BadMessage("missing action flag".into())),
        Err(CliError::UnknownFlag(arg)) => Err(IpcError::BadMessage(format!("unknown flag {arg}"))),
        Err(error) => Err(IpcError::BadMessage(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_socket(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("poe2-overlay-ipc-{name}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(SOCKET_NAME)
    }

    #[test]
    fn forwarder_round_trips_flags_over_a_temp_socket() {
        let path = temp_socket("roundtrip");
        let listener = Listener::bind(&path).unwrap();
        let server = thread::spawn(move || listener.accept_one().unwrap());
        forward(&path, Flag::PriceCheck).unwrap();
        assert_eq!(server.join().unwrap(), Flag::PriceCheck);
    }

    #[test]
    fn stale_socket_file_is_recovered() {
        let path = temp_socket("stale");
        {
            let stale = UnixListener::bind(&path).unwrap();
            drop(stale);
        }
        assert!(path.exists());
        let listener = Listener::bind(&path).expect("stale socket removed");
        let server = thread::spawn(move || listener.accept_one().unwrap());
        forward(&path, Flag::Hide).unwrap();
        assert_eq!(server.join().unwrap(), Flag::Hide);
    }

    #[test]
    fn live_listener_is_not_clobbered() {
        let path = temp_socket("live");
        let _live = Listener::bind(&path).unwrap();
        assert!(matches!(Listener::bind(&path), Err(IpcError::AlreadyRunning(_))));
    }

    #[test]
    fn missing_runtime_dir_is_a_clean_error() {
        assert!(matches!(socket_path_in(None), Err(IpcError::MissingRuntimeDir)));
        assert!(matches!(
            socket_path_in(Some(Path::new(""))),
            Err(IpcError::MissingRuntimeDir)
        ));
    }

    #[test]
    fn no_warm_instance_is_a_clean_error() {
        let path = temp_socket("noserver");
        assert!(matches!(forward(&path, Flag::PriceCheck), Err(IpcError::NoServer(_))));
    }

    #[test]
    fn concurrent_sends_are_all_delivered() {
        let path = temp_socket("concurrent");
        let listener = Listener::bind(&path).unwrap();
        let count = 8;
        let server = thread::spawn(move || {
            let mut got = Vec::new();
            for _ in 0..count {
                got.push(listener.accept_one().unwrap());
            }
            got
        });
        let flags = [Flag::PriceCheck, Flag::Hide, Flag::Regex, Flag::Runes, Flag::CraftCheck, Flag::ReadTab, Flag::Hide, Flag::PriceCheck];
        let clients: Vec<_> = flags
            .into_iter()
            .map(|flag| {
                let path = path.clone();
                thread::spawn(move || forward(&path, flag).unwrap())
            })
            .collect();
        for client in clients {
            client.join().unwrap();
        }
        let mut got = server.join().unwrap();
        got.sort_by_key(|f| f.as_str());
        let mut expected = flags.to_vec();
        expected.sort_by_key(|f| f.as_str());
        assert_eq!(got, expected);
    }

    #[test]
    fn unknown_flag_is_rejected_by_the_listener() {
        let path = temp_socket("bad");
        let listener = Listener::bind(&path).unwrap();
        let client = {
            let path = path.clone();
            thread::spawn(move || {
                let mut stream = UnixStream::connect(path).unwrap();
                stream.write_all(b"--bogus\n").unwrap();
            })
        };
        assert!(matches!(listener.accept_one(), Err(IpcError::BadMessage(_))));
        client.join().unwrap();
    }
}
