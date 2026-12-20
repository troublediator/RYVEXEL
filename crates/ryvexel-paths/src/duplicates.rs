use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;

use crate::error::PathError;
use crate::hash::sha256_file;
use crate::metadata::FileIdentity;

#[derive(Debug, Clone)]
pub struct DuplicateCandidate {
    pub path: String,
    pub size_bytes: u64,
    pub identity: Option<FileIdentity>,
}

#[derive(Debug, Clone)]
pub struct DuplicateMember {
    pub path: String,
    pub volume: Option<String>,
    pub index: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DuplicateGroup {
    pub sha256: String,
    pub size_bytes: u64,
    pub hardlink_only: bool,
    pub wasted_bytes: u64,
    pub members: Vec<DuplicateMember>,
}

pub fn find_duplicates(
    files: &[DuplicateCandidate],
    cancel: &AtomicBool,
) -> Result<Vec<DuplicateGroup>, PathError> {
    let mut by_size: HashMap<u64, Vec<&DuplicateCandidate>> = HashMap::new();
    for file in files {
        by_size.entry(file.size_bytes).or_default().push(file);
    }

    let mut groups = Vec::new();
    for (size, candidates) in by_size {
        if candidates.len() < 2 {
            continue;
        }
        let mut by_hash: HashMap<String, Vec<&DuplicateCandidate>> = HashMap::new();
        let mut hashed_identity: HashMap<(String, String), String> = HashMap::new();
        for candidate in candidates {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                return Ok(groups);
            }
            let hash = if let Some(identity) = &candidate.identity {
                let key = (identity.volume.clone(), identity.index.clone());
                if let Some(existing) = hashed_identity.get(&key) {
                    existing.clone()
                } else {
                    match sha256_file(Path::new(&candidate.path), cancel)? {
                        Some(value) => {
                            hashed_identity.insert(key, value.clone());
                            value
                        }
                        None => return Ok(groups),
                    }
                }
            } else {
                match sha256_file(Path::new(&candidate.path), cancel)? {
                    Some(value) => value,
                    None => return Ok(groups),
                }
            };
            by_hash.entry(hash).or_default().push(candidate);
        }

        for (sha256, members) in by_hash {
            if members.len() < 2 {
                continue;
            }
            let mut identities = HashSet::new();
            let mut unknown_identity = false;
            for member in &members {
                if let Some(identity) = &member.identity {
                    identities.insert((identity.volume.clone(), identity.index.clone()));
                } else {
                    unknown_identity = true;
                }
            }
            let unique = if unknown_identity {
                members.len() as u64
            } else {
                identities.len() as u64
            };
            let hardlink_only = !unknown_identity && unique == 1;
            let wasted_bytes = if unique <= 1 {
                0
            } else {
                size.saturating_mul(unique - 1)
            };
            groups.push(DuplicateGroup {
                sha256,
                size_bytes: size,
                hardlink_only,
                wasted_bytes,
                members: members
                    .into_iter()
                    .map(|member| DuplicateMember {
                        path: member.path.clone(),
                        volume: member.identity.as_ref().map(|identity| identity.volume.clone()),
                        index: member.identity.as_ref().map(|identity| identity.index.clone()),
                    })
                    .collect(),
            });
        }
    }
    groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes).then(a.sha256.cmp(&b.sha256)));
    Ok(groups)
}
