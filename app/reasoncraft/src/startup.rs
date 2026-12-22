//! Opening the main window. wgpu comes first: where there is no usable GPU
//! driver it falls back to software rendering (WARP on Windows). OpenGL
//! (glow) is the second try. When neither opens a window, the user gets an
//! error dialog instead of a silent exit, as after a renderer that fails
//! while the app runs.

use std::cell::Cell;
use std::fmt::Display;
use std::path::Path;

use eframe::Renderer;

use crate::i18n::{FluentArgs, t_lang, t_lang_args};

/// The renderers to try, in order.
pub const RENDERERS: [Renderer; 2] = [Renderer::Wgpu, Renderer::Glow];

/// wgpu's settings. On DirectX 12, shaders are compiled with FXC (part of
/// Windows) rather than DXC, which wgpu would otherwise look for as
/// `dxcompiler.dll`, a DLL Windows does not ship (see `dll_search`).
pub fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    let mut options = eframe::egui_wgpu::WgpuConfiguration::default();
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_setup {
        setup
            .instance_descriptor
            .backend_options
            .dx12
            .shader_compiler = eframe::wgpu::Dx12Compiler::Fxc;
    }
    options
}

/// Why the app stopped with an error.
#[derive(Debug, PartialEq, Eq)]
pub enum StartError<E> {
    /// No renderer opened a window: the last renderer's error. The user is
    /// told (see [`show_failure`]).
    NoWindow(E),
    /// The app was created (it ran, or failed to build) and then failed.
    /// Logged, and the user is told (see [`show_stopped`]).
    AfterStart(E),
}

/// Run `run` with each renderer in turn until one succeeds. `run` sets its
/// `Cell` once the app exists; an error after that ends the tries, as a
/// second window would not help.
pub fn first_that_starts<E: Display>(
    renderers: &[Renderer],
    mut run: impl FnMut(Renderer, &Cell<bool>) -> Result<(), E>,
) -> Result<(), StartError<E>> {
    let mut last = None;
    for &renderer in renderers {
        let started = Cell::new(false);
        match run(renderer, &started) {
            Ok(()) => return Ok(()),
            Err(err) if started.get() => return Err(StartError::AfterStart(err)),
            Err(err) => {
                eprintln!("warning: the {renderer} renderer did not start: {err}");
                last = Some(err);
            }
        }
    }
    Err(StartError::NoWindow(
        last.expect("at least one renderer is tried"),
    ))
}

/// The title and text of the start-up error dialog in `lang`.
pub fn failure_message(lang: &str, details: &str) -> (String, String) {
    let title = t_lang(lang, "startup.failed.title");
    (title, body(lang, "startup.failed.body", details))
}

/// The title and text of the dialog in `lang` for a renderer that failed
/// while the app ran; `log`: the crash log, when that was written.
pub fn stopped_message(lang: &str, details: &str, log: Option<&Path>) -> (String, String) {
    let mut body = body(lang, "startup.stopped.body", details);
    if let Some(log) = log {
        let mut args = FluentArgs::new();
        args.set("path", log.display().to_string());
        body.push_str("\n\n");
        body.push_str(&t_lang_args(lang, "startup.stopped.log", &args));
    }
    (t_lang(lang, "startup.stopped.title"), body)
}

/// The text `key`, then the technical `details`.
fn body(lang: &str, key: &str, details: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("details", details);
    let details = t_lang_args(lang, "startup.failed.details", &args);
    format!("{}\n\n{details}", t_lang(lang, key))
}

/// Tell the user the window could not open, in the OS language (the
/// settings are not read yet).
pub fn show_failure(err: &dyn Display) {
    let lang = crate::i18n::os_ui_language(sys_locale::get_locale().as_deref());
    show_error(failure_message(lang, &err.to_string()));
}

/// Tell the user, in the interface language, that the app stopped because
/// its renderer failed, and where the crash log is.
pub fn show_stopped(err: &dyn Display, log: Option<&Path>) {
    let lang = crate::i18n::ui_language();
    show_error(stopped_message(lang, &err.to_string(), log));
}

fn show_error((title, body): (String, String)) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(body)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake run: fails with `err` for the listed renderers, after
    /// starting the app when `started` says so.
    fn tries(fails: &[(Renderer, bool)]) -> (Result<(), StartError<String>>, Vec<Renderer>) {
        let mut tried = Vec::new();
        let outcome = first_that_starts(&RENDERERS, |renderer, started| {
            tried.push(renderer);
            match fails.iter().find(|(r, _)| *r == renderer) {
                Some(&(_, after_start)) => {
                    started.set(after_start);
                    Err(format!("{renderer} failed"))
                }
                None => {
                    started.set(true);
                    Ok(())
                }
            }
        });
        (outcome, tried)
    }

    #[test]
    fn dx12_shaders_compile_with_fxc() {
        let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = wgpu_options().wgpu_setup else {
            panic!("a new wgpu instance");
        };
        let compiler = &setup
            .instance_descriptor
            .backend_options
            .dx12
            .shader_compiler;
        assert!(
            matches!(compiler, eframe::wgpu::Dx12Compiler::Fxc),
            "{compiler:?}"
        );
    }

    #[test]
    fn wgpu_first_and_alone_when_it_starts() {
        assert_eq!(tries(&[]), (Ok(()), vec![Renderer::Wgpu]));
    }

    #[test]
    fn glow_when_wgpu_cannot_open_a_window() {
        let (outcome, tried) = tries(&[(Renderer::Wgpu, false)]);
        assert_eq!(outcome, Ok(()));
        assert_eq!(tried, RENDERERS);
    }

    #[test]
    fn the_last_error_when_nothing_starts() {
        let (outcome, tried) = tries(&[(Renderer::Wgpu, false), (Renderer::Glow, false)]);
        assert_eq!(outcome, Err(StartError::NoWindow("glow failed".into())));
        assert_eq!(tried, RENDERERS);
    }

    #[test]
    fn no_second_window_after_the_app_ran() {
        let (outcome, tried) = tries(&[(Renderer::Wgpu, true)]);
        // Not a window failure: no graphics dialog.
        assert_eq!(outcome, Err(StartError::AfterStart("wgpu failed".into())));
        assert_eq!(tried, [Renderer::Wgpu]);
    }

    #[test]
    fn failure_message_is_translated_and_has_the_details() {
        for lang in ["en", "nl"] {
            let (title, body) = failure_message(lang, "no adapter");
            assert_eq!(title, t_lang(lang, "startup.failed.title"));
            assert!(!title.contains("startup"), "{title}");
            assert!(body.starts_with(&t_lang(lang, "startup.failed.body")));
            assert!(body.contains("no adapter"), "{body}");
        }
        assert_ne!(failure_message("en", "x"), failure_message("nl", "x"));
    }

    #[test]
    fn stopped_message_is_translated_and_names_the_log() {
        let log = Path::new("folder").join("crash.log");
        for lang in ["en", "nl"] {
            let (title, body) = stopped_message(lang, "device lost", Some(&log));
            assert_eq!(title, t_lang(lang, "startup.stopped.title"));
            assert!(!title.contains("startup"), "{title}");
            assert!(body.starts_with(&t_lang(lang, "startup.stopped.body")));
            assert!(body.contains("device lost"), "{body}");
            assert!(body.contains(&log.display().to_string()), "{body}");
            let (_, unlogged) = stopped_message(lang, "device lost", None);
            assert!(!unlogged.contains("crash.log"), "{unlogged}");
        }
        assert_ne!(stopped_message("en", "x", None), failure_message("en", "x"));
    }
}
