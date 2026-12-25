//! The OPDS Service's Client-side lifecycle (change `add-opds-ebook-reader`,
//! task 5.1), laid out as the Subsonic Service's is: the setup form's intents
//! in [`form`], the state mutations a replacement or a removal makes in
//! [`service`], and the worker completions that commit a setup in
//! [`service_completion`]. OPDS has no playback owner and no queue coupling, so
//! no part of it stops an item or signals an Owner.
//!
//! [`browse`] holds the Books destination's catalog browse (task 5.2).
//! [`download`] holds the book downloads, [`progress`] the reading progress
//! they open at and the `KOSync` uploads it produces, and [`reader`] the book
//! the reader has open and the positions it records.

pub(in crate::app) mod browse;
pub(in crate::app) mod download;
pub(in crate::app) mod form;
pub(in crate::app) mod progress;
pub(in crate::app) mod reader;
pub(in crate::app) mod service;
pub(in crate::app) mod service_completion;
