//! Pseudo-terminal handling for macOS and Linux.

use std::ffi::OsString;
use std::fs::File;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

pub struct Pty {
    master: OwnedFd,
    pid: i32,
    /// Set (under the lock) just before the child is reaped: after that its
    /// pid may belong to another process and must not be signalled.
    reaped: Arc<Mutex<bool>>,
}

fn winsize(cols: u16, rows: u16, pw: u16, ph: u16) -> libc::winsize {
    libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: pw, ws_ypixel: ph }
}

/// The user's login shell: `$SHELL`, then the password database, then /bin/sh.
pub fn default_shell() -> String {
    if let Ok(s) = std::env::var("SHELL") {
        if !s.is_empty() {
            return s;
        }
    }
    unsafe {
        let pw = libc::getpwuid(libc::getuid());
        if !pw.is_null() && !(*pw).pw_shell.is_null() {
            if let Ok(s) = std::ffi::CStr::from_ptr((*pw).pw_shell).to_str() {
                if !s.is_empty() {
                    return s.to_string();
                }
            }
        }
    }
    "/bin/sh".to_string()
}

impl Pty {
    /// Spawn `program` (a login shell when `args` is empty) on a new pty.
    /// Returns the pty and the child handle (to be reaped by the reader).
    pub fn spawn(program: &str, args: &[String], cwd: Option<&Path>, cols: u16, rows: u16, pw: u16, ph: u16) -> io::Result<(Pty, Child)> {
        let mut master: libc::c_int = -1;
        let mut slave: libc::c_int = -1;
        let mut ws = winsize(cols, rows, pw, ph);
        let rc = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &mut ws) };
        if rc != 0 {
            return Err(io::Error::last_os_error());
        }
        let master = unsafe { OwnedFd::from_raw_fd(master) };
        let slave = unsafe { OwnedFd::from_raw_fd(slave) };
        unsafe {
            libc::fcntl(master.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
            libc::fcntl(slave.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC);
        }

        let mut cmd = Command::new(program);
        if args.is_empty() {
            // Login shell: argv[0] starts with '-'.
            let base = Path::new(program).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "sh".into());
            cmd.arg0(OsString::from(format!("-{}", base)));
        } else {
            cmd.args(args);
        }
        cmd.stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        cmd.env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env("TERM_PROGRAM", "Lumora")
            .env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"))
            .env_remove("TERMINFO")
            .env_remove("LINES")
            .env_remove("COLUMNS");
        if std::env::var_os("LANG").is_none() && std::env::var_os("LC_ALL").is_none() {
            cmd.env("LANG", "en_US.UTF-8");
        }
        let dir = cwd.map(Path::to_path_buf).filter(|p| p.is_dir()).or_else(dirs::home_dir);
        if let Some(d) = dir {
            cmd.current_dir(d);
        }
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(io::Error::last_os_error());
                }
                if libc::ioctl(0, libc::TIOCSCTTY as _, 0) < 0 {
                    return Err(io::Error::last_os_error());
                }
                // Restore default signal dispositions.
                for s in [libc::SIGCHLD, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT, libc::SIGTERM, libc::SIGALRM, libc::SIGPIPE] {
                    libc::signal(s, libc::SIG_DFL);
                }
                Ok(())
            });
        }
        let child = cmd.spawn()?;
        let pid = child.id() as i32;
        Ok((Pty { master, pid, reaped: Arc::new(Mutex::new(false)) }, child))
    }

    /// Reap the child: call from the thread that owns it.
    pub fn reaper(&self) -> impl FnOnce(Child) + Send + 'static {
        let reaped = self.reaped.clone();
        move |mut child| {
            *reaped.lock().unwrap() = true;
            let _ = child.wait();
        }
    }

    pub fn reader(&self) -> io::Result<File> {
        Ok(File::from(self.master.try_clone()?))
    }

    pub fn writer(&self) -> io::Result<File> {
        Ok(File::from(self.master.try_clone()?))
    }

    pub fn resize(&self, cols: u16, rows: u16, pw: u16, ph: u16) {
        let ws = winsize(cols, rows, pw, ph);
        unsafe {
            libc::ioctl(self.master.as_raw_fd(), libc::TIOCSWINSZ as _, &ws);
        }
    }

    /// Current working directory of the shell, used for new tabs and splits.
    pub fn cwd(&self) -> Option<PathBuf> {
        #[cfg(target_os = "linux")]
        {
            std::fs::read_link(format!("/proc/{}/cwd", self.pid)).ok()
        }
        #[cfg(target_os = "macos")]
        unsafe {
            let mut info: libc::proc_vnodepathinfo = std::mem::zeroed();
            let size = std::mem::size_of::<libc::proc_vnodepathinfo>() as libc::c_int;
            let n = libc::proc_pidinfo(self.pid, libc::PROC_PIDVNODEPATHINFO, 0, &mut info as *mut _ as *mut libc::c_void, size);
            if n != size {
                return None;
            }
            let p = info.pvi_cdir.vip_path.as_ptr() as *const libc::c_char;
            let s = std::ffi::CStr::from_ptr(p).to_str().ok()?;
            if s.is_empty() {
                None
            } else {
                Some(PathBuf::from(s))
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            None
        }
    }
}

impl Drop for Pty {
    fn drop(&mut self) {
        let reaped = self.reaped.lock().unwrap();
        if !*reaped {
            unsafe {
                libc::kill(self.pid, libc::SIGHUP);
            }
        }
    }
}
