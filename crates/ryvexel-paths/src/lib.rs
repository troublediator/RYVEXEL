mod duplicates;
mod error;
mod hash;
mod metadata;
mod safety;
mod validate;
mod walk;

pub use duplicates::{find_duplicates, DuplicateCandidate, DuplicateGroup, DuplicateMember};
pub use error::PathError;
pub use hash::sha256_file;
pub use metadata::{collect_metadata, CollectedMetadata, FileIdentity};
pub use safety::{
    is_protected_path, path_is_within, reject_symlink_components, validate_absolute_path,
    validate_existing_file,
};
pub use validate::validate_directory_root;
pub use walk::{
    walk_directory, walk_directory_controlled, PendingDirectory, WalkCheckpoint, WalkItem,
    WalkOptions, WalkProgress, WalkSummary,
};
