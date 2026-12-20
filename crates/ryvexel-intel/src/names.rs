pub fn normalize_path(path: &str) -> String {
    let mut value = path.replace('\\', "/");
    while value.contains("//") {
        value = value.replace("//", "/");
    }
    if value.len() > 1 {
        value = value.trim_end_matches('/').to_string();
    }
    value.to_ascii_lowercase()
}

pub fn normalize_token(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect()
}

pub fn file_stem(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 8 => stem,
        _ => name,
    }
}

pub fn path_is_inside(file_path: &str, directory: &str) -> bool {
    let file = normalize_path(file_path);
    let dir = normalize_path(directory);
    if dir.len() < 2 {
        return false;
    }
    file == dir || file.starts_with(&format!("{dir}/"))
}

pub fn parent_directory(path: &str) -> Option<String> {
    let normalized = path.replace('\\', "/");
    let trimmed = normalized.trim_end_matches('/');
    let (parent, _) = trimmed.rsplit_once('/')?;
    if parent.is_empty() {
        Some("/".into())
    } else {
        Some(parent.to_string())
    }
}

pub fn path_components(path: &str) -> Vec<String> {
    normalize_path(path)
        .split('/')
        .filter(|part| !part.is_empty() && *part != "." && !part.ends_with(':'))
        .map(ToOwned::to_owned)
        .collect()
}

pub fn names_match(left: &str, right: &str) -> bool {
    let a = normalize_token(left);
    let b = normalize_token(right);
    a.len() >= 4 && a == b
}

pub fn content_contains_path(content: &str, path: &str) -> bool {
    let needle = normalize_path(path);
    if needle.len() < 4 {
        return false;
    }
    let haystack = normalize_path(content);
    haystack.contains(&needle)
}

pub fn identifier_is_specific(value: &str) -> bool {
    let trimmed = value.trim();
    if trimmed.len() < 8 {
        return false;
    }
    let guid = trimmed.trim_matches(|ch| ch == '{' || ch == '}');
    if guid.len() == 36 && guid.chars().filter(|ch| *ch == '-').count() == 4 {
        return true;
    }
    trimmed.contains('.') || trimmed.len() >= 12
}

pub fn content_contains_identifier(content: &str, identifier: &str) -> bool {
    if !identifier_is_specific(identifier) {
        return false;
    }
    content
        .to_ascii_lowercase()
        .contains(&identifier.trim().to_ascii_lowercase())
}

pub fn is_config_name(name: &str) -> bool {
    matches!(
        name.rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .as_deref(),
        Some("ini" | "json" | "xml" | "cfg" | "conf" | "yaml" | "yml" | "toml" | "config")
    )
}

pub fn classify_role(path: &str, name: &str) -> &'static str {
    let normalized = normalize_path(path);
    let lower_name = name.to_ascii_lowercase();
    if is_config_name(name) {
        return "config";
    }
    if lower_name.ends_with(".log")
        || normalized.contains("/logs/")
        || normalized.contains("/log/")
    {
        return "log";
    }
    if normalized.contains("/cache/")
        || normalized.contains("/caches/")
        || normalized.contains("/temp/")
        || normalized.contains("/tmp/")
    {
        return "cache";
    }
    if lower_name.ends_with(".exe") || lower_name.ends_with(".dll") {
        return "main";
    }
    "other"
}
