//! Running a Mutagen command in a pseudo-terminal. Mutagen asks for SSH passwords and host-key confirmation on its
//! terminal (`mutagen sync create`, `resume`, `project start` ...), so those runs get one, and the GUI shows the
//! output and passes the user's answers back in. ConPTY on Windows, a Unix pty elsewhere.

use std::io::{Read, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{anyhow, Result};
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, PtySize};

pub struct PtyJob {
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
}

impl PtyJob {
    /// Types `text` into the program (add "\r" to press Enter).
    pub fn write(&mut self, text: &str) -> Result<()> {
        self.writer.write_all(text.as_bytes())?;
        self.writer.flush()?;
        Ok(())
    }

    pub fn kill(&mut self) -> Result<()> {
        self.killer.kill().map_err(|e| anyhow!("{e}"))
    }
}

/// Starts `exe args` in a pseudo-terminal. `on_data` gets output as it arrives (UTF-8, split on character
/// boundaries); `on_exit` gets the exit code once the program has ended and its output has been delivered.
pub fn spawn(
    exe: &Path,
    args: &[String],
    env: &[(String, String)],
    cwd: Option<&Path>,
    mut on_data: impl FnMut(String) + Send + 'static,
    on_exit: impl FnOnce(Option<u32>) + Send + 'static,
) -> Result<PtyJob> {
    let pair = native_pty_system()
        .openpty(PtySize { rows: 40, cols: 160, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| anyhow!("couldn't open a pseudo-terminal: {e}"))?;
    let mut cmd = CommandBuilder::new(exe);
    cmd.args(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    cmd.env("TERM", "dumb");
    match cwd {
        Some(d) => cmd.cwd(d),
        None => {
            if let Some(h) = dirs::home_dir() {
                cmd.cwd(h)
            }
        }
    }
    let mut child = pair.slave.spawn_command(cmd).map_err(|e| anyhow!("couldn't start {}: {e}", exe.display()))?;
    drop(pair.slave);
    let mut reader = pair.master.try_clone_reader().map_err(|e| anyhow!("{e}"))?;
    let writer = pair.master.take_writer().map_err(|e| anyhow!("{e}"))?;
    let killer = child.clone_killer();
    let master = pair.master;

    let (done_tx, done_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        let mut pending: Vec<u8> = Vec::new();
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    pending.extend_from_slice(&buf[..n]);
                    let valid = match std::str::from_utf8(&pending) {
                        Ok(_) => pending.len(),
                        Err(e) if e.error_len().is_none() => e.valid_up_to(),
                        Err(_) => pending.len(),
                    };
                    if valid > 0 {
                        let chunk: Vec<u8> = pending.drain(..valid).collect();
                        on_data(String::from_utf8_lossy(&chunk).into_owned());
                    }
                }
            }
        }
        if !pending.is_empty() {
            on_data(String::from_utf8_lossy(&pending).into_owned());
        }
        let _ = done_tx.send(());
    });

    std::thread::spawn(move || {
        let code = child.wait().ok().map(|s| s.exit_code());
        // On Unix the reader ends once the program and everything sharing its terminal has closed it; ConPTY needs
        // the master closed. Either way, don't wait forever for a straggler that kept the terminal open.
        if done_rx.recv_timeout(Duration::from_millis(1500)).is_err() {
            drop(master);
            let _ = done_rx.recv_timeout(Duration::from_millis(1500));
        } else {
            drop(master);
        }
        on_exit(code);
    });

    Ok(PtyJob { writer, killer })
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn echoes_input_and_reports_exit() {
        let out = Arc::new(Mutex::new(String::new()));
        let (tx, rx) = mpsc::channel();
        let o = out.clone();
        let mut job = spawn(
            Path::new("/bin/sh"),
            &["-c".into(), "printf 'Password: '; read x; echo got:$x; exit 3".into()],
            &[],
            None,
            move |s| o.lock().unwrap().push_str(&s),
            move |c| tx.send(c).unwrap(),
        )
        .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        job.write("secret\r").unwrap();
        let code = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(code, Some(3));
        assert!(out.lock().unwrap().contains("got:secret"), "{}", out.lock().unwrap());
    }
}
