pub fn hash_match_wording(source: &str) -> String {
    format!("Match with a local indicator from {source}.")
}

pub fn heuristic_wording() -> String {
    "Suspicious indicator.".into()
}

pub fn wording_claims_confirmation(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    [
        "virus detected",
        "computer infected",
        "threat confirmed",
        "confirmed virus",
        "malware confirmed",
    ]
    .iter()
    .any(|phrase| lower.contains(phrase))
}
