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
            let key = candidate
                .identity
                .as_ref()
                .map(|identity| (identity.volume.clone(), identity.index.clone()));
            let cached = key.as_ref().and_then(|key| hashed_identity.get(key)).cloned();
            let hash = match cached {
                Some(existing) => existing,
                None => {
                    let path = Path::new(&candidate.path);
                    // A file that changed size after the walk no longer belongs here.
                    if !matches!(std::fs::symlink_metadata(path), Ok(meta) if meta.len() == size) {
                        continue;
                    }
                    match sha256_file(path, cancel) {
                        Ok(Some(value)) => {
                            if let Some(key) = key {
                                hashed_identity.insert(key, value.clone());
                            }
                            value
                        }
                        Ok(None) => return Ok(groups),
                        // Locked, unreadable or vanished files are left out.
                        Err(_) => continue,
                    }
                }
            };
            by_hash.entry(hash).or_default().push(candidate);
        }

        for (sha256, members) in by_hash {
            if members.len() < 2 {
                continue;
            }
            let mut identities = HashSet::new();
            let mut unknown_count = 0_u64;
            for member in &members {
                if let Some(identity) = &member.identity {
                    identities.insert((identity.volume.clone(), identity.index.clone()));
                } else {
                    unknown_count += 1;
                }
            }
            let unknown_identity = unknown_count > 0;
            let unique = identities.len() as u64 + unknown_count;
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
