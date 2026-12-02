//! The Library Hero's frame (gui-hero-design-polish design D2): the one
//! layout every Hero paints — Music, Shows, Emby, Audiobooks, Podcasts,
//! Feeds, and Home. Top to bottom:
//!
//!   1. the backdrop layer — the blurred copy of the Hero's art (design D4),
//!      cover-fit behind the header band under a fade to the pane's
//!      background, when the destination passes one;
//!   2. the header band — the title and the fact pills row, with the
//!      favourite heart on its right when the item supports favourites;
//!   3. the detail block — the artwork box (inset frame)
//!      and, beside it, the picked item's eyebrow, name, block pills, action
//!      row, and labelled fact rows;
//!   4. the bands, each under a titled section header with a rule — the
//!      Overview (when the item has one), the Cast (when the item has cast),
//!      and, when the body's heading carries a title, the body's list band.
//!
//! The frame takes the neutral `GuiHeroFrame` and the level's intent sinks,
//! never rsx (invariant 38 rule 4): it paints the header band, the heart, the
//! detail block, and the sections itself, the actions row through CONTROL
//! BASE and the body through WORKSPACE. A destination supplies the frame and
//! never restates the layout, so a fix here lands in all of them.
//!
//! `attr` names the destination's own attributes: the Music Hero's are
//! `data-library-hero-*` (`attr` empty) and the Shows Hero's are
//! `data-library-shows-hero-*`, so a destination's tests keep their hooks.

use dioxus_native::prelude::*;

use crate::art::GuiArtRef;
use crate::art::backdrop::BACKDROP_HEIGHT;
use crate::art::backdrop::{BackdropStyle, baked_width};
use crate::art::backdrop_from_art;
use crate::bridge::frame::hero::{GuiHeroBodyFrame, GuiHeroFrame};
use crate::bridge::frame::library::GuiArtShapeFrame;
use crate::bridge::frame::list::{GuiListHeadingFrame, GuiListId};
use crate::bridge::intent::{GuiHeroAct, GuiListIntent};
use crate::window::components::art_image::ArtImage;
use crate::window::components::hero::detail::LibraryHeroDetail;
use crate::window::components::hero::heart::HeroHeart;
use crate::window::components::hero::pills::LibraryHeroPills;
use crate::window::components::hero::section::{HeroSectionContent, LibraryHeroSection};
use crate::window::components::library_attr::library_attr;
use crate::window::components::list::WorkspaceView;

/// The header band's backdrop (design D4): the shared art-to-backdrop mapping
/// over the Hero's own art, `None` while the art is absent, still loading, or
/// the bundled placeholder. The frame cannot carry it: the bake's width is the
/// pane's, which only the window knows.
pub(in crate::window::components::hero) fn hero_backdrop(
    art: Option<&GuiArtRef>,
    style: BackdropStyle,
) -> Option<GuiArtRef> {
    let pane =
        try_consume_context::<HeroPaneWidth>().map_or(FALLBACK_PANE_WIDTH, |pane| *pane.0.read());
    let width = baked_width(pane);
    art.and_then(|art| backdrop_from_art(art, width, style))
        .map(|src| GuiArtRef::Image { src })
}

/// The backdrop's style from the artwork box the frame reserves: a square item
/// — an album, an artist — takes the music mapping, and every other shape the
/// video one (the Favourites Hero's rule, made the level's).
fn backdrop_style(shape: GuiArtShapeFrame) -> BackdropStyle {
    match shape {
        GuiArtShapeFrame::Square => BackdropStyle::Music,
        GuiArtShapeFrame::Landscape | GuiArtShapeFrame::Portrait => BackdropStyle::Video,
    }
}

/// The body band's section title (design D5): the body list's own heading, or
/// `None` while the body carries no titled band — then the body paints bare,
/// as an untitled list band does.
fn body_title(heading: &GuiListHeadingFrame) -> Option<String> {
    match heading {
        GuiListHeadingFrame::Title(title) if !title.is_empty() => Some(title.clone()),
        _ => None,
    }
}

/// The props of the frame (the `LibraryHeroFrame` props, in order).
#[derive(Props, Clone, PartialEq)]
pub(in crate::window::components::hero) struct LibraryHeroFrameProps {
    /// The destination's attribute prefix: empty for Music, `shows` for
    /// Shows.
    pub attr: &'static str,
    /// The root's own attribute, the hook the panel's tests take.
    pub root: &'static str,
    /// The Hero's facts: the header band, the detail block, the artwork, the
    /// overview, the cast, the actions, the heart, and the body.
    pub frame: GuiHeroFrame,
    /// The list the Hero paints for: the identity the More actions menu's open
    /// fact is keyed by (design D11).
    pub list: GuiListId,
    /// The level's intent sink: every press goes back as one `GuiHeroAct`.
    pub send: Callback<GuiHeroAct>,
    /// The body band's sink: a body act carries the body list's own identity
    /// (design D7).
    pub body_send: Callback<GuiListIntent>,
    /// The artwork box's placeholder while no art is carried.
    #[props(default)]
    pub art_placeholder: Option<String>,
}

impl std::fmt::Debug for LibraryHeroFrameProps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LibraryHeroFrameProps")
            .field("attr", &self.attr)
            .field("root", &self.root)
            .field("frame", &self.frame)
            .field("list", &self.list)
            .finish_non_exhaustive()
    }
}

/// The attribute name of one part of the destination's Hero (the former client
/// `own` helper): the destination's prefix sits before the shared `hero`
/// segment, and Music's empty prefix names the shared hooks.
#[must_use]
pub(in crate::window::components::hero) fn own(attr: &'static str, part: &str) -> &'static str {
    let prefix = if attr.is_empty() {
        "hero".to_owned()
    } else {
        format!("{attr}-hero")
    };
    // The name interns through [`library_attr`], so each distinct name is
    // built once and the per-render lookup key drops.
    library_attr(&prefix, part)
}

/// The Hero title's size, in CSS pixels (user request 2026-12-02): the app
/// heading size, shared with the top bar's tabs and the Settings title.
const HERO_TITLE_PX: f32 = 14.0;

/// The Hero's heading look (user request 2026-11-24, revised 2026-11-25): the
/// queue now-playing block's bold mono face, so a Hero's title and the name
/// line under it read as one heading. Both keep their own case: the capitals
/// read too loud, so no `text-transform` applies.
const HERO_HEADING_STYLE: &str = "margin: 0; font-family: var(--font-mono); font-weight: 400; letter-spacing: 0.14em; color: var(--canvas-heading);";

/// The pane's painted width in CSS pixels, provided by the Library panel: the
/// Heroes bake the backdrop at the next 200 px step above it.
#[derive(Debug, Clone, Copy)]
pub struct HeroPaneWidth(pub Signal<f32>);

/// The pane width a Hero assumes while no panel provides one.
pub(in crate::window::components::hero) const FALLBACK_PANE_WIDTH: f32 = 1200.0;

/// The header band's title (user request 2026-11-29): a plain heading, or a
/// link whose press sends [`GuiHeroAct::Title`], so the core opens the item's
/// place in its library. Only a frame whose `title_link` is set paints the
/// link; every other Hero's title stays plain text.
fn title_line(attr: &'static str, title: &str, link: bool, send: Callback<GuiHeroAct>) -> Element {
    let attrs = vec![Attribute::new(own(attr, "title"), "", None, false)];
    let style = format!("{HERO_HEADING_STYLE} font-size: {HERO_TITLE_PX}px;");
    if link {
        rsx! {
            button {
                "type": "button",
                class: "hover:underline",
                style: "{style} background: none; border: 0; padding: 0; text-align: left; cursor: pointer; text-decoration-thickness: 1px; text-underline-offset: 4px;",
                onclick: move |_| send.call(GuiHeroAct::Title),
                ..attrs,
                "{title}"
            }
        }
    } else {
        rsx! {
            h1 {
                style: "{style}",
                ..attrs,
                "{title}"
            }
        }
    }
}

/// The Library Hero's frame:
/// the backdrop behind the header band, the detail block with the artwork and the
/// picked item's text, and the body's bands under their sections.
#[component]
pub(in crate::window::components::hero) fn LibraryHeroFrame(
    props: LibraryHeroFrameProps,
) -> Element {
    let LibraryHeroFrameProps {
        attr,
        root,
        frame,
        list,
        send,
        body_send,
        art_placeholder,
    } = props;

    let root_attrs = vec![Attribute::new(root, "", None, false)];
    let title = title_line(
        attr,
        frame.header.title.as_str(),
        frame.header.title_link,
        send,
    );
    let backdrop = hero_backdrop(frame.art.as_ref(), backdrop_style(frame.art_shape));

    // The heart (design D5): the header band's one action, present exactly
    // while the frame carries the favourite's facts. The toggle names the new
    // state, and the act carries it.
    let heart = frame.favourite.as_ref().map(|favourite| {
        let favourite_state = favourite.favourite;
        rsx! {
            HeroHeart {
                favourite: favourite_state,
                on_toggle: Callback::new(move |favourite: bool| {
                    send.call(GuiHeroAct::SetFavourite(favourite));
                }),
            }
        }
    });

    // The body band (design D5): a WORKSPACE list while the frame carries one,
    // and nothing while the Hero paints no body. The band paints under its
    // section header while the body's heading carries a title, and bare while
    // it carries none.
    let body_band = match &frame.body {
        GuiHeroBodyFrame::None => None,
        GuiHeroBodyFrame::Workspace(body_frame) => Some(body_frame),
    }
    .map(|body_frame| match body_title(&body_frame.header.heading) {
        Some(title) => rsx! {
            LibraryHeroSection {
                attr,
                hook: "list",
                title,
                content: HeroSectionContent::Body {
                    frame: body_frame.clone(),
                    send: body_send,
                },
            }
        },
        None => rsx! {
            WorkspaceView { frame: body_frame.clone(), send: body_send }
        },
    });

    let art_title = frame.header.title.clone();

    rsx! {
        div {
            class: "relative",
            ..root_attrs,
            // The blurred-artwork backdrop (design D4): one opaque image the core
            // baked, pinned to the top of the scrolling content at the pane's
            // width, so it scrolls away with the Hero. It paints nothing while
            // the core bakes it.
            if let Some(backdrop) = backdrop.filter(|backdrop| backdrop.src().is_some()) {
                div {
                    class: "absolute",
                    style: "left: 0; top: 0; width: 100%; height: {BACKDROP_HEIGHT}px; overflow: hidden;",
                    ..vec![Attribute::new(own(attr, "backdrop"), "", None, false)],
                    ArtImage {
                        art: Some(backdrop),
                        alt: String::new(),
                        uncapped: true,
                        class: "block".to_owned(),
                        style: format!("width: 100%; height: {BACKDROP_HEIGHT}px; object-fit: cover;"),
                    }
                }
            }
            div {
                class: "relative flex flex-col",
                style: "padding: 28px 32px; gap: 28px;",
            div {
                class: "relative flex items-end justify-between",
                style: "gap: 24px; padding-bottom: 8px;",
                div {
                    class: "relative flex min-w-0 flex-col",
                    style: "gap: 6px;",
                    { title }
                    if !frame.header.pills.is_empty() {
                        LibraryHeroPills { attr, hook: "pills", pills: frame.header.pills.clone() }
                    }
                }
                if let Some(heart) = heart {
                    div {
                        class: "flex flex-none items-start",
                        { heart }
                    }
                }
            }
            LibraryHeroDetail {
                attr,
                block_attr: own(attr, "block"),
                block: frame.detail.clone(),
                art_shape: frame.art_shape,
                art: frame.art.clone(),
                art_title,
                art_placeholder,
                actions: frame.actions.clone(),
                menu: frame.menu.clone(),
                list: list.clone(),
                send,
            }
            if let Some(overview) = frame.overview.as_ref().filter(|overview| !overview.is_empty()) {
                LibraryHeroSection {
                    attr,
                    hook: "overview",
                    title: "Overview".to_owned(),
                    content: HeroSectionContent::Overview(overview.clone()),
                }
            }
            if !frame.cast.is_empty() {
                LibraryHeroSection {
                    attr,
                    hook: "cast",
                    title: "Cast & Crew".to_owned(),
                    content: HeroSectionContent::Cast(frame.cast.clone()),
                }
            }
            if let Some(body_band) = body_band {
                { body_band }
            }
            }
        }
    }
}
