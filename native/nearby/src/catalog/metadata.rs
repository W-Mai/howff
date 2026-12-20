use std::path::PathBuf;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Metadata {
    pub name: String,
    pub image: Option<PathBuf>,
}

/// Catalog entries without metadata carry the filename. An advertised title
/// outranks that fallback, but never overrides a local display name.
pub(crate) fn game_title(path: &std::path::Path, local: &str, advertised: &str) -> String {
    let local = local.trim();
    let is_filename = [path.file_name(), path.file_stem()]
        .into_iter()
        .flatten()
        .any(|part| part == local);
    let title = if !local.is_empty() && !is_filename {
        local
    } else if !advertised.trim().is_empty() {
        advertised.trim()
    } else if !local.is_empty() {
        local
    } else {
        path.file_stem().and_then(|s| s.to_str()).unwrap_or("游戏")
    };
    crate::flow::label(title)
}
