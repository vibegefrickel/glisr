//! The copy of the BfN protected areas into the offline file. Milestone O2b fills it.

use super::update::Environment;

/// Writes nothing yet, so O2b can fill this file alone.
#[expect(clippy::unnecessary_wraps, reason = "O2b writes the step and can fail")]
pub(super) fn copy(_context: &Environment<'_>) -> anyhow::Result<String> {
    Ok("not yet".to_owned())
}
