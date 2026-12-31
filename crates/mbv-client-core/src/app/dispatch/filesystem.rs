//! The Filesystem Service's Client-side lifecycle (change
//! `add-filesystem-service`, design D3), laid out as the Subsonic Service's is:
//! the folder read the launch and every enable issue, the answer it applies, and
//! the local-Owner signal a toggle sends live in [`service`]; the Settings
//! page's folder add and remove intents live in [`folders`], and its Library
//! layout pick's write in [`layout`].

pub(in crate::app) mod folders;
pub(in crate::app) mod layout;
pub(in crate::app) mod service;
