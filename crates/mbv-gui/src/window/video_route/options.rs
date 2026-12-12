//! The run's options as core options (`add-gui-inline-video` design D3): the
//! Owner's `spawn_args` list, the same list the child host starts `mpv` with,
//! so the two hosts cannot drift, plus the options the window's own core needs.

use super::RouteError;

/// The options the window adds after the Owner's (design D3). `vo=libmpv` keeps
/// the core off a window of its own, the OSC never shows, and the terminal stays
/// silent. `vo` is set again as a property after `mpv_initialize`, because a
/// user `mpv.conf` loads at init and can name another `vo`.
///
/// `video-timing-offset=0` is the window's own addition: mpv would otherwise
/// hold `mpv_render_context_render` until a frame's display time, and that call
/// runs on the main thread. The design asks for
/// `MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME = 0` there, a per-render parameter
/// libmpv2 7.0.1 does not pass; mpv's documented equivalent is this option.
const WINDOW_OPTIONS: [(&str, &str); 4] = [
    ("vo", "libmpv"),
    ("script-opts-append", "osc-visibility=never"),
    ("terminal", "no"),
    ("video-timing-offset", "0"),
];

/// The core options for the run's `spawn_args` list (design D3).
///
/// Each `--name=value` becomes `(name, value)`, each `--no-name` becomes
/// `(name, "no")`, and the window's own options follow. An entry in neither
/// form is refused with the entry named, so an option the conversion does not
/// cover fails the run instead of quietly misconfiguring the core.
pub(super) fn core_options(options: &[String]) -> Result<Vec<(String, String)>, RouteError> {
    let mut pairs: Vec<(String, String)> = Vec::with_capacity(options.len() + WINDOW_OPTIONS.len());
    for option in options {
        pairs.push(pair(option)?);
    }
    pairs.extend(
        WINDOW_OPTIONS
            .iter()
            .map(|(name, value)| ((*name).to_owned(), (*value).to_owned())),
    );
    Ok(pairs)
}

/// One `spawn_args` entry as a core option (design D3).
fn pair(option: &str) -> Result<(String, String), RouteError> {
    let Some(body) = option.strip_prefix("--") else {
        return Err(RouteError::new(format!(
            "the run's option '{option}' is not an mpv option"
        )));
    };
    if let Some((name, value)) = body.split_once('=') {
        return Ok((name.to_owned(), value.to_owned()));
    }
    match body.strip_prefix("no-") {
        Some(name) => Ok((name.to_owned(), "no".to_owned())),
        None => Err(RouteError::new(format!(
            "the run's option '{option}' names no value"
        ))),
    }
}

#[cfg(test)]
mod tests;
