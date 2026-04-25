use super::{AudioRecorder, AudioRecordingRequest};
use crate::audio::ensure_output_parent;
use std::env;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;

const STARTUP_GRACE_MS: u64 = 250;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnedRecording {
    pub pid: u32,
    pub backend: String,
    pub dry_run: bool,
}

#[derive(Debug, Default, Clone)]
pub struct ExternalRecorder;

impl ExternalRecorder {
    pub fn backend_name(&self) -> Option<&'static str> {
        super::recorder_backend_name()
    }

    pub fn start_recording(&self, output_path: &Path) -> Result<SpawnedRecording, String> {
        ensure_output_parent(output_path)?;

        if env::var("USTAMI_DRY_RUN").ok().as_deref() == Some("1") {
            crate::config::write_private_file(output_path, b"RIFFDRYRUN")?;
            if env::var("USTAMI_DRY_RUN_START_FAIL").ok().as_deref() == Some("1") {
                return Err("dry-run recorder startup failure".to_string());
            }
            return Ok(SpawnedRecording {
                pid: 0,
                backend: "dry-run".to_string(),
                dry_run: true,
            });
        }

        let backend = self
            .backend_name()
            .ok_or_else(|| "no recorder backend found".to_string())?;

        if backend == "parec" {
            let child = spawn_parec(output_path)?;
            return Ok(SpawnedRecording {
                pid: child.id(),
                backend: backend.to_string(),
                dry_run: false,
            });
        }

        let (command, args) = toggle_recorder_command(backend, output_path)?;
        let child = spawn_background_recording(command, &args, backend)?;
        crate::config::set_private_file_permissions(output_path)?;
        Ok(SpawnedRecording {
            pid: child.id(),
            backend: backend.to_string(),
            dry_run: false,
        })
    }
}

impl AudioRecorder for ExternalRecorder {
    fn record(&self, request: &AudioRecordingRequest) -> Result<(), String> {
        if request.seconds == 0 {
            return Err("recording seconds must be greater than zero".to_string());
        }

        let output_path = Path::new(&request.output_path);
        ensure_output_parent(output_path)?;

        if env::var("USTAMI_DRY_RUN").ok().as_deref() == Some("1") {
            crate::config::write_private_file(output_path, b"RIFFDRYRUN")?;
            if env::var("USTAMI_DRY_RUN_RECORDER_FAIL").ok().as_deref() == Some("1") {
                return Err("dry-run recorder failure".to_string());
            }
            return Ok(());
        }

        let backend = self
            .backend_name()
            .ok_or_else(|| "no recorder backend found".to_string())?;

        if backend == "parec" {
            return record_with_parec(request.seconds, output_path);
        }

        let (command, args) = recorder_command(backend, request.seconds, output_path)?;
        let output = Command::new(command)
            .args(&args)
            .output()
            .map_err(|err| format!("spawn {command}: {err}"))?;
        if output.status.success() {
            crate::config::set_private_file_permissions(output_path)?;
            Ok(())
        } else {
            Err(format_command_failure(
                command,
                backend,
                output.status,
                &output.stderr,
            ))
        }
    }
}

pub fn recorder_command(
    command: &str,
    seconds: u32,
    output_path: &Path,
) -> Result<(&'static str, Vec<String>), String> {
    let output = output_path.to_string_lossy().to_string();
    let seconds = seconds.to_string();

    match command {
        "pw-record" => Ok(("pw-record", vec!["--duration".to_string(), seconds, output])),
        "arecord" => Ok((
            "arecord",
            vec![
                "-d".to_string(),
                seconds,
                "-f".to_string(),
                "S16_LE".to_string(),
                output,
            ],
        )),
        "sox" => Ok((
            "sox",
            vec![
                "-d".to_string(),
                output,
                "trim".to_string(),
                "0".to_string(),
                seconds,
            ],
        )),
        "ffmpeg" => {
            #[cfg(target_os = "macos")]
            {
                Ok((
                    "ffmpeg",
                    vec![
                        "-v".to_string(),
                        "error".to_string(),
                        "-y".to_string(),
                        "-f".to_string(),
                        "avfoundation".to_string(),
                        "-i".to_string(),
                        ":0".to_string(),
                        "-t".to_string(),
                        seconds,
                        output,
                    ],
                ))
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok((
                    "ffmpeg",
                    vec![
                        "-v".to_string(),
                        "error".to_string(),
                        "-y".to_string(),
                        "-f".to_string(),
                        "pulse".to_string(),
                        "-i".to_string(),
                        "default".to_string(),
                        "-t".to_string(),
                        seconds,
                        output,
                    ],
                ))
            }
        }
        "afrecord" => Ok(("afrecord", vec!["-d".to_string(), seconds, output])),
        other => Err(format!("unsupported recorder backend `{other}`")),
    }
}

pub fn toggle_recorder_command(
    command: &str,
    output_path: &Path,
) -> Result<(&'static str, Vec<String>), String> {
    let output = output_path.to_string_lossy().to_string();

    match command {
        "pw-record" => Ok(("pw-record", vec![output])),
        "arecord" => Ok((
            "arecord",
            vec!["-f".to_string(), "S16_LE".to_string(), output],
        )),
        "sox" => Ok(("sox", vec!["-d".to_string(), output])),
        "ffmpeg" => {
            #[cfg(target_os = "macos")]
            {
                Ok((
                    "ffmpeg",
                    vec![
                        "-v".to_string(),
                        "error".to_string(),
                        "-y".to_string(),
                        "-f".to_string(),
                        "avfoundation".to_string(),
                        "-i".to_string(),
                        ":0".to_string(),
                        output,
                    ],
                ))
            }
            #[cfg(not(target_os = "macos"))]
            {
                Ok((
                    "ffmpeg",
                    vec![
                        "-v".to_string(),
                        "error".to_string(),
                        "-y".to_string(),
                        "-f".to_string(),
                        "pulse".to_string(),
                        "-i".to_string(),
                        "default".to_string(),
                        output,
                    ],
                ))
            }
        }
        "afrecord" => Ok(("afrecord", vec![output])),
        other => Err(format!("unsupported toggle recorder backend `{other}`")),
    }
}

pub fn command_exists(command: &str) -> bool {
    Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {command} >/dev/null 2>&1"))
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

pub fn recorder_backend_available(command: &str) -> bool {
    match command {
        "parec" => command_exists("parec") && command_exists("timeout"),
        other => command_exists(other),
    }
}

fn record_with_parec(seconds: u32, output_path: &Path) -> Result<(), String> {
    let file = crate::config::create_private_file(output_path)?;
    let status = Command::new("timeout")
        .arg(seconds.to_string())
        .arg("parec")
        .arg("--file-format=wav")
        .stdout(Stdio::from(file))
        .status()
        .map_err(|err| format!("spawn timeout for parec: {err}"))?;
    if status.success() || status.code() == Some(124) {
        Ok(())
    } else {
        Err(format!(
            "timeout exited with {status} while recording with parec"
        ))
    }
}

fn spawn_parec(output_path: &Path) -> Result<std::process::Child, String> {
    let file = crate::config::create_private_file(output_path)?;
    Command::new("parec")
        .arg("--file-format=wav")
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| format!("spawn parec: {err}"))
}

fn spawn_background_recording(
    command: &'static str,
    args: &[String],
    backend: &str,
) -> Result<std::process::Child, String> {
    let mut child = Command::new(command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args(args)
        .spawn()
        .map_err(|err| format!("spawn {command}: {err}"))?;

    thread::sleep(Duration::from_millis(STARTUP_GRACE_MS));
    if let Some(status) = child
        .try_wait()
        .map_err(|err| format!("check {command} startup: {err}"))?
    {
        return Err(format_startup_failure(command, backend, status));
    }

    Ok(child)
}

fn format_command_failure(
    command: &str,
    _backend: &str,
    status: std::process::ExitStatus,
    stderr: &[u8],
) -> String {
    let stderr = String::from_utf8_lossy(stderr).trim().to_string();
    let detail = if stderr.is_empty() {
        format!("{command} exited with {status}")
    } else {
        format!("{command} exited with {status}: {stderr}")
    };

    #[cfg(target_os = "macos")]
    {
        if matches!(_backend, "ffmpeg" | "sox" | "afrecord") {
            return format!(
                "{detail}. On macOS, check Microphone permission for your terminal or shortcut host and verify the selected input device."
            );
        }
    }

    detail
}

fn format_startup_failure(
    command: &str,
    _backend: &str,
    status: std::process::ExitStatus,
) -> String {
    let detail = format!("{command} exited with {status} shortly after startup");

    #[cfg(target_os = "macos")]
    {
        if matches!(_backend, "ffmpeg" | "sox" | "afrecord") {
            return format!(
                "{detail}. On macOS, check Microphone permission for your terminal or shortcut host and verify the selected input device."
            );
        }
    }

    detail
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_ffmpeg_command() {
        let (_, args) = recorder_command("ffmpeg", 5, Path::new("/tmp/out.wav")).expect("command");
        assert!(args.iter().any(|arg| arg == "-t"), "{args:?}");
        assert!(args.iter().any(|arg| arg == "/tmp/out.wav"), "{args:?}");
    }

    #[test]
    fn builds_toggle_ffmpeg_command_without_duration() {
        let (_, args) =
            toggle_recorder_command("ffmpeg", Path::new("/tmp/out.wav")).expect("command");
        assert!(!args.iter().any(|arg| arg == "-t"), "{args:?}");
        assert!(args.iter().any(|arg| arg == "/tmp/out.wav"), "{args:?}");
    }

    #[test]
    fn prefers_parec_only_when_timeout_exists() {
        let available = recorder_backend_available("parec");
        if command_exists("parec") {
            assert_eq!(available, command_exists("timeout"));
        } else {
            assert!(!available);
        }
    }

    #[test]
    fn rejects_unknown_backend() {
        let err =
            recorder_command("unknown", 5, Path::new("/tmp/out.wav")).expect_err("unsupported");
        assert!(err.contains("unsupported"), "{err}");
    }
}
