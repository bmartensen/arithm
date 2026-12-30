//! Hands an expression from the command line to a running Arithm window.
//!
//! Every window listens on a named pipe that only the same Windows user in the same session can
//! open. A request is a little-endian `u32` length and the UTF-8 expression; one byte answers it
//! as soon as the window has taken the expression over.

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// Longest expression in bytes that the command line and the window accept.
pub const MAX_EXPRESSION_BYTES: usize = 64 * 1024;

const ACCEPTED: u8 = 1;
const RETRY_INTERVAL: Duration = Duration::from_millis(20);

/// An expression waiting for the window. Dropping it unanswered reports a failure to the sender.
pub struct ShowRequest {
    pub expression: String,
    done: Sender<()>,
}

impl ShowRequest {
    /// Tell the waiting command that the window has taken the expression over.
    pub fn accept(self) {
        let _ = self.done.send(());
    }
}

/// Listen for expressions until the process ends. `on_request` runs after each request is queued.
pub fn listen(on_request: impl Fn() + Send + Sync + 'static) -> Receiver<ShowRequest> {
    let (sender, receiver) = mpsc::channel();
    if let Some(name) = pipe_name() {
        listen_on(name, sender, on_request);
    }
    receiver
}

/// Show an expression in an open window, or start `app` first when there is none.
/// Returns once the window has taken it over, or fails when `timeout` has passed.
pub fn show(app: &Path, expression: &str, timeout: Duration) -> io::Result<()> {
    let name = pipe_name().ok_or_else(|| io::Error::other("no pipe name"))?;
    let expression = expression.to_owned();
    let app = app.to_owned();
    let deadline = Instant::now() + timeout;
    let (sender, receiver) = mpsc::channel();
    // Pipe calls block, so they run on a thread that ends with the process after a timeout.
    std::thread::spawn(move || {
        let _ = sender.send(show_until(&name, &app, &expression, deadline));
    });
    receiver
        .recv_timeout(timeout)
        .unwrap_or_else(|_| Err(io::ErrorKind::TimedOut.into()))
}

fn show_until(name: &str, app: &Path, expression: &str, deadline: Instant) -> io::Result<()> {
    // One command at a time, so that two at once do not both start a window.
    let _turn = platform::ShowLock::acquire(deadline)?;
    let mut child: Option<std::process::Child> = None;
    loop {
        match send(name, expression) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::PermissionDenied => return Err(err),
            // No window yet, all pipes busy, or a window that is just closing.
            Err(_) => {}
        }
        if let Some(process) = &mut child {
            if process.try_wait()?.is_some() {
                return Err(io::Error::other("Arithm ended before it was ready"));
            }
        } else if !platform::pipe_exists(name) {
            child = Some(start_app(app)?);
        }
        if Instant::now() >= deadline {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(RETRY_INTERVAL);
    }
}

fn read_request(stream: &mut impl Read) -> io::Result<String> {
    let mut length = [0; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_EXPRESSION_BYTES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes)?;
    String::from_utf8(bytes).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn write_request(stream: &mut impl Write, expression: &str) -> io::Result<()> {
    let length = u32::try_from(expression.len())
        .ok()
        .filter(|&length| length as usize <= MAX_EXPRESSION_BYTES)
        .ok_or(io::ErrorKind::InvalidInput)?;
    let mut message = length.to_le_bytes().to_vec();
    message.extend_from_slice(expression.as_bytes());
    stream.write_all(&message)
}

/// Answer one connected command.
fn serve(
    mut stream: impl Read + Write,
    requests: &Sender<ShowRequest>,
    on_request: &(impl Fn() + ?Sized),
) -> io::Result<()> {
    let expression = read_request(&mut stream)?;
    let (done, accepted) = mpsc::channel();
    requests
        .send(ShowRequest { expression, done })
        .map_err(|_| io::ErrorKind::BrokenPipe)?;
    on_request();
    accepted.recv().map_err(|_| io::ErrorKind::BrokenPipe)?;
    stream.write_all(&[ACCEPTED])
}

pub use platform::{bring_to_front, start_app};
use platform::{listen_on, pipe_name, send};

mod platform {
    use std::ffi::c_void;
    use std::fs::{File, OpenOptions};
    use std::io::{self, Read};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::{Child, Command, Stdio};
    use std::sync::Arc;
    use std::sync::mpsc::Sender;
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{
        ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE, LocalFree,
        WAIT_ABANDONED, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER,
        TokenUser,
    };
    use windows_sys::Win32::Storage::FileSystem::{PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION};
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
        WaitNamedPipeW,
    };
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcess, GetCurrentProcessId, OpenProcessToken, ReleaseMutex,
        WaitForSingleObject,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, GetForegroundWindow, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic,
        SW_RESTORE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow, SetWindowPos,
        ShowWindow,
    };

    use super::{ACCEPTED, ShowRequest, serve, write_request};

    const PIPE_BUFFER: u32 = 4096;
    const ERROR_FILE_NOT_FOUND: u32 = 2;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn owned(handle: HANDLE) -> io::Result<OwnedHandle> {
        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle is valid and nothing else owns it.
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    /// Security identifier of the current user as text.
    fn user_sid() -> io::Result<String> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
                return Err(io::Error::last_os_error());
            }
            let token = owned(token)?;
            // TOKEN_USER is followed by the identifier itself, 68 bytes at most.
            let mut buffer = [0_u64; 32];
            let mut length = 0;
            if GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                buffer.as_mut_ptr().cast(),
                size_of_val(&buffer) as u32,
                &mut length,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
            let user = &*buffer.as_ptr().cast::<TOKEN_USER>();
            let mut text = std::ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut text) == 0 {
                return Err(io::Error::last_os_error());
            }
            let length = (0..).take_while(|&i| *text.add(i) != 0).count();
            let sid = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
            LocalFree(text.cast());
            Ok(sid)
        }
    }

    /// Name that belongs to this user and session, so that a window opens where it was asked for.
    fn scoped_name() -> io::Result<String> {
        let mut session = 0;
        if unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(format!("Arithm-1-{session}-{}", user_sid()?))
    }

    pub fn pipe_name() -> Option<String> {
        Some(format!(r"\\.\pipe\{}", scoped_name().ok()?))
    }

    /// Access rights that admit only the current user.
    struct UserOnly(PSECURITY_DESCRIPTOR);

    // SAFETY: the descriptor is plain memory that is only read after its creation.
    unsafe impl Send for UserOnly {}

    impl UserOnly {
        fn new() -> io::Result<Self> {
            let sddl = wide(&format!("D:P(A;;GA;;;{})", user_sid()?));
            let mut descriptor = std::ptr::null_mut();
            let converted = unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    SDDL_REVISION_1,
                    &mut descriptor,
                    std::ptr::null_mut(),
                )
            };
            if converted == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self(descriptor))
        }

        fn attributes(&self) -> SECURITY_ATTRIBUTES {
            SECURITY_ATTRIBUTES {
                nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: self.0,
                bInheritHandle: 0,
            }
        }
    }

    impl Drop for UserOnly {
        fn drop(&mut self) {
            unsafe { LocalFree(self.0) };
        }
    }

    fn create_pipe(name: &[u16], access: &UserOnly) -> io::Result<OwnedHandle> {
        let attributes = access.attributes();
        owned(unsafe {
            CreateNamedPipeW(
                name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                &attributes,
            )
        })
    }

    pub fn listen_on(
        name: String,
        requests: Sender<ShowRequest>,
        on_request: impl Fn() + Send + Sync + 'static,
    ) {
        let on_request: Arc<dyn Fn() + Send + Sync> = Arc::new(on_request);
        std::thread::spawn(move || {
            let name = wide(&name);
            let Ok(access) = UserOnly::new() else { return };
            let Ok(mut pipe) = create_pipe(&name, &access) else {
                return;
            };
            loop {
                let connected =
                    unsafe { ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) } != 0
                        || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                // The next pipe exists before this one is answered, so the name never disappears.
                let Ok(next) = create_pipe(&name, &access) else {
                    return;
                };
                let current = File::from(std::mem::replace(&mut pipe, next));
                if connected {
                    let requests = requests.clone();
                    let on_request = Arc::clone(&on_request);
                    // A thread of its own, so that a stalled sender does not block others.
                    std::thread::spawn(move || {
                        // Without an answer the pipe closes at once, which tells the sender.
                        let _ = serve(&current, &requests, &*on_request);
                    });
                }
            }
        });
    }

    pub fn pipe_exists(name: &str) -> bool {
        let name = wide(name);
        unsafe { WaitNamedPipeW(name.as_ptr(), 1) != 0 || GetLastError() != ERROR_FILE_NOT_FOUND }
    }

    pub fn send(name: &str, expression: &str) -> io::Result<()> {
        let mut pipe = OpenOptions::new()
            .read(true)
            .write(true)
            .security_qos_flags(SECURITY_IDENTIFICATION)
            .open(name)?;
        let mut window_process = 0;
        unsafe {
            if GetNamedPipeServerProcessId(pipe.as_raw_handle(), &mut window_process) != 0 {
                AllowSetForegroundWindow(window_process);
            }
        }
        write_request(&mut pipe, expression)?;
        let mut answer = [0];
        pipe.read_exact(&mut answer)?;
        if answer[0] == ACCEPTED {
            Ok(())
        } else {
            Err(io::ErrorKind::InvalidData.into())
        }
    }

    /// Start the window program without waiting for it.
    pub fn start_app(app: &Path) -> io::Result<Child> {
        // Without inherited handles: otherwise a caller that reads our output through a pipe
        // would wait until the window is closed.
        let child = Command::new(app)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .inherit_handles(false)
            .spawn()?;
        unsafe { AllowSetForegroundWindow(child.id()) };
        Ok(child)
    }

    /// Held while one command looks for a window or starts it.
    pub struct ShowLock(OwnedHandle);

    impl ShowLock {
        pub fn acquire(deadline: Instant) -> io::Result<Self> {
            let name = wide(&format!(r"Local\{}", scoped_name()?));
            let mutex = owned(unsafe { CreateMutexW(std::ptr::null(), 0, name.as_ptr()) })?;
            let remaining = deadline
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1))
                .as_millis() as u32;
            match unsafe { WaitForSingleObject(mutex.as_raw_handle(), remaining) } {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Self(mutex)),
                _ => Err(io::ErrorKind::TimedOut.into()),
            }
        }
    }

    impl Drop for ShowLock {
        fn drop(&mut self) {
            unsafe { ReleaseMutex(self.0.as_raw_handle()) };
        }
    }

    /// Restore the window if it is minimized and put it above all others.
    pub fn bring_to_front(hwnd: isize) {
        let hwnd = hwnd as *mut c_void;
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
            if GetForegroundWindow() != hwnd {
                // Windows keeps the keyboard focus where it is when the caller runs in the
                // background. The window then still comes to the top, without the focus.
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
                SetWindowPos(hwnd, HWND_NOTOPMOST, 0, 0, 0, 0, flags);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_pipe(name: &str) -> String {
        format!(r"\\.\pipe\Arithm-test-{}-{name}", std::process::id())
    }

    #[test]
    fn expressions_arrive_unchanged_and_in_order() {
        let name = test_pipe("order");
        let (sender, requests) = mpsc::channel();
        listen_on(name.clone(), sender, || {});
        let window = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for request in requests.iter().take(3) {
                seen.push(request.expression.clone());
                request.accept();
            }
            seen
        });
        while !platform::pipe_exists(&name) {
            std::thread::sleep(RETRY_INTERVAL);
        }
        let long = "1+".repeat(MAX_EXPRESSION_BYTES / 2);
        for expression in ["π × 2; \"x\"^2", "-1", &long] {
            send(&name, expression).expect("window accepts");
        }
        assert_eq!(window.join().unwrap(), ["π × 2; \"x\"^2", "-1", &long]);
        assert!(send(&name, &"1".repeat(MAX_EXPRESSION_BYTES + 1)).is_err());
    }

    #[test]
    fn sender_learns_that_a_window_closed_or_does_not_exist() {
        let name = test_pipe("closed");
        assert!(!platform::pipe_exists(&name));
        assert!(send(&name, "1").is_err());

        let (sender, requests) = mpsc::channel();
        listen_on(name.clone(), sender, || {});
        while !platform::pipe_exists(&name) {
            std::thread::sleep(RETRY_INTERVAL);
        }
        drop(requests);
        assert!(send(&name, "1").is_err());
    }
}
