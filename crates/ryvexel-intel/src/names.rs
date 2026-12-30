pub fn normalize_path(path: &str) -> String {
    let mut value = String::with_capacity(path.len());
    let mut previous_slash = false;
    for ch in path.chars() {
        let ch = if ch == '\\' { '/' } else { ch };
        if ch == '/' && previous_slash {
            continue;
        }
        previous_slash = ch == '/';
        if ch.is_ascii() {
            value.push(ch.to_ascii_lowercase());
        } else {
            value.extend(ch.to_lowercase());
        }
    }
    if value.len() > 1 && previous_slash {
        value.pop();
    }
    value
}

pub fn normalize_token(value: &str) -> String {
    value
        .chars()
        .filter(|ch| ch.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

pub fn file_stem(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && ext.len() <= 8 => stem,
        _ => name,
    }
}

pub fn path_is_inside(file_path: &str, directory: &str) -> bool {
    normalized_is_inside(&normalize_path(file_path), &normalize_path(directory))
}

pub fn normalized_is_inside(file: &str, dir: &str) -> bool {
    if dir.len() < 2 {
        return false;
    }
    file.strip_prefix(dir)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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
    token_is_specific(&a) && a == b
}

pub fn token_is_specific(token: &str) -> bool {
    token.chars().nth(3).is_some()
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
    if lower_name.ends_with(".log") || normalized.contains("/logs/") || normalized.contains("/log/")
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
