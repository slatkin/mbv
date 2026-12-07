//! The Subsonic Service's Client-side lifecycle (change `add-subsonic-service`,
//! design D9), laid out as the Audiobookshelf Service's is: the setup form's
//! intents in [`form`], the state mutations a replacement or a removal makes in
//! [`service`], and the worker completions that commit a setup in
//! [`service_completion`].

pub(in crate::app) mod form;
pub(in crate::app) mod service;
pub(in crate::app) mod service_completion;
