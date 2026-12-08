//! The window's one list drag (`gui-native-drag-and-drop` design D1, D4): the
//! session the window root provides, the targets a list registers with it, and
//! the resolution of a pointer against them, so the Library, Workspace, Queue,
//! and Snapcast row drags share one hover rule, one preview, and one capture
//! site.
//!
//! [`resolve`] is the part that reads no signal and paints nothing: a target's
//! visible box, its row boxes, and the pure functions that turn a pointer's
//! content y into the position a drop would land at (design D5) and into
//! whether that position changes anything (design D6). The session that keeps
//! the payload, the hover, the registry, and the paint is design D1's
//! `ListDragSession`.

pub mod resolve;
