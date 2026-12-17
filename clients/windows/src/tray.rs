//! Decisions for `freefall-tray`, the Windows tray app (the Mac menu bar
//! app's counterpart). OS-neutral and tested on any OS; the Win32 window,
//! tray icon and Credential Manager calls are in `src/bin/tray.rs`.
//!
//! The tray app does not run sessions itself: each task runs the
//! `freefall-windows` client next to it, so consent, the disclosure, Esc
//! twice, Private mode and the owner proof are the client's own. The tray
//! starts one brain with an owner token and hands the token to every run.

use std::path::{Path, PathBuf};

/// The modes the task window offers, in its order. Drive is not offered:
/// the client refuses it until it has a consent UI (core runner TODO).
pub const MODES: [(&str, &str); 3] = [
    ("Dry-run: plan and show, touch nothing", "dry-run"),
    ("Background: act in the Private app only", "background"),
    ("Guide: point, you click", "guide"),
];

/// Where a planner's key lives, for the vendors the Settings window can
/// store a key for (as the brain's DEFAULT_KEY_ENVS, first name).
pub fn key_env(provider: &str) -> Option<&'static str> {
    let vendor = provider.split(':').next()?.trim().to_ascii_lowercase();
    Some(match vendor.as_str() {
        "openai" => "OPENAI_API_KEY",
        "anthropic" => "ANTHROPIC_API_KEY",
        "gemini" => "GEMINI_API_KEY",
        "openrouter" => "OPENROUTER_API_KEY",
        "deepseek" => "DEEPSEEK_API_KEY",
        "vercel" => "AI_GATEWAY_API_KEY",
        "openai-compatible" => "OPENAI_COMPATIBLE_API_KEY",
        "ollama" => "OLLAMA_API_KEY",
        _ => return None,
    })
}

/// Every key the tray may have stored, so the brain gets them all.
pub const KEY_ENVS: [&str; 8] = [
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "GEMINI_API_KEY",
    "OPENROUTER_API_KEY",
    "DEEPSEEK_API_KEY",
    "AI_GATEWAY_API_KEY",
    "OPENAI_COMPATIBLE_API_KEY",
    "OLLAMA_API_KEY",
];

/// The Credential Manager entry for one key (a generic credential of the
/// signed-in user, as the Mac app's Keychain item).
pub fn credential_target(env: &str) -> String {
    format!("Freefall/{env}")
}

/// A planner spec the brain accepts: `vendor:model`, one line, no spaces
/// around the colon. Empty is allowed (the brain's own default).
pub fn check_provider(spec: &str) -> Result<String, String> {
    let spec = spec.trim();
    if spec.is_empty() {
        return Ok(String::new());
    }
    match spec.split_once(':') {
        Some((v, m)) if !v.trim().is_empty() && !m.trim().is_empty() && !spec.chars().any(char::is_whitespace) => {
            Ok(spec.to_string())
        }
        _ => Err(format!(
            "\"{spec}\" is not vendor:model. Examples: openrouter:anthropic/claude-haiku-5.5, ollama:qwen3.5"
        )),
    }
}

/// The client's arguments for one task. `yes`: the user accepted the
/// recipients in the tray's own dialog.
pub fn client_args(brain: &str, task: &str, mode: &str, private: &str, yes: bool) -> Result<Vec<String>, String> {
    let task = task.trim();
    if task.is_empty() {
        return Err("Type what Freefall should do first.".into());
    }
    let private = private.trim();
    if mode == "background" && private.is_empty() {
        return Err(
            "Background mode acts in one app only: name it under \"Only this app\" (for example notepad).".into(),
        );
    }
    let mut args = vec![
        "--brain".into(),
        brain.into(),
        "--text".into(),
        task.into(),
        "--mode".into(),
        mode.into(),
    ];
    if !private.is_empty() {
        args.extend(["--private".into(), private.trim_end_matches(".exe").into()]);
    }
    if yes {
        args.push("--yes".into());
    }
    Ok(args)
}

/// The connection check's line naming where the screen, text and audio go
/// (the client prints it from the brain's `session.created`).
pub fn recipients(output: &str) -> Option<String> {
    output
        .lines()
        .find(|l| l.starts_with("hosted services"))
        .map(|l| l.trim().to_string())
}

/// The question the tray asks before a run sends anything.
pub fn consent_question(recipients: &str, private: &str) -> String {
    let what = if private.trim().is_empty() {
        "your full screen (display 1)".to_string()
    } else {
        format!("only the windows of {} (Private mode)", private.trim())
    };
    format!(
        "This task shares {what} and the text of that app with the brain on this computer while it runs.\n\n\
         {recipients}\n\nEsc twice stops everything. Start the task?"
    )
}

/// The client next to the tray (`bin\` in an install, `target\<profile>\`
/// in a cargo build).
pub fn client_exe(tray_exe: &Path) -> PathBuf {
    tray_exe.with_file_name("freefall-windows.exe")
}

/// The settings file: only the planner choice (keys go to Credential Manager).
pub fn settings_path(app_data: &Path) -> PathBuf {
    app_data.join("Freefall").join("tray-provider.txt")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_vendor_names_its_key() {
        assert_eq!(
            key_env("openrouter:anthropic/claude-haiku-5.5"),
            Some("OPENROUTER_API_KEY")
        );
        assert_eq!(key_env("Anthropic:claude"), Some("ANTHROPIC_API_KEY"));
        assert_eq!(key_env("lmstudio:x"), None);
        for env in KEY_ENVS {
            assert!(env.ends_with("_API_KEY"));
        }
        assert_eq!(credential_target("OPENAI_API_KEY"), "Freefall/OPENAI_API_KEY");
    }

    #[test]
    fn a_provider_is_vendor_colon_model() {
        assert_eq!(check_provider("  ollama:qwen3.5 ").unwrap(), "ollama:qwen3.5");
        assert_eq!(check_provider("").unwrap(), "");
        assert!(check_provider("gpt").is_err());
        assert!(check_provider("openai:").is_err());
        assert!(check_provider("openai: gpt").is_err());
    }

    #[test]
    fn a_task_becomes_the_clients_arguments() {
        let a = client_args(
            "ws://127.0.0.1:8765/v1/session",
            " open the File menu ",
            "dry-run",
            "",
            false,
        )
        .unwrap();
        assert_eq!(
            a,
            [
                "--brain",
                "ws://127.0.0.1:8765/v1/session",
                "--text",
                "open the File menu",
                "--mode",
                "dry-run"
            ]
        );
        let b = client_args("ws://x", "t", "background", "notepad.exe", true).unwrap();
        assert_eq!(&b[6..], ["--private", "notepad", "--yes"]);
        assert!(client_args("ws://x", "  ", "dry-run", "", false).is_err());
        assert!(
            client_args("ws://x", "t", "background", "", false)
                .unwrap_err()
                .contains("one app")
        );
    }

    #[test]
    fn the_recipients_line_is_found_and_asked_about() {
        let out = "session s_1 with freefall/0.2\nhosted services the brain sends screen, text or audio to: Anthropic (planner)\nconnected";
        let r = recipients(out).unwrap();
        assert!(r.contains("Anthropic"));
        assert_eq!(recipients("connected"), None);
        let q = consent_question(&r, "");
        assert!(q.contains("full screen") && q.contains("Anthropic") && q.contains("Esc twice"));
        assert!(consent_question(&r, "notepad").contains("only the windows of notepad"));
    }

    #[test]
    fn the_client_sits_next_to_the_tray() {
        let t = Path::new("C:/Program Files/Freefall/bin/freefall-tray.exe");
        assert_eq!(
            client_exe(t),
            Path::new("C:/Program Files/Freefall/bin/freefall-windows.exe")
        );
        assert!(settings_path(Path::new("C:/A")).ends_with("Freefall/tray-provider.txt"));
    }
}
