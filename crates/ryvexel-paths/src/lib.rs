mod duplicates;
mod error;
mod hash;
mod metadata;
mod validate;
mod walk;

pub use duplicates::{find_duplicates, DuplicateCandidate, DuplicateGroup, DuplicateMember};
pub use error::PathError;
pub use hash::sha256_file;
pub use metadata::{collect_metadata, CollectedMetadata, FileIdentity};
pub use validate::validate_directory_root;
pub use walk::{walk_directory, WalkItem, WalkOptions, WalkProgress, WalkSummary};
