#![forbid(unsafe_code)]

pub mod apt_stream;
pub mod build_eta;
pub mod changelog;
pub mod fleet;
pub mod impact;
pub mod integrity;
pub mod pipeline;
pub mod reconcile;
pub mod release_notes;
pub mod rev;
pub mod signature;
pub mod system;

pub use apt_stream::{AptKind, AptLine, AptSummary};
pub use build_eta::{BuildEstimate, BuildSample};
pub use changelog::{ChangeEntry, parse_oneline};
pub use impact::{ImpactReport, analyze};
pub use integrity::{IntegrityReport, TreeEntry, blob_oid, parse_ls_tree, verify};
pub use pipeline::{Pipeline, PipelineError, StageStatus};
pub use release_notes::{Digest, NoteError, ReleaseNote};
pub use rev::{InvalidRevision, Revision};
pub use signature::{SignatureReport, Verdict, evaluate};
