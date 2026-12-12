use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread::JoinHandle,
};

pub struct Voice {
    sender: Option<Sender<Option<String>>>,
    last: Option<String>,
    thread: Option<JoinHandle<()>>,
}

impl Voice {
    pub fn available() -> bool {
        cfg!(target_os = "windows") || executable().is_some()
    }

    pub fn new() -> Self {
        Self {
            sender: None,
            last: None,
            thread: None,
        }
    }

    pub fn update(&mut self, cue: Option<String>) {
        if self.last == cue {
            return;
        }
        self.last.clone_from(&cue);
        if self.sender.is_none() && cue.is_some() {
            let program = executable();
            if program.is_none() && !cfg!(target_os = "windows") {
                return;
            }
            let (sender, receiver) = mpsc::channel();
            if let Ok(thread) = std::thread::Builder::new()
                .name("spoken-coach".into())
                .spawn(move || worker(program.as_deref(), &receiver))
            {
                self.sender = Some(sender);
                self.thread = Some(thread);
            }
        }
        if let Some(sender) = &self.sender {
            let _ = sender.send(cue);
        }
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        // Closing the sender lets the worker reap its speech process before exit.
        self.sender.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn executable() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let commands = ["powershell.exe"];
    #[cfg(target_os = "windows")]
    if let Some(program) = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .map(|root| root.join("System32/WindowsPowerShell/v1.0/powershell.exe"))
        .filter(|program| program.is_file())
    {
        return Some(program);
    }
    #[cfg(target_os = "macos")]
    let commands = ["/usr/bin/say"];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let commands = ["espeak-ng", "espeak"];

    let path = std::env::var_os("PATH").unwrap_or_default();
    commands.into_iter().find_map(|name| {
        let candidate = Path::new(name);
        if candidate.is_absolute() {
            return candidate.is_file().then(|| candidate.to_path_buf());
        }
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    })
}

fn worker(program: Option<&Path>, receiver: &Receiver<Option<String>>) {
    let mut child = None;
    loop {
        let next = if cfg!(target_os = "windows") || child.is_none() {
            receiver.recv().ok()
        } else {
            match receiver.recv_timeout(std::time::Duration::from_millis(100)) {
                Ok(cue) => Some(cue),
                Err(mpsc::RecvTimeoutError::Disconnected) => None,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if child.as_mut().is_some_and(|process: &mut Child| {
                        process.try_wait().ok().flatten().is_some()
                    }) {
                        child = None;
                    }
                    continue;
                }
            }
        };
        let Some(mut cue) = next else { break };
        // Catch-up frames can produce several cues. Only the current one matters.
        while let Ok(newer) = receiver.try_recv() {
            cue = newer;
        }
        #[cfg(target_os = "windows")]
        {
            crate::embedded_voice::stop();
            if let Some(bytes) = cue.as_deref().and_then(crate::embedded_voice::clip) {
                if let Some(program) = program {
                    let _ = speak(program, &mut child, None);
                }
                if crate::embedded_voice::play(bytes) {
                    continue;
                }
            }
        }
        if let Some(program) = program {
            let _ = speak(program, &mut child, cue.as_deref());
        }
    }
    #[cfg(target_os = "windows")]
    crate::embedded_voice::stop();
    stop(&mut child);
}

fn stop(child: &mut Option<Child>) {
    if let Some(mut running) = child.take() {
        let _ = running.kill();
        let _ = running.wait();
    }
}

#[cfg(not(target_os = "windows"))]
fn speak(program: &Path, child: &mut Option<Child>, cue: Option<&str>) -> io::Result<()> {
    stop(child);
    if let Some(cue) = cue {
        let mut command = Command::new(program);
        if !cfg!(target_os = "macos") {
            command.arg("--stdin");
        }
        let mut running = command
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        let result = running
            .stdin
            .take()
            .expect("speech stdin piped")
            .write_all(cue.as_bytes());
        *child = Some(running);
        result?;
    }
    Ok(())
}

#[cfg(target_os = "windows")]
fn speak(program: &Path, child: &mut Option<Child>, cue: Option<&str>) -> io::Result<()> {
    use std::os::windows::process::CommandExt;
    if let Some(process) = child.as_mut()
        && process.try_wait()?.is_some()
    {
        *child = None;
    }
    if child.is_none() && cue.is_some() {
        // Keep one synthesizer warm so PowerShell startup never precedes each cue.
        // Cue text travels over stdin as data and never becomes part of the script.
        let script = r#"
[Console]::InputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Speech
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
try {
    while ($null -ne ($line = [Console]::ReadLine())) {
        $voice.SpeakAsyncCancelAll()
        if ($line.Length -gt 0) { $null = $voice.SpeakAsync($line) }
    }
} finally {
    $voice.Dispose()
}
"#;
        *child = Some(
            Command::new(program)
                .args(["-NoProfile", "-NonInteractive", "-Command", script])
                .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?,
        );
    }
    if let Some(process) = child {
        let stdin = process.stdin.as_mut().expect("speech stdin piped");
        let line = cue.unwrap_or_default().replace(['\r', '\n'], " ");
        writeln!(stdin, "{line}")?;
        stdin.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_cues_are_not_queued_and_pause_cancels() {
        let (sender, receiver) = mpsc::channel();
        let mut voice = Voice {
            sender: Some(sender),
            last: None,
            thread: None,
        };
        voice.update(Some("Slip left".into()));
        voice.update(Some("Slip left".into()));
        voice.update(None);
        voice.update(None);
        assert_eq!(
            receiver.try_iter().collect::<Vec<_>>(),
            vec![Some("Slip left".into()), None]
        );
    }
}
