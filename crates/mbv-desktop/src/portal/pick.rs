//! The bus side of the folder picker (change `add-filesystem-service`, design
//! D9), compiled out of test builds: no test opens a session-bus connection to
//! a portal.
//!
//! One blocking call runs a current-thread `tokio` runtime, as the `BlueZ`
//! watcher and the MPRIS publisher do, so a Client runs it on a thread off the
//! frame and sends the answer back as one message.

use std::collections::HashMap;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::{SystemTime, UNIX_EPOCH};

use zbus::export::futures_core::Stream;
use zbus::message::Message;
use zbus::{Connection, MatchRule, MessageStream, OwnedMatchRule, OwnedObjectPath, OwnedVariant};

use super::{PortalError, picked_folder, request_path};

/// The service the desktop portal is exported under.
const PORTAL: &str = "org.freedesktop.portal.Desktop";

/// The portal's own object, which holds the file chooser and the request
/// interfaces.
const PORTAL_PATH: &str = "/org/freedesktop/portal/desktop";

/// The interface that opens a file chooser.
const FILE_CHOOSER: &str = "org.freedesktop.portal.FileChooser";

/// The interface that carries the answer of one request.
const REQUEST: &str = "org.freedesktop.portal.Request";

/// Pick one folder through the desktop portal, blocking until the user
/// answers: the folder, or no folder when the user cancelled.
///
/// The folder is an absolute path: the portal answers a `file://` URI, which
/// the response mapping decodes. No portal on the bus, and an answer the picker
/// cannot use, are [`PortalError`].
pub fn pick_folder(title: &str) -> Result<Option<PathBuf>, PortalError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| PortalError::Unavailable(error.to_string()))?;
    runtime.block_on(open_folder(title))
}

/// Ask the portal for a folder and wait for the answer on its request object,
/// by the portal's Request convention: this side names the request object's
/// path from its own bus name and a handle token it picks, subscribes there,
/// and only then calls `OpenFile` — so a user who answers at once loses
/// nothing.
async fn open_folder(title: &str) -> Result<Option<PathBuf>, PortalError> {
    let connection = Connection::session().await?;
    let Some(sender) = connection.unique_name() else {
        return Err(PortalError::Unavailable(
            "the session bus named the picker no unique name".to_owned(),
        ));
    };
    let handle_token = handle_token();
    let request = request_path(sender.as_str(), &handle_token);
    let mut responses =
        MessageStream::for_match_rule(response_rule(&request)?, &connection, None).await?;
    let answered = open_file(&connection, title, &handle_token).await?;
    if answered.as_str() != request {
        // A portal that reads no handle token answers on a path of its own. The
        // stream moves to the path it named, and an answer it emitted before
        // that subscription existed is lost: the price of a broken convention.
        responses =
            MessageStream::for_match_rule(response_rule(&answered)?, &connection, None).await?;
    }
    let Some(message) = next_message(&mut responses).await else {
        return Err(PortalError::Unavailable(
            "the portal ended its answer stream".to_owned(),
        ));
    };
    let (response, results) = message?
        .body()
        .deserialize::<(u32, HashMap<String, OwnedVariant>)>()?;
    picked_folder(response, &uris(&results))
}

/// Call `FileChooser.OpenFile` for a directory chooser, and answer the request
/// object path the portal says the answer arrives on: the derived one, unless
/// the portal ignored `handle_token`.
async fn open_file(
    connection: &Connection,
    title: &str,
    handle_token: &str,
) -> Result<OwnedObjectPath, PortalError> {
    let mut options: HashMap<String, zbus::Variant<'_>> = HashMap::new();
    options.insert("directory".to_owned(), zbus::Variant::Bool(true));
    options.insert("modal".to_owned(), zbus::Variant::Bool(true));
    options.insert(
        "handle_token".to_owned(),
        zbus::Variant::Str(handle_token.into()),
    );
    // An empty parent window names no toplevel for the dialog to stay on.
    let reply = connection
        .call_method(
            Some(PORTAL),
            PORTAL_PATH,
            Some(FILE_CHOOSER),
            "OpenFile",
            &("", title, options),
        )
        .await?;
    Ok(reply.body().deserialize()?)
}

/// The handle token this pick's request object is named by: the process and the
/// clock, so no second pick in this process derives the same path, and only the
/// object path's own characters.
fn handle_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    format!("mbv_{}_{nanos}", std::process::id())
}

/// The one match rule that selects `request`'s answer: the portal emits
/// `Response` on the object path derived for the call.
fn response_rule(request: &str) -> zbus::Result<OwnedMatchRule> {
    Ok(MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)
        .interface(REQUEST)
        .member("Response")
        .path(request)
        .build()?
        .into())
}

/// The URIs a `Response` results map answers, or none when it names none.
fn uris(results: &HashMap<String, OwnedVariant>) -> Vec<String> {
    results
        .get("uris")
        .and_then(|value| Vec::<String>::try_from(value.clone()).ok())
        .unwrap_or_default()
}

/// Wait for the next bus message, or `None` when the bus closed.
async fn next_message(stream: &mut MessageStream) -> Option<zbus::Result<Message>> {
    std::future::poll_fn(|context| Pin::new(&mut *stream).poll_next(context)).await
}

/// A bus failure is the portal not answering: `zbus` reports a missing portal,
/// a failed call, and an unreadable answer the same way here.
impl From<zbus::Error> for PortalError {
    fn from(error: zbus::Error) -> Self {
        Self::Unavailable(error.to_string())
    }
}
