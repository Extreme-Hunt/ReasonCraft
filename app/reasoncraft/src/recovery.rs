//! Autosave and crash recovery: tabs with unsaved work are copied to a
//! per-user recovery folder while the app runs, and a start after a crash
//! offers to restore them.

mod disk;
mod folder;
mod meta;
mod orphans;
mod prompt;
mod restore;
mod session;
mod store;

pub(crate) use disk::create_private_dir;
pub use meta::RecoveryMeta;
pub use orphans::Orphans;
pub use prompt::RecoveryChoice;
pub(crate) use prompt::{defer_offer, offer, resolve};
pub(crate) use restore::Restoring;
pub use restore::wait_for_restore;
#[cfg(test)]
pub(crate) use session::autosave_tab;
pub use session::tick;
pub(crate) use session::{due_in, file_mtime, forget, shutdown};
pub use store::{PackageSnapshot, RecoveredDoc, RecoveryStore, WriteFailure};

#[cfg(test)]
mod damage_tests;
#[cfg(test)]
mod tests;
