//! Moon Explorer's own "Open" window for our programs. It is asked over a named pipe (`--pick <pipe>`): a little-endian u32 with
//! the length, then JSON, both ways. Whatever goes wrong, the caller shows Windows' dialog instead.
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Read, Write},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{Arc, atomic::{AtomicBool, Ordering}, mpsc},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{ERROR_PIPE_CONNECTED, GetLastError, HWND, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
    System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE},
    UI::{Input::KeyboardAndMouse::EnableWindow, WindowsAndMessaging::*},
};

/// How long it may take to pick up the question; a cold start takes about a second.
const CONNECT: Duration = Duration::from_secs(15);
const LONGEST: u32 = 16 << 20;

#[derive(Debug, PartialEq, Eq)]
pub enum Picked {
    File(PathBuf),
    Cancelled,
    /// Moon Explorer is missing, did not answer, or the user prefers Windows' window for this program.
    UseWindows,
}

/// Asks for one file to open. `filter`: name and patterns in turn, separated by `|` or NUL. The window `owner` keeps painting but
/// takes no input meanwhile.
pub fn file(owner: HWND, filter: &str) -> Picked {
    // Moon Explorer runs with the user's normal rights and could not open a pipe made by an elevated program
    let Some(exe) = super::exe().filter(|_| !crate::proc::elevated()) else { return Picked::UseWindows };
    let Some((name, pipe)) = listen() else { return Picked::UseWindows };
    let ask = request(owner, filter);
    if !super::open(&exe, &["--pick", &name]) { return Picked::UseWindows; }
    let connected = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let seen = connected.clone();
    std::thread::spawn(move || tx.send(talk(pipe, &exe, &ask, &seen).unwrap_or(Picked::UseWindows)));
    unsafe { EnableWindow(owner, 0) };
    let picked = wait(&rx, || connected.load(Ordering::Acquire), &name);
    unsafe {
        EnableWindow(owner, 1);
        SetForegroundWindow(owner);
    }
    picked
}

/// A pipe nobody else can guess the name of, and the only one with it.
fn listen() -> Option<(String, File)> {
    use std::hash::{BuildHasher, Hasher};
    let part = || std::collections::hash_map::RandomState::new().build_hasher().finish(); // its keys come from the system's random source
    let name = format!(r"\\.\pipe\moon-explorer-pick-{}-{:016x}{:016x}", std::process::id(), part(), part());
    let w: Vec<u16> = name.encode_utf16().chain([0]).collect();
    let h = unsafe { CreateNamedPipeW(w.as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_TYPE_BYTE | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 16, 1 << 16, 0, null()) };
    (h != INVALID_HANDLE_VALUE).then(|| (name, unsafe { OwnedHandle::from_raw_handle(h) }.into()))
}

fn request(owner: HWND, filter: &str) -> Vec<u8> {
    let app = std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).unwrap_or_default();
    let body = json!({
        "mode": "Open", "multi": false, "title": "", "ok_label": "", "folder": null, "file_name": "", "filters": filters(filter), "filter_index": 1,
        "default_ext": "", "overwrite_prompt": false, "owner": owner as isize, "app": app,
    });
    message(&body)
}

fn filters(filter: &str) -> Vec<Value> {
    let parts: Vec<&str> = filter.split(['|', '\0']).collect();
    parts.as_chunks::<2>().0.iter().filter(|[_, spec]| !spec.is_empty()).map(|[name, spec]| json!({ "name": name, "spec": spec })).collect()
}

fn message(body: &Value) -> Vec<u8> {
    let body = body.to_string().into_bytes();
    [&(body.len() as u32).to_le_bytes()[..], &body].concat()
}

/// The other side of the conversation, on a thread of its own.
fn talk(mut pipe: File, exe: &Path, ask: &[u8], connected: &AtomicBool) -> Option<Picked> {
    let h = pipe.as_raw_handle();
    if unsafe { ConnectNamedPipe(h, null_mut()) == 0 && GetLastError() != ERROR_PIPE_CONNECTED } { return None; }
    connected.store(true, Ordering::Release);
    // only Moon Explorer itself may answer
    let mut pid = 0;
    if unsafe { GetNamedPipeClientProcessId(h, &mut pid) } == 0 { return None; }
    let other = std::fs::canonicalize(crate::proc::exe_path(pid)?).ok()?;
    if other != std::fs::canonicalize(exe).ok()? { return None; }
    pipe.write_all(ask).ok()?;
    let mut len = [0; 4];
    pipe.read_exact(&mut len).ok()?;
    let mut body = vec![0; u32::from_le_bytes(len).min(LONGEST) as usize];
    pipe.read_exact(&mut body).ok()?;
    answer(&body)
}

fn answer(body: &[u8]) -> Option<Picked> {
    let v: Value = serde_json::from_slice(body).ok()?;
    if v["windows"].as_bool() == Some(true) { return Some(Picked::UseWindows); }
    if v["ok"].as_bool() != Some(true) { return Some(Picked::Cancelled); }
    Some(Picked::File(PathBuf::from(v["paths"][0].as_str()?)))
}

/// Waits for the answer and keeps this thread's windows alive.
fn wait(rx: &mpsc::Receiver<Picked>, connected: impl Fn() -> bool, name: &str) -> Picked {
    let start = Instant::now();
    loop {
        match rx.try_recv() {
            Ok(p) => return p,
            Err(mpsc::TryRecvError::Disconnected) => return Picked::UseWindows,
            Err(mpsc::TryRecvError::Empty) => {}
        }
        if !connected() && start.elapsed() > CONNECT {
            let _ = std::fs::OpenOptions::new().read(true).write(true).open(name); // lets the thread's wait end
            return Picked::UseWindows;
        }
        unsafe {
            let mut m: MSG = std::mem::zeroed();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                if m.message == WM_QUIT {
                    PostQuitMessage(m.wParam as i32);
                    return Picked::Cancelled;
                }
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            MsgWaitForMultipleObjects(0, null(), 0, 50, QS_ALLINPUT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_ways_to_write_a_filter_are_read() {
        let want = vec![json!({ "name": "Images", "spec": "*.png;*.jpg" })];
        assert_eq!(filters("Images\0*.png;*.jpg"), want);
        assert_eq!(filters("Images|*.png;*.jpg|"), want);
        assert_eq!(filters("*.txt|*.txt|*.*|*.*|").len(), 2);
        assert!(filters("").is_empty());
    }

    #[test]
    fn a_message_carries_its_length() {
        let m = message(&json!({ "a": 1 }));
        assert_eq!((&m[..4], &m[4..]), (&[7, 0, 0, 0][..], &br#"{"a":1}"#[..]));
    }

    #[test]
    fn answers_are_understood() {
        assert_eq!(answer(br#"{"ok":true,"paths":["C:\\a b.png"],"filter_index":1,"windows":false}"#), Some(Picked::File(r"C:\a b.png".into())));
        assert_eq!(answer(br#"{"ok":false,"paths":[],"filter_index":1}"#), Some(Picked::Cancelled));
        assert_eq!(answer(br#"{"ok":false,"paths":[],"filter_index":1,"windows":true}"#), Some(Picked::UseWindows));
        assert_eq!(answer(br#"{"ok":true,"paths":[]}"#), None);
        assert_eq!(answer(b"?"), None);
    }
}
