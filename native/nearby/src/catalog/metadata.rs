use std::path::PathBuf;

#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Metadata {
    pub name: String,
    pub image: Option<PathBuf>,
}

pub(super) fn is_display_name(path: &std::path::Path, name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && [path.file_name(), path.file_stem()]
            .into_iter()
            .flatten()
            .all(|part| part != name)
}

/// Catalog entries without metadata carry the filename. An advertised title
/// outranks that fallback, but never overrides a local display name.
pub(crate) fn game_title(path: &std::path::Path, local: &str, advertised: &str) -> String {
    let local = local.trim();
    let title = if is_display_name(path, local) {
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
