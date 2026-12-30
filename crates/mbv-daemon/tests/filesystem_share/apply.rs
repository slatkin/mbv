//! `ShareRegistry::apply` ends the tokens and closes the listeners that its new
//! folder list and Service flag leave nothing to serve (design D7).

use mbv_daemon::ShareRegistry;

use crate::filesystem_share::scratch;

/// Contract: spec `filesystem-playback` *Shares end with the Owner, the folder,
/// or the Service* — a removed folder's tracks answer not found, on the listener
/// that the folder still listed keeps serving (row 5.4, design D7).
#[test]
fn a_removed_folders_track_answers_404() {
    let root = scratch::dir("a_removed_folders_track_answers_404");
    let removed = scratch::files(&root, 0);
    let kept = scratch::folder(&root, "kept");
    let mut registry = ShareRegistry::new(vec![removed.clone()], true);
    let listener = scratch::listen(&mut registry, &removed);
    registry.apply(vec![kept], true);
    let answer = listener.get(listener.path());
    assert_eq!(answer.status, 404);
    assert!(answer.body.is_empty(), "an ended token sends no body bytes");
}

/// Contract: spec `filesystem-playback` *The share listener opens on demand on
/// one address* — a registry that never shared a track holds no listener
/// (row 5.4, design D7).
#[test]
fn a_fresh_registry_holds_no_listener() {
    let root = scratch::dir("a_fresh_registry_holds_no_listener");
    let library = scratch::files(&root, 0);
    let registry = ShareRegistry::new(vec![library], true);
    assert!(
        scratch::holds_no_listener(&registry),
        "a registry binds no listener before its first share: {registry:?}"
    );
}

/// Contract: spec `filesystem-playback` *Shares end with the Owner, the folder,
/// or the Service* — a list with no folder ends every token and closes every
/// listener (row 5.4, design D7).
#[test]
fn applying_no_folder_closes_the_listener() {
    let root = scratch::dir("applying_no_folder_closes_the_listener");
    let library = scratch::files(&root, 0);
    let mut registry = ShareRegistry::new(vec![library.clone()], true);
    // The first share binds a listener, which the apply below must close.
    let _shared = scratch::listen(&mut registry, &library);
    registry.apply(Vec::new(), true);
    assert!(
        scratch::holds_no_listener(&registry),
        "no folder leaves no listener: {registry:?}"
    );
}
