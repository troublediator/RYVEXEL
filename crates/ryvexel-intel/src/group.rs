use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::names::{
    classify_role, token_is_specific, content_contains_identifier, file_stem, identifier_is_specific, names_match,
    normalize_path, normalize_token, normalized_is_inside, parent_directory, path_components,
    path_is_inside,
};
use crate::signals::{
    ApplicationSeed, FiredSignal, SignalAvailability, SignalId, SignalReport, UnavailableSignal,
    GROUP_THRESHOLD,
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeMetadata {
    pub product_name: Option<String>,
    pub company_name: Option<String>,
    pub original_filename: Option<String>,
    pub internal_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileObservation {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub volume_serial: Option<String>,
    pub file_index: Option<String>,
    pub publisher: Option<String>,
    pub signature_verified: Option<bool>,
    pub signature_publisher: Option<String>,
    pub pe: Option<PeMetadata>,
    pub config_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct GroupingInput {
    pub applications: Vec<ApplicationSeed>,
    pub files: Vec<FileObservation>,
    pub availability: SignalAvailability,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupMember {
    pub path: String,
    pub role: String,
    pub confidence: f64,
    pub size_bytes: u64,
    pub volume_serial: Option<String>,
    pub file_index: Option<String>,
    pub signals_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PossibleLink {
    pub path: String,
    pub application_id: String,
    pub application_name: String,
    pub confidence: f64,
    pub reason: String,
    pub signals_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplicationGroup {
    pub application_id: String,
    pub display_name: String,
    pub primary_path: Option<String>,
    pub total_bytes: u64,
    pub config_bytes: u64,
    pub cache_bytes: u64,
    pub log_bytes: u64,
    pub confidence: f64,
    pub members: Vec<GroupMember>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupingResult {
    pub groups: Vec<ApplicationGroup>,
    pub possible_links: Vec<PossibleLink>,
    pub unavailable_signals: Vec<String>,
    pub notes: Vec<String>,
    pub threshold: f64,
}

#[derive(Debug, Clone)]
struct LinkScore {
    included: bool,
    confidence: f64,
    report: SignalReport,
    reason: String,
}

pub fn group_files(input: &GroupingInput) -> GroupingResult {
    group_files_cancellable(input, &AtomicBool::new(false)).expect("grouping was not cancelled")
}

/// Same as `group_files`, returning `None` once `cancel` is set.
pub fn group_files_cancellable(
    input: &GroupingInput,
    cancel: &AtomicBool,
) -> Option<GroupingResult> {
    let cancelled = || cancel.load(Ordering::Relaxed);
    if cancelled() {
        return None;
    }
    let mut notes = input.availability.notes.clone();
    if input.applications.is_empty() {
        notes.push(
            "No application records were available. Files were not grouped by name alone.".into(),
        );
        return Some(GroupingResult {
            groups: Vec::new(),
            possible_links: Vec::new(),
            unavailable_signals: input.availability.unavailable_labels(),
            notes,
            threshold: GROUP_THRESHOLD,
        });
    }

    let configs: Vec<Option<String>> = input
        .files
        .iter()
        .map(|file| file.config_text.as_deref().map(normalize_path))
        .collect();
    let seeds = expand_known_directories(
        &input.applications,
        &input.files,
        &configs,
        &input.availability,
        cancel,
    )?;
    let index = SeedIndex::new(&seeds);
    let mut assigned: Vec<Option<(usize, LinkScore)>> = vec![None; input.files.len()];
    let mut possible_links = Vec::new();

    for (file_index, file) in input.files.iter().enumerate() {
        if cancelled() {
            return None;
        }
        let facts = FileFacts::new(file, configs[file_index].as_deref(), &index);
        let mut best: Option<(usize, LinkScore)> = None;
        for seed_index in index.candidates(file, &facts) {
            let seed = &seeds[seed_index];
            let Some(score) = score_file(file, &facts, seed, &seeds, &index, &input.availability)
            else {
                continue;
            };
            if score.included {
                let better = match &best {
                    Some((_, current)) => {
                        score.confidence > current.confidence
                            || (score.confidence == current.confidence
                                && install_specificity(seed)
                                    > install_specificity(&seeds[best.as_ref().unwrap().0]))
                    }
                    None => true,
                };
                if better {
                    best = Some((seed_index, score));
                }
            } else if score.confidence > 0.0 || !score.report.fired.is_empty() {
                possible_links.push(PossibleLink {
                    path: file.path.clone(),
                    application_id: seed.id.clone(),
                    application_name: seed.name.clone(),
                    confidence: score.confidence,
                    reason: score.reason.clone(),
                    signals_json: serde_json::to_string(&score.report)
                        .unwrap_or_else(|_| "{}".into()),
                });
            }
        }
        assigned[file_index] = best;
    }

    let mut by_seed: Vec<Vec<GroupMember>> = vec![Vec::new(); seeds.len()];
    for (file_index, file) in input.files.iter().enumerate() {
        if let Some((chosen, score)) = &assigned[file_index] {
            by_seed[*chosen].push(GroupMember {
                path: file.path.clone(),
                role: classify_role(&file.path, &file.name).into(),
                confidence: score.confidence,
                size_bytes: file.size_bytes,
                volume_serial: file.volume_serial.clone(),
                file_index: file.file_index.clone(),
                signals_json: serde_json::to_string(&score.report)
                    .unwrap_or_else(|_| "{}".into()),
            });
        }
    }
    let mut groups = Vec::new();
    for (seed, members) in seeds.iter().zip(by_seed) {
        if members.is_empty() {
            continue;
        }
        let (total_bytes, config_bytes, cache_bytes, log_bytes) = sum_member_sizes(&members);
        let confidence = members
            .iter()
            .map(|member| member.confidence)
            .fold(1.0_f64, f64::min);
        groups.push(ApplicationGroup {
            application_id: seed.id.clone(),
            display_name: seed.name.clone(),
            primary_path: seed.install_location.clone(),
            total_bytes,
            config_bytes,
            cache_bytes,
            log_bytes,
            confidence,
            members,
        });
    }

    let grouped: HashSet<&str> = groups
        .iter()
        .flat_map(|group: &ApplicationGroup| group.members.iter().map(|member| member.path.as_str()))
        .collect();
    possible_links.retain(|link| !grouped.contains(link.path.as_str()));

    Some(GroupingResult {
        groups,
        possible_links,
        unavailable_signals: input.availability.unavailable_labels(),
        notes,
        threshold: GROUP_THRESHOLD,
    })
}

/// Lookup tables so each file is scored only against seeds that can match it.
struct SeedIndex {
    locations: Vec<Option<String>>,
    by_location: HashMap<String, Vec<usize>>,
    by_directory: HashMap<String, Vec<usize>>,
    by_path: HashMap<String, Vec<usize>>,
    by_name: HashMap<String, Vec<usize>>,
    always: Vec<usize>,
    count: usize,
}

impl SeedIndex {
    fn new(seeds: &[ApplicationSeed]) -> Self {
        let mut index = SeedIndex {
            locations: Vec::with_capacity(seeds.len()),
            by_location: HashMap::new(),
            by_directory: HashMap::new(),
            by_path: HashMap::new(),
            by_name: HashMap::new(),
            always: Vec::new(),
            count: seeds.len(),
        };
        for (i, seed) in seeds.iter().enumerate() {
            let location = seed.install_location.as_deref().map(normalize_path);
            if let Some(location) = &location {
                index.by_location.entry(location.clone()).or_default().push(i);
                index.by_directory.entry(location.clone()).or_default().push(i);
            }
            index.locations.push(location);
            for dir in &seed.known_directories {
                index.by_directory.entry(normalize_path(dir)).or_default().push(i);
            }
            for path in seed
                .display_icon_path
                .iter()
                .chain(&seed.uninstall_executable)
                .chain(&seed.process_image_paths)
                .chain(&seed.executable_references)
            {
                index.by_path.entry(normalize_path(path)).or_default().push(i);
            }
            index.by_name.entry(normalize_token(&seed.name)).or_default().push(i);
            if identifiers(seed).into_iter().any(identifier_is_specific) {
                index.always.push(i);
            }
        }
        index
    }

    fn candidates(&self, file: &FileObservation, facts: &FileFacts) -> Vec<usize> {
        if file.publisher.is_some()
            || file.signature_publisher.is_some()
            || file.pe.is_some()
            || file.config_text.is_some()
        {
            return (0..self.count).collect();
        }
        let mut found = self.always.clone();
        for dir in ancestors(&facts.path) {
            if let Some(hits) = self.by_directory.get(dir) {
                found.extend(hits);
            }
        }
        if let Some(hits) = self.by_path.get(&facts.path) {
            found.extend(hits);
        }
        for token in &facts.tokens {
            if let Some(hits) = self.by_name.get(token) {
                found.extend(hits);
            }
        }
        found.sort_unstable();
        found.dedup();
        found
    }
}

/// The path itself and every ancestor that `normalized_is_inside` accepts.
fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    std::iter::once(path)
        .chain(path.match_indices('/').map(move |(at, _)| &path[..at]))
        .filter(|dir| dir.len() >= 2)
}

struct FileFacts<'a> {
    path: String,
    tokens: Vec<String>,
    config: Option<&'a str>,
    containers: Vec<usize>,
}

impl<'a> FileFacts<'a> {
    fn new(file: &FileObservation, config: Option<&'a str>, index: &SeedIndex) -> Self {
        let path = normalize_path(&file.path);
        let mut tokens = vec![normalize_token(file_stem(&file.name)), normalize_token(&file.name)];
        tokens.extend(path_components(&file.path).iter().map(|part| normalize_token(part)));
        let mut containers: Vec<usize> = ancestors(&path)
            .filter_map(|dir| index.by_location.get(dir))
            .flatten()
            .copied()
            .collect();
        containers.sort_unstable();
        FileFacts { path, tokens, config, containers }
    }
}

fn expand_known_directories(
    seeds: &[ApplicationSeed],
    files: &[FileObservation],
    configs: &[Option<String>],
    availability: &SignalAvailability,
    cancel: &AtomicBool,
) -> Option<Vec<ApplicationSeed>> {
    let mut expanded = Vec::with_capacity(seeds.len());
    for seed in seeds {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut next = seed.clone();
        let mut known: HashSet<String> =
            next.known_directories.iter().map(|dir| normalize_path(dir)).collect();
        if let Some(location) = &seed.install_location {
            if known.insert(normalize_path(location)) {
                next.known_directories.push(location.clone());
            }
        }
        if availability.config_files {
            for (file, config) in files.iter().zip(configs) {
                let (Some(text), Some(config)) = (&file.config_text, config) else {
                    continue;
                };
                if config_confirms_seed(text, config, seed) {
                    if let Some(parent) = parent_directory(&file.path) {
                        if known.insert(normalize_path(&parent)) {
                            next.known_directories.push(parent);
                        }
                    }
                }
            }
        }
        expanded.push(next);
    }
    Some(expanded)
}

/// Returns `None` when the pair yields neither a member nor a possible link.
fn score_file(
    file: &FileObservation,
    facts: &FileFacts,
    seed: &ApplicationSeed,
    all_seeds: &[ApplicationSeed],
    index: &SeedIndex,
    availability: &SignalAvailability,
) -> Option<LinkScore> {
    let mut report = SignalReport {
        fired: Vec::new(),
        unavailable: Vec::new(),
        contradictions: Vec::new(),
    };

    if availability.app_name && name_signal(facts, seed) {
        fire(
            &mut report,
            SignalId::AppName,
            format!("file or folder name matches {}", seed.name),
        );
    }
    if availability.publisher && publisher_signal(file, seed) {
        fire(
            &mut report,
            SignalId::Publisher,
            "publisher or company metadata matches the application publisher".into(),
        );
    }
    if availability.digital_signature && signature_signal(file, seed) {
        fire(
            &mut report,
            SignalId::DigitalSignature,
            "verified signature publisher matches the application publisher".into(),
        );
    }
    if availability.pe_metadata && pe_signal(file, seed) {
        fire(
            &mut report,
            SignalId::PeMetadata,
            "PE version resource matches the application name".into(),
        );
    }
    if availability.uninstall_registry && uninstall_signal(file, seed) {
        fire(
            &mut report,
            SignalId::UninstallRegistry,
            "file is inside the uninstall install location or matches an uninstall path".into(),
        );
    }
    if availability.known_directories && known_directory_signal(file, seed) {
        fire(
            &mut report,
            SignalId::KnownDirectories,
            "file is inside a directory already confirmed by another signal".into(),
        );
    }
    if availability.process_links && process_signal(file, seed) {
        fire(
            &mut report,
            SignalId::ProcessLinks,
            "file path matches a process image path".into(),
        );
    }
    if availability.executable_references && executable_reference_signal(file, seed) {
        fire(
            &mut report,
            SignalId::ExecutableReferences,
            "startup, service, task, or shortcut reference points at this file".into(),
        );
    }
    if availability.config_files && config_signal(file, facts, seed) {
        fire(
            &mut report,
            SignalId::ConfigFiles,
            "configuration file contains a confirmed install path or identifier".into(),
        );
    }
    if availability.internal_identifiers && identifier_signal(file, seed) {
        fire(
            &mut report,
            SignalId::InternalIdentifiers,
            "path or content contains a specific internal identifier".into(),
        );
    }

    if report.fired.is_empty() || contradiction(file, facts, seed, all_seeds, index) {
        return None;
    }
    report.unavailable = unavailable_for(availability);

    let confidence = capped_sum(&report.fired);
    let distinct = distinct_signal_count(&report.fired);
    let strong = has_strong_signal(file, seed, &report.fired);
    let name_only = report.fired.len() == 1 && report.fired[0].id == SignalId::AppName.number();

    let included = if name_only {
        false
    } else if strong {
        true
    } else {
        distinct >= 2 && confidence >= GROUP_THRESHOLD
    };

    let reason = if included {
        if strong {
            "included because a strong signal matched".into()
        } else {
            "included because two independent signals met the threshold".into()
        }
    } else if name_only {
        "name match alone does not merge files".into()
    } else if distinct < 2 {
        "one weak signal is not enough to create a group".into()
    } else {
        "combined score is below the grouping threshold".into()
    };

    Some(LinkScore {
        included,
        confidence,
        report,
        reason,
    })
}

fn fire(report: &mut SignalReport, id: SignalId, detail: String) {
    report.fired.push(FiredSignal {
        id: id.number(),
        name: id.label().into(),
        weight: id.weight(),
        detail,
    });
}

fn unavailable_for(availability: &SignalAvailability) -> Vec<UnavailableSignal> {
    let mut items = Vec::new();
    for id in [
        SignalId::AppName,
        SignalId::Publisher,
        SignalId::DigitalSignature,
        SignalId::PeMetadata,
        SignalId::UninstallRegistry,
        SignalId::KnownDirectories,
        SignalId::ProcessLinks,
        SignalId::ExecutableReferences,
        SignalId::ConfigFiles,
        SignalId::InternalIdentifiers,
    ] {
        if !availability.is_available(id) {
            items.push(UnavailableSignal {
                id: id.number(),
                name: id.label().into(),
                reason: "source was not available for this grouping pass".into(),
            });
        }
    }
    items
}

fn name_signal(facts: &FileFacts, seed: &ApplicationSeed) -> bool {
    let token = normalize_token(&seed.name);
    token_is_specific(&token) && facts.tokens.contains(&token)
}

fn publisher_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    let Some(publisher) = seed.publisher.as_deref() else {
        return false;
    };
    if publisher.trim().is_empty() {
        return false;
    }
    if file
        .publisher
        .as_deref()
        .is_some_and(|value| names_match(value, publisher))
    {
        return true;
    }
    if file
        .signature_publisher
        .as_deref()
        .is_some_and(|value| names_match(value, publisher))
    {
        return true;
    }
    file.pe
        .as_ref()
        .and_then(|pe| pe.company_name.as_deref())
        .is_some_and(|value| names_match(value, publisher))
}

fn signature_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    if file.signature_verified != Some(true) {
        return false;
    }
    let Some(publisher) = seed.publisher.as_deref() else {
        return false;
    };
    file.signature_publisher
        .as_deref()
        .is_some_and(|value| names_match(value, publisher))
}

fn pe_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    let Some(pe) = &file.pe else {
        return false;
    };
    [
        pe.product_name.as_deref(),
        pe.original_filename.as_deref().map(file_stem),
        pe.internal_name.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| names_match(value, &seed.name))
}

fn uninstall_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    if seed
        .install_location
        .as_deref()
        .is_some_and(|location| path_is_inside(&file.path, location))
    {
        return true;
    }
    if seed
        .display_icon_path
        .as_deref()
        .is_some_and(|icon| normalize_path(icon) == normalize_path(&file.path))
    {
        return true;
    }
    seed.uninstall_executable
        .as_deref()
        .is_some_and(|exe| normalize_path(exe) == normalize_path(&file.path))
}

fn known_directory_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    seed.known_directories
        .iter()
        .any(|dir| path_is_inside(&file.path, dir))
}

fn process_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    seed.process_image_paths
        .iter()
        .any(|path| normalize_path(path) == normalize_path(&file.path))
}

fn executable_reference_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    seed.executable_references
        .iter()
        .any(|path| normalize_path(path) == normalize_path(&file.path))
}

fn config_signal(file: &FileObservation, facts: &FileFacts, seed: &ApplicationSeed) -> bool {
    match (file.config_text.as_deref(), facts.config) {
        (Some(text), Some(config)) => config_confirms_seed(text, config, seed),
        _ => false,
    }
}

fn identifier_signal(file: &FileObservation, seed: &ApplicationSeed) -> bool {
    identifiers(seed).into_iter().any(|identifier| {
        content_contains_identifier(&file.path, identifier)
            || file
                .config_text
                .as_deref()
                .is_some_and(|text| content_contains_identifier(text, identifier))
    })
}

fn config_confirms_seed(text: &str, normalized: &str, seed: &ApplicationSeed) -> bool {
    if let Some(location) = seed.install_location.as_deref() {
        let needle = normalize_path(location);
        if needle.len() >= 4 && normalized.contains(&needle) {
            return true;
        }
    }
    identifiers(seed)
        .into_iter()
        .any(|identifier| content_contains_identifier(text, identifier))
}

fn identifiers(seed: &ApplicationSeed) -> Vec<&str> {
    [
        seed.package_family_name.as_deref(),
        seed.product_guid.as_deref(),
        seed.uninstall_key.as_deref(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn contradiction(
    file: &FileObservation,
    facts: &FileFacts,
    seed: &ApplicationSeed,
    all_seeds: &[ApplicationSeed],
    index: &SeedIndex,
) -> bool {
    if file.signature_verified == Some(true) {
        if let (Some(file_publisher), Some(seed_publisher)) = (
            file.signature_publisher.as_deref(),
            seed.publisher.as_deref(),
        ) {
            if !names_match(file_publisher, seed_publisher) {
                return true;
            }
        }
    }
    let this_location = seed.install_location.as_deref().map(normalize_path);
    facts.containers.iter().any(|&other| {
        if all_seeds[other].id == seed.id {
            return false;
        }
        let other_len = index.locations[other].as_ref().map_or(0, String::len);
        this_location.as_deref().is_none_or(|location| {
            !normalized_is_inside(&facts.path, location) || other_len > location.len()
        })
    })
}

fn has_strong_signal(
    file: &FileObservation,
    seed: &ApplicationSeed,
    fired: &[FiredSignal],
) -> bool {
    let ids: Vec<u8> = fired.iter().map(|signal| signal.id).collect();
    if ids.contains(&SignalId::UninstallRegistry.number())
        || ids.contains(&SignalId::InternalIdentifiers.number())
        || ids.contains(&SignalId::ExecutableReferences.number())
    {
        return true;
    }
    ids.contains(&SignalId::DigitalSignature.number())
        && seed
            .install_location
            .as_deref()
            .is_some_and(|location| path_is_inside(&file.path, location))
}

fn distinct_signal_count(fired: &[FiredSignal]) -> usize {
    let mut ids: Vec<u8> = fired.iter().map(|signal| signal.id).collect();
    ids.sort_unstable();
    ids.dedup();
    ids.len()
}

fn capped_sum(fired: &[FiredSignal]) -> f64 {
    let sum: f64 = fired.iter().map(|signal| signal.weight).sum();
    if sum > 1.0 {
        1.0
    } else {
        (sum * 1000.0).round() / 1000.0
    }
}

fn install_specificity(seed: &ApplicationSeed) -> usize {
    seed.install_location
        .as_deref()
        .map(|location| normalize_path(location).len())
        .unwrap_or(0)
}

fn sum_member_sizes(members: &[GroupMember]) -> (u64, u64, u64, u64) {
    let mut seen = HashSet::new();
    let mut total = 0;
    let mut config = 0;
    let mut cache = 0;
    let mut log = 0;
    for member in members {
        if let (Some(volume), Some(index)) = (&member.volume_serial, &member.file_index) {
            if !seen.insert((volume, index)) {
                continue;
            }
        }
        total += member.size_bytes;
        match member.role.as_str() {
            "config" => config += member.size_bytes,
            "cache" => cache += member.size_bytes,
            "log" => log += member.size_bytes,
            _ => {}
        }
    }
    (total, config, cache, log)
}
