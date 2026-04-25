use crate::asr::AsrBackend;
use crate::audio::AudioRecorder;
use crate::clipboard;
use crate::config;
use crate::doctor;
use crate::eval;
use crate::logstore;
use crate::notify;
use crate::paste;
use crate::pipeline;
use crate::polish;
use crate::profiles;
use crate::toggle;
use std::collections::VecDeque;
use std::env;
use std::path::Path;

struct CommandDefaults {
    profile: String,
    copy: bool,
    polish_backend: String,
}

#[derive(Clone)]
struct AudioCommandOptions {
    profile: String,
    polish_backend: String,
    copy: bool,
    paste_after_copy: bool,
    allow_multiline_paste: bool,
}

struct SessionSideEffects {
    completion_outcome: notify::CompletionOutcome,
}

pub fn run_from_env() -> Result<(), String> {
    run(env::args().skip(1).collect())
}

pub fn run(args: Vec<String>) -> Result<(), String> {
    let mut args: VecDeque<String> = args.into();
    let Some(command) = args.pop_front() else {
        print_help();
        return Ok(());
    };

    match command.as_str() {
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "polish" => command_polish(args),
        "run" => command_run(args),
        "once" => command_once(args),
        "toggle" => command_toggle(args),
        "repolish" => command_repolish(args),
        "history" => command_history(args),
        "show" => command_show(args),
        "doctor" => command_doctor(args),
        "eval" => command_eval(args),
        other => Err(format!("unknown command `{other}`. Run `ustami help`.")),
    }
}

fn command_polish(mut args: VecDeque<String>) -> Result<(), String> {
    let runtime = config::runtime_config()?;
    let defaults = command_defaults()?;
    let mut profile = defaults.profile;
    let mut polish_backend = defaults.polish_backend;
    let mut text: Option<String> = None;

    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--profile" => profile = next_value(&mut args, "--profile")?,
            "--polish-backend" => polish_backend = next_value(&mut args, "--polish-backend")?,
            "--text" => text = Some(next_value(&mut args, "--text")?),
            "--help" | "-h" => {
                println!(
                    "usage: ustami polish --text <text> [--profile coding] [--polish-backend <rules|openai>]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown polish argument `{other}`")),
        }
    }

    let text = text.ok_or_else(|| "missing --text".to_string())?;
    validate_profile(&profile)?;
    validate_polish_backend(&polish_backend)?;
    let result =
        polish::polish_text_with_backend(&text, &profile, &runtime, Some(&polish_backend))?;
    println!("{}", result.final_text);
    Ok(())
}

fn command_run(mut args: VecDeque<String>) -> Result<(), String> {
    let runtime = config::runtime_config()?;
    let defaults = command_defaults()?;
    let mut profile = defaults.profile;
    let mut polish_backend = defaults.polish_backend;
    let mut text: Option<String> = None;
    let mut copy = defaults.copy;
    let mut paste_after_copy = false;
    let mut allow_multiline_paste = false;

    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--profile" => profile = next_value(&mut args, "--profile")?,
            "--polish-backend" => polish_backend = next_value(&mut args, "--polish-backend")?,
            "--text" => text = Some(next_value(&mut args, "--text")?),
            "--copy" => copy = true,
            "--no-copy" => {
                copy = false;
                paste_after_copy = false;
            }
            "--paste" => {
                copy = true;
                paste_after_copy = true;
            }
            "--allow-multiline-paste" => allow_multiline_paste = true,
            "--help" | "-h" => {
                println!(
                    "usage: ustami run --text <text> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste]"
                );
                return Ok(());
            }
            other => return Err(format!("unknown run argument `{other}`")),
        }
    }

    let text = text.ok_or_else(|| "missing --text".to_string())?;
    validate_profile(&profile)?;
    validate_polish_backend(&polish_backend)?;
    let polish_result =
        polish::polish_text_with_backend(&text, &profile, &runtime, Some(&polish_backend))?;
    let mut record = pipeline::record_from_final_text(
        &text,
        &polish_result.final_text,
        &profile,
        "fake-text",
        &polish_result.backend_name,
    );
    let _ = apply_copy_and_paste(&mut record, copy, paste_after_copy, allow_multiline_paste);

    let path = logstore::append(&record)?;
    println!("id: {}", record.id);
    println!("log: {}", path.display());
    println!("{}", record.final_text);
    if !record.errors.is_empty() {
        eprintln!("warnings: {}", record.errors.join("; "));
    }
    Ok(())
}

fn command_once(mut args: VecDeque<String>) -> Result<(), String> {
    let runtime = config::runtime_config()?;
    let mut options = audio_command_defaults(&runtime);
    let mut seconds: Option<u32> = None;

    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--seconds" => {
                let raw = next_value(&mut args, "--seconds")?;
                seconds = Some(
                    raw.parse::<u32>()
                        .map_err(|_| format!("invalid --seconds `{raw}`"))?,
                );
            }
            "--help" | "-h" => {
                print_audio_usage("once");
                return Ok(());
            }
            _ => apply_audio_arg(&mut options, &arg, &mut args, "once")?,
        }
    }

    let seconds = seconds.ok_or_else(|| "missing --seconds".to_string())?;
    if seconds == 0 {
        return Err("invalid --seconds `0`".to_string());
    }
    validate_profile(&options.profile)?;
    validate_polish_backend(&options.polish_backend)?;

    let recorder = crate::audio::external::ExternalRecorder;
    if env::var("USTAMI_DRY_RUN").ok().as_deref() != Some("1") {
        recorder
            .backend_name()
            .ok_or_else(|| "no recorder backend found".to_string())?;
    }
    let asr = select_asr_backend(&runtime)?;
    let audio_path = config::recording_path();
    let request = crate::audio::AudioRecordingRequest {
        seconds,
        output_path: audio_path.to_string_lossy().to_string(),
    };

    if let Err(err) = recorder.record(&request) {
        cleanup_recording(&audio_path);
        notify_best_effort(notify::NotificationEvent::RecordingFailed);
        return write_failure_record(&options.profile, asr.backend_name(), err);
    }
    notify_best_effort(notify::NotificationEvent::ProcessingStarted);

    let raw_text = match asr.transcribe_file(&audio_path) {
        Ok(text) => text,
        Err(err) => {
            cleanup_recording(&audio_path);
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return write_failure_record(&options.profile, asr.backend_name(), err);
        }
    };
    let polish_result = match polish::polish_text_with_backend(
        &raw_text,
        &options.profile,
        &runtime,
        Some(&options.polish_backend),
    ) {
        Ok(result) => result,
        Err(err) => {
            cleanup_recording(&audio_path);
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return write_failure_record_with_raw(
                &options.profile,
                &raw_text,
                asr.backend_name(),
                attempted_polish_backend_name(&options.polish_backend),
                err,
            );
        }
    };
    cleanup_recording(&audio_path);

    finish_audio_session(&raw_text, &polish_result, &options, asr.backend_name())
}

fn command_toggle(args: VecDeque<String>) -> Result<(), String> {
    let raw_args = args.into_iter().collect::<Vec<_>>();
    if raw_args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--help" | "-h"))
    {
        print_audio_usage("toggle");
        return Ok(());
    }

    let _lock = toggle::acquire_lock()?;

    if let Some(state) = toggle::load_state()? {
        if !state.recording_active || toggle::state_is_stale(&state) {
            if toggle::has_retryable_audio(&state) {
                return continue_toggle_processing(state);
            }
            toggle::cleanup_stale_state(&state)?;
            println!("stale toggle state cleaned");
        } else {
            return stop_toggle(state);
        }
    }

    let options = resolve_toggle_start_options(&raw_args)?;
    validate_profile(&options.profile)?;
    validate_polish_backend(&options.polish_backend)?;
    start_toggle(options)
}

fn start_toggle(options: AudioCommandOptions) -> Result<(), String> {
    let recorder = crate::audio::external::ExternalRecorder;
    let audio_path = config::recording_path();
    let started = match recorder.start_recording(&audio_path) {
        Ok(started) => started,
        Err(err) => {
            cleanup_recording(&audio_path);
            notify_best_effort(notify::NotificationEvent::RecordingFailed);
            return Err(err);
        }
    };
    let process_started_at = if started.dry_run {
        String::new()
    } else {
        match toggle::process_start_signature(started.pid) {
            Ok(started_at) => started_at,
            Err(err) => {
                let _ = toggle::stop_spawned_recording(started.pid, started.dry_run);
                cleanup_recording(&audio_path);
                notify_best_effort(notify::NotificationEvent::RecordingFailed);
                return Err(err);
            }
        }
    };
    let state = toggle::ToggleState {
        pid: started.pid,
        recorder_backend: started.backend,
        process_started_at,
        recording_active: true,
        audio_path: audio_path.to_string_lossy().to_string(),
        profile: options.profile,
        polish_backend: options.polish_backend,
        copy: options.copy,
        paste_after_copy: options.paste_after_copy,
        allow_multiline_paste: options.allow_multiline_paste,
        dry_run: started.dry_run,
        started_at_ms: toggle::now_ms(),
    };
    if let Err(err) = toggle::store_state(&state) {
        let _ = toggle::stop_spawned_recording(state.pid, state.dry_run);
        cleanup_recording(&audio_path);
        notify_best_effort(notify::NotificationEvent::RecordingFailed);
        return Err(err);
    }

    println!("recording started");
    println!("state: {}", config::toggle_state_path().display());
    println!("audio: {}", state.audio_path);
    notify_best_effort(notify::NotificationEvent::ToggleStarted);
    Ok(())
}

fn stop_toggle(state: toggle::ToggleState) -> Result<(), String> {
    if let Err(err) = toggle::stop_recording(&state) {
        notify_best_effort(notify::NotificationEvent::RecordingFailed);
        return Err(err);
    }

    let mut stopped_state = state.clone();
    stopped_state.recording_active = false;
    if let Err(err) = toggle::store_state(&stopped_state) {
        notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
        return Err(err);
    }

    continue_toggle_processing(stopped_state)
}

fn continue_toggle_processing(state: toggle::ToggleState) -> Result<(), String> {
    let audio_path = match toggle::validated_audio_path(&state.audio_path) {
        Ok(path) => path,
        Err(err) => {
            toggle::clear_state()?;
            notify_best_effort(notify::NotificationEvent::RecordingFailed);
            return write_failure_record(&state.profile, "", err);
        }
    };
    notify_best_effort(notify::NotificationEvent::ProcessingStarted);
    let runtime = match config::runtime_config() {
        Ok(runtime) => runtime,
        Err(err) => {
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return Err(err);
        }
    };
    let asr = match select_asr_backend(&runtime) {
        Ok(asr) => asr,
        Err(err) => {
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return Err(format!(
                "recording captured but processing is blocked: {err}"
            ));
        }
    };
    let raw_text = match asr.transcribe_file(&audio_path) {
        Ok(text) => text,
        Err(err) => {
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return Err(format!(
                "recording captured but transcription failed: {err}"
            ));
        }
    };

    let options = AudioCommandOptions {
        profile: state.profile,
        polish_backend: state.polish_backend.clone(),
        copy: state.copy,
        paste_after_copy: state.paste_after_copy,
        allow_multiline_paste: state.allow_multiline_paste,
    };
    let polish_result = match polish::polish_text_with_backend(
        &raw_text,
        &options.profile,
        &runtime,
        Some(&options.polish_backend),
    ) {
        Ok(result) => result,
        Err(err) => {
            notify_best_effort(notify::NotificationEvent::RetryableProcessingFailed);
            return Err(format!("recording captured but polish failed: {err}"));
        }
    };
    let result = finish_audio_session(&raw_text, &polish_result, &options, asr.backend_name());
    if result.is_ok() {
        toggle::clear_state()?;
        cleanup_recording(&audio_path);
    } else {
        let _ = toggle::clear_state();
        cleanup_recording(&audio_path);
        notify_best_effort(notify::NotificationEvent::RecordingFailed);
    }
    result
}

fn resolve_toggle_start_options(raw_args: &[String]) -> Result<AudioCommandOptions, String> {
    let runtime = config::runtime_config()?;
    let mut options = audio_command_defaults(&runtime);
    let mut args: VecDeque<String> = raw_args.iter().cloned().collect();
    while let Some(arg) = args.pop_front() {
        apply_audio_arg(&mut options, &arg, &mut args, "toggle")?;
    }
    Ok(options)
}

fn finish_audio_session(
    raw_text: &str,
    polish_result: &polish::PolishResult,
    options: &AudioCommandOptions,
    asr_backend: &str,
) -> Result<(), String> {
    let mut record = pipeline::record_from_final_text(
        raw_text,
        &polish_result.final_text,
        &options.profile,
        asr_backend,
        &polish_result.backend_name,
    );
    let effects = apply_copy_and_paste(
        &mut record,
        options.copy,
        options.paste_after_copy,
        options.allow_multiline_paste,
    );

    let path = logstore::append(&record)?;
    println!("id: {}", record.id);
    println!("log: {}", path.display());
    println!("{}", record.final_text);
    if !record.errors.is_empty() {
        eprintln!("warnings: {}", record.errors.join("; "));
    }
    notify_best_effort(notify::NotificationEvent::Completed(
        effects.completion_outcome,
    ));
    Ok(())
}

fn apply_copy_and_paste(
    record: &mut logstore::SessionRecord,
    copy_requested: bool,
    paste_requested: bool,
    allow_multiline_paste: bool,
) -> SessionSideEffects {
    let mut paste_blocked = false;

    if copy_requested {
        match clipboard::copy_to_clipboard(&record.final_text) {
            Ok(()) => record.copied = true,
            Err(err) => record.errors.push(format!("clipboard: {err}")),
        }
    }

    if paste_requested && record.copied {
        if crate::guardrails::is_safe_to_paste(&record.final_text, allow_multiline_paste) {
            match paste::paste_clipboard() {
                Ok(()) => record.pasted = true,
                Err(err) => record.errors.push(format!("paste: {err}")),
            }
        } else {
            paste_blocked = true;
            record
                .errors
                .push("paste blocked by guardrails".to_string());
        }
    }

    SessionSideEffects {
        completion_outcome: notify::completion_outcome(
            copy_requested,
            record.copied,
            paste_requested,
            record.pasted,
            paste_blocked,
        ),
    }
}

fn command_history(mut args: VecDeque<String>) -> Result<(), String> {
    let mut limit = 20usize;
    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--limit" => {
                let raw = next_value(&mut args, "--limit")?;
                limit = raw
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --limit `{raw}`"))?;
            }
            other => return Err(format!("unknown history argument `{other}`")),
        }
    }

    let rows = logstore::read_recent(limit)?;
    for row in rows {
        println!(
            "{}\t{}\t{}\t{}",
            row.id, row.created_at_ms, row.profile, row.final_preview
        );
    }
    Ok(())
}

fn command_show(mut args: VecDeque<String>) -> Result<(), String> {
    let id = args
        .pop_front()
        .ok_or_else(|| "usage: ustami show <id>".to_string())?;
    if !args.is_empty() {
        return Err("show accepts exactly one id".to_string());
    }

    let record = logstore::find_by_id(&id)?.ok_or_else(|| format!("session `{id}` not found"))?;
    println!("id: {}", record.id);
    println!("created_at_ms: {}", record.created_at_ms);
    println!("profile: {}", record.profile);
    println!("\nraw:\n{}", record.raw);
    println!("\nfinal:\n{}", record.final_text);
    Ok(())
}

fn command_repolish(mut args: VecDeque<String>) -> Result<(), String> {
    let runtime = config::runtime_config()?;
    let mut id: Option<String> = None;
    let mut profile: Option<String> = None;
    let mut polish_backend = runtime.polish_backend.clone();

    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--profile" => profile = Some(next_value(&mut args, "--profile")?),
            "--polish-backend" => polish_backend = next_value(&mut args, "--polish-backend")?,
            "--help" | "-h" => {
                println!(
                    "usage: ustami repolish <id> [--profile coding] [--polish-backend <rules|openai>]"
                );
                return Ok(());
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown repolish argument `{other}`"));
            }
            other => {
                if id.is_some() {
                    return Err("repolish accepts exactly one id".to_string());
                }
                id = Some(other.to_string());
            }
        }
    }

    let id = id.ok_or_else(|| "usage: ustami repolish <id>".to_string())?;
    validate_polish_backend(&polish_backend)?;
    let source = logstore::find_by_id(&id)?.ok_or_else(|| format!("session `{id}` not found"))?;
    if source.raw.is_empty() {
        return Err(format!("session `{id}` has no raw transcript to repolish"));
    }

    let profile = profile.unwrap_or(source.profile.clone());
    validate_profile(&profile)?;
    let polish_result =
        polish::polish_text_with_backend(&source.raw, &profile, &runtime, Some(&polish_backend))?;
    let record = pipeline::record_from_final_text(
        &source.raw,
        &polish_result.final_text,
        &profile,
        &source.asr_backend,
        &polish_result.backend_name,
    );
    let path = logstore::append(&record)?;
    println!("id: {}", record.id);
    println!("log: {}", path.display());
    println!("{}", record.final_text);
    Ok(())
}

fn command_doctor(mut args: VecDeque<String>) -> Result<(), String> {
    let mut json = false;
    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--json" => json = true,
            other => return Err(format!("unknown doctor argument `{other}`")),
        }
    }
    doctor::run(json)
}

fn command_eval(mut args: VecDeque<String>) -> Result<(), String> {
    let mut cases = String::from("harness/cases/polish_ru_it.jsonl");
    while let Some(arg) = args.pop_front() {
        match arg.as_str() {
            "--cases" => cases = next_value(&mut args, "--cases")?,
            other => return Err(format!("unknown eval argument `{other}`")),
        }
    }
    let report = eval::run_cases(&cases)?;
    if report.failed == 0 {
        Ok(())
    } else {
        Err(format!("{} eval case(s) failed", report.failed))
    }
}

fn next_value(args: &mut VecDeque<String>, flag: &str) -> Result<String, String> {
    args.pop_front()
        .ok_or_else(|| format!("missing value for {flag}"))
}

fn command_defaults() -> Result<CommandDefaults, String> {
    let runtime = config::runtime_config()?;
    Ok(CommandDefaults {
        profile: runtime.default_profile,
        copy: runtime.copy_by_default,
        polish_backend: runtime.polish_backend,
    })
}

fn audio_command_defaults(runtime: &config::RuntimeConfig) -> AudioCommandOptions {
    AudioCommandOptions {
        profile: runtime.default_profile.clone(),
        polish_backend: runtime.polish_backend.clone(),
        copy: runtime.copy_by_default,
        paste_after_copy: false,
        allow_multiline_paste: false,
    }
}

fn apply_audio_arg(
    options: &mut AudioCommandOptions,
    arg: &str,
    args: &mut VecDeque<String>,
    command_name: &str,
) -> Result<(), String> {
    match arg {
        "--profile" => options.profile = next_value(args, "--profile")?,
        "--polish-backend" => options.polish_backend = next_value(args, "--polish-backend")?,
        "--copy" => options.copy = true,
        "--no-copy" => {
            options.copy = false;
            options.paste_after_copy = false;
        }
        "--paste" => {
            options.copy = true;
            options.paste_after_copy = true;
        }
        "--allow-multiline-paste" => options.allow_multiline_paste = true,
        "--help" | "-h" => unreachable!("help is handled by command-specific parsing"),
        other => return Err(format!("unknown {command_name} argument `{other}`")),
    }
    Ok(())
}

fn print_audio_usage(command_name: &str) {
    if command_name == "once" {
        println!(
            "usage: ustami once --seconds <N> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]"
        );
    } else {
        println!(
            "usage: ustami toggle [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]"
        );
    }
}

fn validate_profile(profile: &str) -> Result<(), String> {
    if profiles::known_profile(profile) {
        Ok(())
    } else {
        Err(format!("unknown profile `{profile}`"))
    }
}

fn validate_polish_backend(backend: &str) -> Result<(), String> {
    polish::parse_backend(backend).map(|_| ())
}

fn attempted_polish_backend_name(backend: &str) -> &str {
    match polish::parse_backend(backend) {
        Ok(parsed) => polish::backend_log_name(parsed),
        Err(_) => backend,
    }
}

fn select_asr_backend(runtime: &config::RuntimeConfig) -> Result<Box<dyn AsrBackend>, String> {
    if let Ok(fake_text) = env::var("USTAMI_FAKE_ASR_TEXT") {
        return Ok(Box::new(crate::asr::fake::FakeAsr::from_transcript(
            fake_text,
        )));
    }

    Ok(Box::new(
        crate::asr::openai_http::OpenAiAsr::from_runtime_config(runtime)?,
    ))
}

fn write_failure_record(profile: &str, asr_backend: &str, error: String) -> Result<(), String> {
    let record = pipeline::failed_record(profile, asr_backend, error.clone());
    match logstore::append(&record) {
        Ok(path) => Err(format!(
            "{error}; id: {}; log: {}",
            record.id,
            path.display()
        )),
        Err(log_err) => Err(format!("{error}; also failed to write log: {log_err}")),
    }
}

fn write_failure_record_with_raw(
    profile: &str,
    raw_text: &str,
    asr_backend: &str,
    polish_backend: &str,
    error: String,
) -> Result<(), String> {
    let record = pipeline::failed_record_with_raw(
        profile,
        raw_text,
        asr_backend,
        polish_backend,
        error.clone(),
    );
    match logstore::append(&record) {
        Ok(path) => Err(format!(
            "{error}; id: {}; log: {}",
            record.id,
            path.display()
        )),
        Err(log_err) => Err(format!("{error}; also failed to write log: {log_err}")),
    }
}

fn notify_best_effort(event: notify::NotificationEvent) {
    let _ = notify::send(event);
}

fn cleanup_recording(path: &Path) {
    if path.exists() {
        let _ = std::fs::remove_file(path);
    }
}

fn print_help() {
    println!(
        "ustami\n\ncommands:\n  polish --text <text> [--profile coding] [--polish-backend <rules|openai>]\n  run --text <text> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]\n  once --seconds <N> [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]\n  toggle [--profile coding] [--polish-backend <rules|openai>] [--copy|--no-copy] [--paste] [--allow-multiline-paste]\n  repolish <id> [--profile coding] [--polish-backend <rules|openai>]\n  history [--limit N]\n  show <id>\n  eval [--cases path]\n  doctor [--json]\n\nstate dir: {}",
        config::state_dir().display()
    );
}
