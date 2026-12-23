use super::{EmbyClient, display, parse_item};
use mbv_emby_model::{EmbyItem, UpcomingPremiere};
use serde_json::Value;

/// Maps an Upcoming DTO to a premiere. `None` when it has no `SeriesId`.
/// The DTO stores a missing index as 0, so a 0 maps to `None`.
fn premiere(item: EmbyItem) -> Option<UpcomingPremiere> {
    if item.series_id.is_empty() {
        return None;
    }
    let number = |n: i64| u32::try_from(n).ok().filter(|&n| n > 0);
    Some(UpcomingPremiere {
        series_id: mbv_ids::ItemId::new(item.series_id),
        series_name: item.series_name,
        season: number(item.parent_index_number),
        episode: number(item.index_number),
        title: item.name,
        premiere_date: item.premiere_date,
    })
}

/// `Fields` for `get_latest`. Must include every field its parser
/// (`parse_item`) reads — in particular `DateCreated`, which destination
/// Latest markers and date gutters depend on (mbv/#756).
const LATEST_FIELDS: &str = "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists,AlbumId,Overview,PremiereDate,DateCreated,ParentId,ProductionYear,Genres,Studios,ExternalUrls,People";

/// `Fields` for `get_latest_episodes`. Same `DateCreated` dependency as
/// [`LATEST_FIELDS`].
const LATEST_EPISODES_FIELDS: &str = "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,Overview,PremiereDate,DateCreated,ParentId,ProductionYear";

#[derive(Debug)]
pub struct SortedItemsParams<'a> {
    pub parent_id: &'a str,
    pub item_types: Option<&'a str>,
    pub unplayed_only: bool,
    pub start_index: usize,
    pub limit: usize,
    pub sort_by: &'a str,
    pub sort_order: &'a str,
    pub name_ge: Option<&'a str>,
    pub name_lt: Option<&'a str>,
}

impl EmbyClient {
    pub(super) fn fetch_items(
        &self,
        path: &str,
        queries: &[(&str, &str)],
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let mut req = self.get(path);
        for (k, v) in queries {
            req = req.query(k, v);
        }
        let resp: Value = req.call()?.body_mut().read_json()?;
        Ok(resp["Items"]
            .as_array()
            .map(|arr| arr.iter().map(parse_item).collect())
            .unwrap_or_default())
    }

    pub fn get_views(&self) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let views = self.get_views_classified()?;
        Ok(views)
    }

    pub fn get_views_classified(&self) -> Result<Vec<EmbyItem>, crate::EmbyFailure> {
        let vfolders: Value = self
            .get("/Library/VirtualFolders")
            .call()
            .map_err(|e| Self::service_failure("Emby views request failed", &e))?
            .body_mut()
            .read_json()
            .map_err(|e| {
                crate::EmbyFailure::unavailable(format!("Emby views response failed: {e}"))
            })?;

        let user_views: Value = self
            .get(&format!(
                "/Users/{}/Views",
                mbv_net::encode_path_segment(&self.user_id)
            ))
            .call()
            .map_err(|e| Self::service_failure("Emby user views request failed", &e))?
            .body_mut()
            .read_json()
            .map_err(|e| {
                crate::EmbyFailure::unavailable(format!("Emby user views response failed: {e}"))
            })?;

        let mut items: Vec<EmbyItem> = Vec::new();
        let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();

        if let Some(arr) = vfolders.as_array() {
            for f in arr {
                let id = f["ItemId"].as_str().unwrap_or("").to_string();
                let name = display(f["Name"].as_str().unwrap_or(""));
                let ctype = f["CollectionType"].as_str().unwrap_or("").to_string();
                seen.insert(id.clone());
                if is_unsupported_library(&ctype) {
                    continue;
                }
                items.push(EmbyItem::folder(id, name, ctype));
            }
        }

        if let Some(arr) = user_views["Items"].as_array() {
            for raw in arr {
                let id = raw["Id"].as_str().unwrap_or("").to_string();
                if !seen.contains(&id) && !is_unsupported_library(&raw_collection_type(raw)) {
                    items.push(parse_item(raw));
                }
            }
        }

        Ok(items)
    }

    pub fn get_items_sorted(
        &self,
        parent_id: &str,
        item_types: Option<&str>,
        unplayed_only: bool,
        start_index: usize,
        limit: usize,
        sort_by: &str,
        sort_order: &str,
    ) -> Result<(Vec<EmbyItem>, usize), crate::EmbyError> {
        self.get_items_sorted_ranged(&SortedItemsParams {
            parent_id,
            item_types,
            unplayed_only,
            start_index,
            limit,
            sort_by,
            sort_order,
            name_ge: None,
            name_lt: None,
        })
    }

    /// Like `get_items_sorted`, but additionally scopes the fetch to a
    /// `SortName` range via Emby's `NameStartsWithOrGreater` /
    /// `NameLessThan` filters (`name_ge`/`name_lt`, either or both
    /// optional) -- used by the letter-range pills so only the
    /// selected range is fetched from the server. Verified empirically
    /// against a live Emby server (2026-07-22): these filters key off
    /// `SortName`, not the raw display Name, matching the app's own
    /// letter-bucket header grouping (e.g. "The Harder They Come", `SortName`
    /// "Harder They Come", is included in an H-I range fetch and excluded
    /// from a T-U range fetch).
    pub fn get_items_sorted_ranged(
        &self,
        params: &SortedItemsParams<'_>,
    ) -> Result<(Vec<EmbyItem>, usize), crate::EmbyError> {
        let SortedItemsParams {
            parent_id,
            item_types,
            unplayed_only,
            start_index,
            limit,
            sort_by,
            sort_order,
            name_ge,
            name_lt,
        } = *params;
        let mut req = self.get(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)))
            .query("ParentId", parent_id)
            .query("SortBy", sort_by)
            .query("SortOrder", sort_order)
            .query("StartIndex", start_index.to_string())
            .query("Limit", limit.to_string())
            .query("Fields", "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists,ArtistItems,ProductionYear,EndDate,Overview,PremiereDate,DateCreated,ChildCount,RecursiveItemCount,Container,People,MediaStreams,Genres,Studios,ExternalUrls,ProviderIds")
            .query("EnableUserData", "true");
        if let Some(types) = item_types {
            req = req
                .query("IncludeItemTypes", types)
                .query("Recursive", "true");
        }
        if unplayed_only {
            req = req.query("Filters", "IsUnplayed");
        }
        if let Some(v) = name_ge {
            req = req.query("NameStartsWithOrGreater", v);
        }
        if let Some(v) = name_lt {
            req = req.query("NameLessThan", v);
        }
        let call_started = std::time::Instant::now();
        let resp_result = req.call();
        let call_ms = call_started.elapsed().as_millis();
        let mut resp = match resp_result {
            Ok(resp) => resp,
            Err(error) => {
                tracing::warn!(
                    name: "emby.items_sorted.request_failed",
                    target: "api",
                    parent = %parent_id,
                    item_types = ?item_types,
                    duration_ms = call_ms,
                    error = %error,
                    "sorted items request failed"
                );
                return Err(error.into());
            }
        };
        let parse_started = std::time::Instant::now();
        let resp: Value = resp.body_mut().read_json()?;
        let total =
            usize::try_from(resp["TotalRecordCount"].as_u64().unwrap_or(0)).unwrap_or(usize::MAX);
        let items: Vec<EmbyItem> = resp["Items"]
            .as_array()
            .map(|arr| arr.iter().map(parse_item).collect())
            .unwrap_or_default();
        let parse_ms = parse_started.elapsed().as_millis();
        tracing::info!(
            name: "emby.items_sorted.loaded",
            target: "api",
            parent = %parent_id,
            item_types = ?item_types,
            start_index,
            limit,
            name_ge = ?name_ge,
            name_lt = ?name_lt,
            count = items.len(),
            total,
            http_duration_ms = call_ms,
            parse_duration_ms = parse_ms,
            "loaded sorted items"
        );
        Ok((items, total))
    }

    pub fn search_items(
        &self,
        term: &str,
        limit: usize,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let limit = limit.to_string();
        self.fetch_items(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)), &[
            ("SearchTerm",  term),
            ("Recursive",   "true"),
            ("Limit",       &limit),
            ("Fields",      "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists,Album,ProductionYear"),
        ])
    }

    pub fn get_continue_watching(&self, limit: usize) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let limit = limit.to_string();
        self.fetch_items(&format!("/Users/{}/Items/Resume", mbv_net::encode_path_segment(&self.user_id)), &[
            ("UserId",     &self.user_id),
            ("Limit",      &limit),
            ("EnableUserData", "true"),
            ("Fields",     "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists,Overview,PremiereDate,ParentId,ProductionYear,Genres,Studios,ExternalUrls,People"),
            ("MediaTypes", "Video"),
        ])
    }

    pub fn get_latest(
        &self,
        parent_id: &str,
        limit: usize,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let resp: Value = self
            .get(&format!(
                "/Users/{}/Items/Latest",
                mbv_net::encode_path_segment(&self.user_id)
            ))
            .query("ParentId", parent_id)
            .query("Limit", limit.to_string())
            .query("GroupItems", "true")
            .query("Fields", LATEST_FIELDS)
            .call()?
            .body_mut()
            .read_json()?;
        Ok(resp
            .as_array()
            .map(|arr| arr.iter().map(parse_item).collect())
            .unwrap_or_default())
    }

    /// The Favourites list for one library (emby-favourites design D6): the
    /// library's `Items` query scoped to the `IsFavorite` filter, plus — for a
    /// Music library — the library's favourited artists from `/Artists`,
    /// merged by item id (one row per id). Items whose type cannot carry the
    /// favourite flag (`EmbyItem::supports_favourite`) are dropped, so a
    /// favourited Season never reaches the list.
    pub fn get_favourites(
        &self,
        library_id: &str,
        music: bool,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let mut items = self.fetch_items(
            &format!(
                "/Users/{}/Items",
                mbv_net::encode_path_segment(&self.user_id)
            ),
            &[
                ("ParentId", library_id),
                ("Recursive", "true"),
                ("Filters", "IsFavorite"),
                ("Fields", LATEST_FIELDS),
            ],
        )?;
        if music {
            let artists = self.fetch_items(
                "/Artists",
                &[
                    ("UserId", &self.user_id),
                    ("ParentId", library_id),
                    ("Filters", "IsFavorite"),
                    ("Fields", "UserData"),
                ],
            )?;
            let known: std::collections::HashSet<String> =
                items.iter().map(|item| item.id.clone()).collect();
            for artist in artists {
                if !known.contains(&artist.id) {
                    items.push(artist);
                }
            }
        }
        items.retain(EmbyItem::supports_favourite);
        Ok(items)
    }

    pub fn get_latest_episodes(
        &self,
        parent_id: &str,
        limit: usize,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        let limit = limit.to_string();
        self.fetch_items(
            &format!(
                "/Users/{}/Items",
                mbv_net::encode_path_segment(&self.user_id)
            ),
            &[
                ("ParentId", parent_id),
                ("Limit", &limit),
                ("IncludeItemTypes", "Episode"),
                ("Recursive", "true"),
                ("SortBy", "DateCreated"),
                ("SortOrder", "Descending"),
                ("IsPlayed", "false"),
                ("Fields", LATEST_EPISODES_FIELDS),
            ],
        )
    }

    /// Fetches upcoming episodes for a library using Emby's library-scoped
    /// Upcoming feed. The route returns a flat episode list, so it uses the
    /// same fields as the library's Latest episode projection. A row with no
    /// `SeriesId` is dropped, because the only action of a notice is to open
    /// its series. The fetch logs one line with the count of dropped rows.
    pub fn get_upcoming(
        &self,
        parent_id: &str,
        limit: usize,
    ) -> Result<Vec<UpcomingPremiere>, crate::EmbyError> {
        let limit = limit.to_string();
        let items = self.fetch_items(
            "/Shows/Upcoming",
            &[
                ("ParentId", parent_id),
                ("Limit", &limit),
                ("Fields", LATEST_EPISODES_FIELDS),
            ],
        )?;
        let fetched = items.len();
        let premieres: Vec<UpcomingPremiere> = items.into_iter().filter_map(premiere).collect();
        tracing::info!(
            name: "emby.upcoming.loaded",
            target: "api",
            count = premieres.len(),
            dropped_without_series_id = fetched - premieres.len(),
            "loaded upcoming premieres"
        );
        Ok(premieres)
    }

    pub fn get_all_playable_recursive(
        &self,
        parent_id: &str,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        self.fetch_items(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)), &[
            ("ParentId",         parent_id),
            ("IncludeItemTypes", "Episode,Movie,Video,Audio"),
            ("Recursive",        "true"),
            ("SortBy",           "SortName"),
            ("SortOrder",        "Ascending"),
            ("Limit",            "2000"),
            ("Fields",           "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists"),
        ])
    }

    pub fn get_direct_playable(&self, parent_id: &str) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        self.fetch_items(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)), &[
            ("ParentId",         parent_id),
            ("IncludeItemTypes", "Episode,Movie,Video,Audio"),
            ("SortBy",           "SortName"),
            ("SortOrder",        "Ascending"),
            ("Limit",            "2000"),
            ("Fields",           "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists"),
        ])
    }

    pub fn get_all_videos_recursive(
        &self,
        parent_id: &str,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        self.fetch_items(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)), &[
            ("ParentId",         parent_id),
            ("IncludeItemTypes", "Episode,Movie,Video"),
            ("Recursive",        "true"),
            ("SortBy",           "SortName"),
            ("SortOrder",        "Ascending"),
            ("Limit",            "2000"),
            ("Fields",           "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists"),
        ])
    }

    /// Counts the videos under a folder with one count-only query.
    ///
    /// The shared `get_items_sorted` route serves the count:
    /// `GET /Users/{UserId}/Items?ParentId=<folder>&Recursive=true
    /// &IncludeItemTypes=Video&Limit=1`, read `TotalRecordCount`. The
    /// request carries the shared browse `Fields` list and
    /// `SortBy=DateCreated&SortOrder=Ascending`, and sends no explicit
    /// `EnableTotalRecordCount` — Emby returns `TotalRecordCount` for this
    /// endpoint by default, which every mbv browse fetch already relies on.
    /// Feed-home-video pill membership uses this instead of
    /// `RecursiveItemCount`, because no source defines what that count
    /// spans and it cannot prove a folder holds a video (design D1 (b)). No
    /// `IsPlayed` filter runs, so watched videos count. A missing
    /// `TotalRecordCount` reads as zero.
    pub fn get_folder_video_count(&self, folder_id: &str) -> Result<usize, crate::EmbyError> {
        // `Limit=1` keeps the response to one row; `TotalRecordCount`
        // carries the total the caller reads.
        self.get_items_sorted(
            folder_id,
            Some("Video"),
            false,
            0,
            1,
            "DateCreated",
            "Ascending",
        )
        .map(|(_, total)| total)
    }

    /// Fetches one artist's Audio tracks via Emby's
    /// `ArtistIds=<id>&IncludeItemTypes=Audio&Recursive=true` query.
    ///
    /// `artist_id` is a stable artist item ID: either one resolved from an
    /// `ArtistItems` pair carried on an album/item payload (see
    /// [`EmbyItem::matched_artist_item_id`]), or one a `/Artists` listing
    /// returned. The two id spaces are the same one: the emby-favourites
    /// design's read-only probe of the user's server (4.10.2.0) answered
    /// `531595` and `590889` as "Metallica" from both an album payload's
    /// `ArtistItems` and the library's `/Artists?Filters=IsFavorite`
    /// listing, so a favourite artist row's id addresses this query. A library
    /// can hold several artist items with one name, and each keeps its own
    /// id. Unsupported or rejected queries propagate as `Err` and the caller
    /// falls back to per-album aggregation.
    pub fn get_artist_audio_tracks(
        &self,
        artist_id: &str,
    ) -> Result<Vec<EmbyItem>, crate::EmbyError> {
        self.fetch_items(&format!("/Users/{}/Items", mbv_net::encode_path_segment(&self.user_id)), &[
            ("ArtistIds",        artist_id),
            ("IncludeItemTypes", "Audio"),
            ("Recursive",        "true"),
            ("Fields",           "UserData,RunTimeTicks,MediaType,SeriesId,SeriesName,SortName,ParentIndexNumber,IndexNumber,Path,AlbumArtist,Artists,ArtistItems,ProductionYear,EndDate,Overview,PremiereDate,DateCreated,ChildCount,RecursiveItemCount,Container,People,MediaStreams,Genres,ExternalUrls,ProviderIds"),
        ])
    }

    // ── Library actions ──────────────────────────────────────────────────────

    pub fn mark_played(&self, item_id: &str) -> Result<(), crate::EmbyError> {
        self.post(&format!(
            "/Users/{}/PlayedItems/{}",
            mbv_net::encode_path_segment(&self.user_id),
            mbv_net::encode_path_segment(item_id)
        ))
        .send_empty()?;
        Ok(())
    }

    pub fn mark_unplayed(&self, item_id: &str) -> Result<(), crate::EmbyError> {
        self.delete(&format!(
            "/Users/{}/PlayedItems/{}",
            mbv_net::encode_path_segment(&self.user_id),
            mbv_net::encode_path_segment(item_id)
        ))
        .call()?;
        Ok(())
    }

    /// Sets or clears the item's per-user favourite flag, mirroring the
    /// official Emby web client's write (emby-favourites design D3): a POST
    /// to `/Users/{uid}/FavoriteItems/{id}` to set and a POST to
    /// `.../{id}/Delete` to clear — no HTTP `DELETE`, which the web client
    /// does not send. Returns the `IsFavorite` the reply's `UserItemDataDto`
    /// carries.
    pub fn set_favourite(&self, item_id: &str, favourite: bool) -> Result<bool, crate::EmbyError> {
        let path = if favourite {
            format!(
                "/Users/{}/FavoriteItems/{}",
                mbv_net::encode_path_segment(&self.user_id),
                mbv_net::encode_path_segment(item_id)
            )
        } else {
            format!(
                "/Users/{}/FavoriteItems/{}/Delete",
                mbv_net::encode_path_segment(&self.user_id),
                mbv_net::encode_path_segment(item_id)
            )
        };
        let mut resp = self.post(&path).send_empty()?;
        let ud: Value = resp.body_mut().read_json()?;
        Ok(ud["IsFavorite"].as_bool().unwrap_or(false))
    }

    pub fn hide_from_resume(&self, item_id: &str) -> Result<(), crate::EmbyError> {
        self.post(&format!(
            "/Users/{}/Items/{}/HideFromResume",
            mbv_net::encode_path_segment(&self.user_id),
            mbv_net::encode_path_segment(item_id)
        ))
        .query("Hide", "true")
        .send_empty()?;
        Ok(())
    }

    pub fn post_library_refresh(&self, library_id: &str) -> Result<(), crate::EmbyError> {
        self.post(&format!(
            "/Items/{}/Refresh",
            mbv_net::encode_path_segment(library_id)
        ))
        .query("Recursive", "true")
        .query("ImageRefreshMode", "Default")
        .query("MetadataRefreshMode", "Default")
        .query("ReplaceAllImages", "false")
        .query("ReplaceAllMetadata", "false")
        .send_empty()?;
        Ok(())
    }

    // ── Playback reporting ───────────────────────────────────────────────────

    #[must_use]
    pub fn ws_url(&self) -> String {
        let base = self
            .config
            .server_url
            .replacen("https://", "wss://", 1)
            .replacen("http://", "ws://", 1);
        format!(
            "{}/embywebsocket?api_key={}&deviceId={}",
            base, self.token, self.device_id
        )
    }
}

/// Emby collections (`BoxSets`) are not supported yet: the library is hidden.
fn is_unsupported_library(collection_type: &str) -> bool {
    collection_type.eq_ignore_ascii_case("boxsets")
}

fn raw_collection_type(raw: &Value) -> String {
    raw["CollectionType"].as_str().unwrap_or("").to_string()
}

#[cfg(test)]
mod tests_api_client_library {
    use super::*;

    #[test]
    fn latest_fetches_request_date_created() {
        assert!(LATEST_FIELDS.contains("DateCreated"));
        assert!(LATEST_EPISODES_FIELDS.contains("DateCreated"));
    }
}
