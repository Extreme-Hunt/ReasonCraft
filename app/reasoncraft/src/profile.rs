//! An optional separate profile folder, for a portable install or for
//! testing without touching your own settings.
//!
//! When the environment variable `REASONCRAFT_PROFILE_DIR` holds an
//! absolute path, the settings file (`app.ron`), the recovery folder and
//! the crash log live under it instead of in the per-user locations. A
//! variable that is missing, empty or not absolute (on Windows `\rc-test`
//! has no drive, so it is not absolute either) counts as unset; a value
//! that is set but not used gets a warning on stderr and above the status bar.

use std::ffi::OsString;
use std::path::PathBuf;

/// The environment variable that names the profile folder.
pub const PROFILE_DIR_VAR: &str = "REASONCRAFT_PROFILE_DIR";

/// Where the settings and the recovery folder live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// The settings file for eframe's storage; `None` keeps eframe's
    /// per-user default.
    pub settings_file: Option<PathBuf>,
    /// The recovery folder; `None` when there is nowhere to keep one.
    pub recovery_dir: Option<PathBuf>,
    /// The variable's value when it was set but not used (not absolute).
    pub ignored: Option<OsString>,
}

impl Profile {
    /// The profile from the process environment.
    pub fn from_env() -> Self {
        let value = std::env::var_os(PROFILE_DIR_VAR);
        let profile = Self::resolve(value, crate::recovery::RecoveryStore::default_dir());
        if let Some(value) = &profile.ignored {
            eprintln!(
                "warning: {PROFILE_DIR_VAR}={} is not an absolute path; using the usual settings and recovery folders",
                value.to_string_lossy()
            );
        }
        profile
    }

    /// The crash log: beside the recovery folder.
    pub fn crash_log(&self) -> Option<PathBuf> {
        let folder = self.recovery_dir.as_ref()?.parent()?;
        Some(folder.join(crate::crash_log::LOG_FILE))
    }

    /// The profile for the variable's `value`, falling back to
    /// `default_recovery` when the variable is unset or not absolute.
    pub fn resolve(value: Option<OsString>, default_recovery: Option<PathBuf>) -> Self {
        match value.clone().map(PathBuf::from).filter(|p| p.is_absolute()) {
            Some(dir) => Self {
                settings_file: Some(dir.join("app.ron")),
                recovery_dir: Some(dir.join("recovery")),
                ignored: None,
            },
            None => Self {
                settings_file: None,
                recovery_dir: default_recovery,
                ignored: value.filter(|v| !v.is_empty()),
            },
        }
    }
}

/// Tell the user above the status bar when the profile variable was set but
/// ignored: release builds have no console for the warning on stderr.
pub fn announce(app: &mut crate::app::ReasonCraftApp, profile: &Profile) {
    let Some(value) = &profile.ignored else {
        return;
    };
    let mut args = fluent_bundle::FluentArgs::new();
    args.set("value", value.to_string_lossy().into_owned());
    let note = crate::i18n::t_args("profile.not_absolute", &args);
    crate::shell::statusbar::add_lasting_note(&mut app.lasting_notes, PROFILE_DIR_VAR, note);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn default_recovery() -> Option<PathBuf> {
        Some(std::env::temp_dir().join("default-recovery"))
    }

    fn defaults() -> Profile {
        Profile {
            settings_file: None,
            recovery_dir: default_recovery(),
            ignored: None,
        }
    }

    #[test]
    fn an_absolute_folder_holds_settings_and_recovery() {
        let dir = std::env::temp_dir().join("rc-profile");
        let profile = Profile::resolve(Some(dir.clone().into()), default_recovery());
        assert_eq!(profile.settings_file, Some(dir.join("app.ron")));
        assert_eq!(profile.recovery_dir, Some(dir.join("recovery")));
        assert_eq!(profile.crash_log(), Some(dir.join("crash.log")));
    }

    #[test]
    fn unset_empty_or_relative_keeps_the_defaults() {
        for value in [None, Some(""), Some("profile"), Some("./profile")] {
            let profile = Profile::resolve(value.map(OsString::from), default_recovery());
            let ignored = value.filter(|v| !v.is_empty()).map(OsString::from);
            assert_eq!(
                profile,
                Profile {
                    ignored,
                    ..defaults()
                },
                "{value:?}"
            );
        }
    }

    /// Rooted but without a drive: relative to the current drive, so not
    /// used.
    #[cfg(windows)]
    #[test]
    fn a_path_without_a_drive_is_not_absolute_on_windows() {
        let profile = Profile::resolve(Some(r"\rc-test".into()), default_recovery());
        assert_eq!(
            profile,
            Profile {
                ignored: Some(r"\rc-test".into()),
                ..defaults()
            }
        );
    }

    #[test]
    fn a_relative_profile_says_so_in_the_status_bar() {
        let mut app = crate::app::ReasonCraftApp::new_for_test();
        let profile = Profile::resolve(Some("rel/profile".into()), default_recovery());
        announce(&mut app, &profile);
        let [note] = app.lasting_notes.as_slice() else {
            panic!("one note: {:?}", app.lasting_notes)
        };
        let note = &note.text;
        assert!(note.contains("rel/profile"), "{note}");
        assert!(note.contains(PROFILE_DIR_VAR), "{note}");
    }

    #[test]
    fn the_note_follows_an_existing_one() {
        let mut app = crate::app::ReasonCraftApp::new_for_test();
        app.start_recovery(None);
        let profile = Profile::resolve(Some("rel".into()), default_recovery());
        announce(&mut app, &profile);
        let texts: Vec<_> = app.lasting_notes.iter().map(|n| &n.text).collect();
        assert_eq!(texts.len(), 2);
        assert_eq!(*texts[0], crate::i18n::t("recovery.unavailable"));
    }

    #[test]
    fn a_used_or_unset_profile_adds_no_note() {
        let mut app = crate::app::ReasonCraftApp::new_for_test();
        announce(&mut app, &defaults());
        assert!(app.lasting_notes.is_empty());
    }
}
