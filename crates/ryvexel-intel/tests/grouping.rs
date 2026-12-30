use ryvexel_intel::{
    collect_observations, group_files, platform_availability, ApplicationSeed, FileObservation,
    GroupingInput, PeMetadata, SignalAvailability, WalkedFile, GROUP_THRESHOLD,
};
use std::fs;
use tempfile::tempdir;

fn available_all() -> SignalAvailability {
    SignalAvailability {
        app_name: true,
        publisher: true,
        digital_signature: true,
        pe_metadata: true,
        uninstall_registry: true,
        known_directories: true,
        process_links: true,
        executable_references: true,
        config_files: true,
        internal_identifiers: true,
        notes: Vec::new(),
    }
}

fn linux_like() -> SignalAvailability {
    platform_availability(true)
}

fn wot_seed(install: &str) -> ApplicationSeed {
    ApplicationSeed {
        id: "wot".into(),
        name: "World of Tanks".into(),
        publisher: Some("Wargaming.net".into()),
        install_location: Some(install.into()),
        uninstall_key: Some("Wargaming.net_WorldOfTanks".into()),
        package_family_name: None,
        product_guid: Some("{A1B2C3D4-E5F6-7890-ABCD-EF1234567890}".into()),
        display_icon_path: None,
        uninstall_executable: None,
        known_directories: vec![install.into()],
        process_image_paths: Vec::new(),
        executable_references: Vec::new(),
    }
}

fn file(path: &str, size: u64) -> FileObservation {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();
    FileObservation {
        path: path.into(),
        name,
        size_bytes: size,
        volume_serial: Some("vol".into()),
        file_index: Some(path.into()),
        publisher: None,
        signature_verified: None,
        signature_publisher: None,
        pe: None,
        config_text: None,
    }
}

fn group(
    seeds: Vec<ApplicationSeed>,
    files: Vec<FileObservation>,
    availability: SignalAvailability,
) -> ryvexel_intel::GroupingResult {
    group_files(&GroupingInput {
        applications: seeds,
        files,
        availability,
    })
}

#[test]
fn threshold_is_fixed() {
    assert_eq!(GROUP_THRESHOLD, 0.55);
}

#[test]
fn name_match_alone_does_not_merge_files() {
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![
            file("/other/World_of_Tanks/readme.txt", 12),
            file("/notes/WorldOfTanks.exe", 40),
        ],
        available_all(),
    );
    assert!(
        result.groups.is_empty(),
        "name-only files must not form a group: {:?}",
        result.groups
    );
    assert!(result
        .possible_links
        .iter()
        .any(|link| link.reason.contains("name match alone")));
}

#[test]
fn folder_name_match_without_install_location_does_not_group() {
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    seed.uninstall_key = None;
    seed.product_guid = None;
    let result = group(
        vec![seed],
        vec![file("/home/user/World_of_Tanks/data.bin", 8)],
        available_all(),
    );
    assert!(result.groups.is_empty());
}

#[test]
fn publisher_folder_alone_does_not_group() {
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    seed.uninstall_key = None;
    seed.product_guid = None;
    let result = group(
        vec![seed],
        vec![file("/users/me/AppData/Wargaming.net/cache.bin", 20)],
        available_all(),
    );
    assert!(result.groups.is_empty());
}

#[test]
fn uninstall_install_location_groups_files_inside_it() {
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![
            file("/games/World_of_Tanks/WorldOfTanks.exe", 100),
            file("/games/World_of_Tanks/data/pack.bin", 50),
            file("/elsewhere/World_of_Tanks/readme.txt", 9),
        ],
        available_all(),
    );
    assert_eq!(result.groups.len(), 1);
    let paths: Vec<_> = result.groups[0]
        .members
        .iter()
        .map(|member| member.path.as_str())
        .collect();
    assert!(paths.contains(&"/games/World_of_Tanks/WorldOfTanks.exe"));
    assert!(paths.contains(&"/games/World_of_Tanks/data/pack.bin"));
    assert!(!paths.contains(&"/elsewhere/World_of_Tanks/readme.txt"));
    assert_eq!(result.groups[0].total_bytes, 150);
}

#[test]
fn two_independent_signals_can_include_a_config_outside_install_dir() {
    let mut config = file(
        "/users/me/AppData/Wargaming.net/World_of_Tanks/prefs.ini",
        24,
    );
    config.config_text = Some("install=C:\\Games\\World_of_Tanks\n".into());
    let mut seed = wot_seed("C:\\Games\\World_of_Tanks");
    seed.known_directories.clear();
    let result = group(vec![seed], vec![config], available_all());
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].members.len(), 1);
    assert_eq!(result.groups[0].config_bytes, 24);
}

#[test]
fn config_word_alone_does_not_group() {
    let mut config = file("/tmp/random.ini", 10);
    config.config_text = Some("title=World of Tanks notes\n".into());
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![config],
        available_all(),
    );
    assert!(result.groups.is_empty());
}

#[test]
fn verified_signature_with_install_path_is_strong() {
    let mut exe = file("/games/World_of_Tanks/game.exe", 80);
    exe.signature_verified = Some(true);
    exe.signature_publisher = Some("Wargaming.net".into());
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![exe],
        available_all(),
    );
    assert_eq!(result.groups.len(), 1);
}

#[test]
fn different_signature_publisher_forbids_the_link() {
    let mut exe = file("/games/World_of_Tanks/game.exe", 80);
    exe.signature_verified = Some(true);
    exe.signature_publisher = Some("Other Publisher".into());
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![exe],
        available_all(),
    );
    assert!(result.groups.is_empty());
}

#[test]
fn pe_metadata_and_publisher_below_or_at_rule_are_evaluated() {
    let mut exe = file("/opt/tools/helper.exe", 16);
    exe.pe = Some(PeMetadata {
        product_name: Some("World of Tanks".into()),
        company_name: Some("Wargaming.net".into()),
        original_filename: Some("helper.exe".into()),
        internal_name: None,
    });
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    seed.uninstall_key = None;
    seed.product_guid = None;
    let result = group(vec![seed], vec![exe], available_all());
    // PE 0.28 + publisher 0.22 = 0.50, below 0.55, so the pair is not enough.
    assert!(result.groups.is_empty());
}

#[test]
fn internal_identifier_is_strong_when_specific() {
    let mut config = file("/var/data/settings.xml", 18);
    config.config_text = Some("package={A1B2C3D4-E5F6-7890-ABCD-EF1234567890}".into());
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    let result = group(vec![seed], vec![config], available_all());
    assert_eq!(result.groups.len(), 1);
}

#[test]
fn short_identifier_substring_does_not_group() {
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    seed.product_guid = None;
    seed.uninstall_key = Some("WOT".into());
    let result = group(
        vec![seed],
        vec![file("/tmp/WOT-notes.txt", 4)],
        available_all(),
    );
    assert!(result.groups.is_empty());
}

#[test]
fn executable_reference_groups_that_file_only() {
    let mut seed = wot_seed("/games/World_of_Tanks");
    seed.install_location = None;
    seed.known_directories.clear();
    seed.uninstall_key = None;
    seed.product_guid = None;
    seed.executable_references = vec!["/opt/startup/WorldOfTanks.exe".into()];
    let result = group(
        vec![seed],
        vec![
            file("/opt/startup/WorldOfTanks.exe", 30),
            file("/opt/startup/readme.txt", 5),
        ],
        available_all(),
    );
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].members.len(), 1);
    assert_eq!(
        result.groups[0].members[0].path,
        "/opt/startup/WorldOfTanks.exe"
    );
}

#[test]
fn hard_links_do_not_increase_group_size_twice() {
    let mut first = file("/games/World_of_Tanks/a.bin", 40);
    let mut second = file("/games/World_of_Tanks/b.bin", 40);
    first.volume_serial = Some("1".into());
    first.file_index = Some("99".into());
    second.volume_serial = Some("1".into());
    second.file_index = Some("99".into());
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![first, second],
        available_all(),
    );
    assert_eq!(result.groups[0].members.len(), 2);
    assert_eq!(result.groups[0].total_bytes, 40);
}

#[test]
fn files_below_threshold_are_not_added_to_card_totals() {
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![
            file("/games/World_of_Tanks/game.exe", 10),
            file("/elsewhere/WorldOfTanks.exe", 999),
        ],
        available_all(),
    );
    assert_eq!(result.groups[0].total_bytes, 10);
    assert!(result
        .possible_links
        .iter()
        .any(|link| link.path == "/elsewhere/WorldOfTanks.exe"));
}

#[test]
fn linux_availability_marks_windows_sources_unavailable() {
    let availability = linux_like();
    assert!(!availability.digital_signature);
    assert!(!availability.process_links);
    assert!(!availability.executable_references);
    assert!(!availability.pe_metadata);
    let result = group(
        vec![wot_seed("/games/World_of_Tanks")],
        vec![file("/games/World_of_Tanks/game.exe", 11)],
        availability,
    );
    assert_eq!(result.groups.len(), 1);
    assert!(result
        .unavailable_signals
        .iter()
        .any(|name| name == "digitalSignature"));
}

#[test]
fn empty_application_records_do_not_cluster_by_name() {
    let result = group(
        Vec::new(),
        vec![
            file("/a/World_of_Tanks/one.txt", 3),
            file("/b/World_of_Tanks/two.txt", 4),
        ],
        platform_availability(false),
    );
    assert!(result.groups.is_empty());
    assert!(result.notes.iter().any(|note| note.contains("name alone")));
}

#[test]
fn collect_reads_real_config_and_ignores_binary() {
    let dir = tempdir().unwrap();
    let config_path = dir.path().join("prefs.ini");
    fs::write(&config_path, "root=/games/World_of_Tanks\n").unwrap();
    let binary_path = dir.path().join("blob.cfg");
    fs::write(&binary_path, b"abc\0def").unwrap();
    let observations = collect_observations(&[
        WalkedFile {
            path: config_path.to_string_lossy().into_owned(),
            name: "prefs.ini".into(),
            size_bytes: 28,
            volume_serial: Some("1".into()),
            file_index: Some("2".into()),
            publisher: None,
            pe: None,
        },
        WalkedFile {
            path: binary_path.to_string_lossy().into_owned(),
            name: "blob.cfg".into(),
            size_bytes: 7,
            volume_serial: Some("1".into()),
            file_index: Some("3".into()),
            publisher: None,
            pe: None,
        },
    ]);
    assert!(observations[0]
        .config_text
        .as_deref()
        .unwrap()
        .contains("/games/World_of_Tanks"));
    assert!(observations[1].config_text.is_none());
}

#[test]
fn multi_version_same_app_keeps_separate_install_roots() {
    let v1 = "/games/World_of_Tanks_1.0";
    let v2 = "/games/World_of_Tanks_2.0";
    let seed_v1 = ApplicationSeed {
        id: "wot-v1".into(),
        name: "World of Tanks".into(),
        publisher: Some("Wargaming.net".into()),
        install_location: Some(v1.into()),
        uninstall_key: Some("Wargaming.net_WorldOfTanks_1".into()),
        package_family_name: None,
        product_guid: Some("{11111111-1111-1111-1111-111111111111}".into()),
        display_icon_path: None,
        uninstall_executable: None,
        known_directories: vec![v1.into()],
        process_image_paths: Vec::new(),
        executable_references: Vec::new(),
    };
    let seed_v2 = ApplicationSeed {
        id: "wot-v2".into(),
        name: "World of Tanks".into(),
        publisher: Some("Wargaming.net".into()),
        install_location: Some(v2.into()),
        uninstall_key: Some("Wargaming.net_WorldOfTanks_2".into()),
        package_family_name: None,
        product_guid: Some("{22222222-2222-2222-2222-222222222222}".into()),
        display_icon_path: None,
        uninstall_executable: None,
        known_directories: vec![v2.into()],
        process_image_paths: Vec::new(),
        executable_references: Vec::new(),
    };
    let result = group(
        vec![seed_v1, seed_v2],
        vec![
            file(&format!("{v1}/WorldOfTanks.exe"), 100),
            file(&format!("{v2}/WorldOfTanks.exe"), 120),
            file("/shared/libs/common.dll", 50),
        ],
        available_all(),
    );
    assert_eq!(result.groups.len(), 2);
    let v1_group = result
        .groups
        .iter()
        .find(|group| group.application_id == "wot-v1")
        .expect("v1 group");
    let v2_group = result
        .groups
        .iter()
        .find(|group| group.application_id == "wot-v2")
        .expect("v2 group");
    assert!(v1_group
        .members
        .iter()
        .any(|member| member.path == format!("{v1}/WorldOfTanks.exe")));
    assert!(v2_group
        .members
        .iter()
        .any(|member| member.path == format!("{v2}/WorldOfTanks.exe")));
    assert!(!v1_group
        .members
        .iter()
        .any(|member| member.path.contains("World_of_Tanks_2.0")));
    assert!(!v2_group
        .members
        .iter()
        .any(|member| member.path.contains("World_of_Tanks_1.0")));
    // Shared library under neither install root is not auto-merged into both totals.
    assert!(!v1_group
        .members
        .iter()
        .any(|member| member.path == "/shared/libs/common.dll"));
    assert!(!v2_group
        .members
        .iter()
        .any(|member| member.path == "/shared/libs/common.dll"));
}

#[test]
fn contradiction_with_another_install_location_blocks_membership() {
    let other = ApplicationSeed {
        id: "other".into(),
        name: "Other App".into(),
        publisher: Some("Other".into()),
        install_location: Some("/games/World_of_Tanks/tools".into()),
        uninstall_key: None,
        package_family_name: None,
        product_guid: None,
        display_icon_path: None,
        uninstall_executable: None,
        known_directories: vec!["/games/World_of_Tanks/tools".into()],
        process_image_paths: Vec::new(),
        executable_references: Vec::new(),
    };
    let result = group(
        vec![wot_seed("/games/World_of_Tanks"), other],
        vec![file("/games/World_of_Tanks/tools/helper.exe", 7)],
        available_all(),
    );
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.groups[0].application_id, "other");
}

#[test]
fn large_inventories_group_quickly_and_honor_cancel() {
    let seeds: Vec<ApplicationSeed> = (0..200)
        .map(|i| {
            let mut seed = wot_seed(&format!("C:\\Apps\\Vendor{i}"));
            seed.id = format!("app{i}");
            seed.name = format!("Product {i}");
            seed.uninstall_key = None;
            seed.product_guid = None;
            seed
        })
        .collect();
    let mut files: Vec<FileObservation> = (0..20_000)
        .map(|i| file(&format!("C:\\Apps\\Vendor{}\\data\\f{i}.bin", i % 100), 1))
        .collect();
    files.push(file("D:\\Product 150\\notes.txt", 1));
    let input = GroupingInput { applications: seeds, files, availability: linux_like() };
    let started = std::time::Instant::now();
    let result = group_files(&input);
    assert!(started.elapsed() < std::time::Duration::from_secs(30));
    assert_eq!(result.groups.len(), 100);
    assert_eq!(result.groups[0].total_bytes, 200);
    assert_eq!(result.possible_links.len(), 1);
    let cancel = std::sync::atomic::AtomicBool::new(true);
    assert!(ryvexel_intel::group_files_cancellable(&input, &cancel).is_none());
}

#[test]
fn non_latin_names_and_paths_are_compared_in_full() {
    let mut seed = wot_seed("C:\\Программы\\Мир");
    seed.name = "Танки 2024".into();
    seed.uninstall_key = None;
    seed.product_guid = None;
    let result = group(
        vec![seed],
        vec![
            file("c:\\ПРОГРАММЫ\\мир\\data.bin", 5),
            file("D:\\Шахматы 2024\\a.txt", 1),
            file("D:\\танки_2024\\b.txt", 1),
        ],
        linux_like(),
    );
    assert_eq!(result.groups.len(), 1);
    assert_eq!(result.possible_links.len(), 1);
    assert!(result.possible_links[0].path.ends_with("b.txt"));
}
