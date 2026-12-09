//! The setup keys every Service's `[<service>]` table carries, shared by the
//! settings save and the transactional setup saves.

/// Writes the two keys both Service setups own — the `url` and the committed
/// `revision` — into an already-resolved section table. A caller that also
/// owns other keys (Subsonic's `username`) writes them itself.
pub(crate) fn write_setup_url_and_revision(
    section: &mut toml::map::Map<String, toml::Value>,
    server_url: &str,
    revision: u64,
) {
    section.insert(
        "url".to_string(),
        toml::Value::String(server_url.to_string()),
    );
    section.insert(
        "revision".to_string(),
        toml::Value::Integer(i64::try_from(revision).unwrap_or(i64::MAX)),
    );
}
