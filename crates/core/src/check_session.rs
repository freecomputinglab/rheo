//! What a language server's project checks carry from one check to the next,
//! so [`Build::check_in`](crate::Build::check_in) can recompile only what an
//! edit reaches. The state lives in a value the caller owns, never in the
//! `Build`, which `rheo watch` shares.

use crate::buffers::Buffers;
use crate::build::{AutoNarrow, Ligaments};
use crate::diagnostics::DiagnosticReport;
use crate::labels::LabelIndex;
use crate::reticulate::handle::Handle;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::SystemTime;

/// How the last [`Build::check_in`](crate::Build::check_in) ran.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CheckPath {
    /// Nothing has run yet.
    #[default]
    None,
    /// The whole bundle compiled, for `reason`.
    Full(String),
    /// Only the edited pages and their ligament dependents compiled.
    Narrowed { rounds: usize, handles: Vec<Handle> },
    /// Nothing the project reads had changed, so the last result stands.
    Unchanged,
}

/// Size and modification time of each file a check could read.
#[derive(Debug, Default, Clone)]
pub(crate) struct Stamps(HashMap<PathBuf, Option<(SystemTime, u64)>>);

impl Stamps {
    pub(crate) fn of(files: impl IntoIterator<Item = PathBuf>) -> Self {
        Self(
            files
                .into_iter()
                .map(|file| {
                    let stamp = std::fs::metadata(&file)
                        .ok()
                        .and_then(|m| Some((m.modified().ok()?, m.len())));
                    (file.canonicalize().unwrap_or(file), stamp)
                })
                .collect(),
        )
    }

    /// The files added, removed or touched since `previous`.
    pub(crate) fn changed_since(&self, previous: &Self) -> Vec<PathBuf> {
        let touched = self
            .0
            .iter()
            .filter(|(file, stamp)| previous.0.get(*file) != Some(*stamp));
        let removed = previous.0.keys().filter(|file| !self.0.contains_key(*file));
        touched.map(|(f, _)| f).chain(removed).cloned().collect()
    }
}

/// A finished check, kept to build the next one on.
pub(crate) struct Baseline {
    pub(crate) buffers: Buffers,
    pub(crate) stamps: Stamps,
    pub(crate) handles: HashSet<Handle>,
    pub(crate) ligaments: Ligaments,
    pub(crate) labels: LabelIndex,
    pub(crate) report: DiagnosticReport,
}

impl Baseline {
    /// The files changed since this check: buffers whose text moved, and
    /// files nobody has open that were touched on disk.
    pub(crate) fn changed_files(&self, buffers: &Buffers, stamps: &Stamps) -> Vec<PathBuf> {
        let mut changed = buffers.changed_since(&self.buffers);
        changed.extend(
            stamps
                .changed_since(&self.stamps)
                .into_iter()
                .filter(|file| !buffers.contains(file)),
        );
        changed
    }
}

/// The state a sequence of project checks shares.
#[derive(Default)]
pub struct CheckSession {
    pub(crate) baseline: Option<Baseline>,
    pub(crate) auto: AutoNarrow,
    pub(crate) last: CheckPath,
}

impl CheckSession {
    /// How the last check ran.
    pub fn last(&self) -> &CheckPath {
        &self.last
    }
}
