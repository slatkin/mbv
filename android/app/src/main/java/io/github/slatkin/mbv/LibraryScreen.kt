package io.github.slatkin.mbv

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.items
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.tv.material3.Button
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.SelectableSurfaceDefaults
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import coil3.compose.AsyncImage
import java.io.IOException
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject

/** The Services the Library switcher offers, with the bridge's wire names. */
private enum class LibraryService(val wireName: String, val label: String) {
    Emby("emby", "Emby"),
    Audiobookshelf("audiobookshelf", "Audiobookshelf"),
    Subsonic("subsonic", "Subsonic"),
    Feeds("feeds", "Feeds"),
}

/** One Library row as [MbvBridge.browseJson] returns it (browse.rs `ServiceItem`). */
data class ServiceItem(
    val id: String,
    val title: String,
    val subtitle: String,
    val kind: String,
    val isFolder: Boolean,
    val imageUrl: String,
)

/** One browse page as [MbvBridge.browseJson] returns it (browse.rs `BrowsePage`). */
data class BrowsePage(
    val service: String,
    val start: Int,
    val total: Int,
    val items: List<ServiceItem>,
)

/** A failed browse call: the bridge answers with the `{"error": ...}` envelope. */
private class BrowseException(message: String) : Exception(message)

/** The item detail actions the Library sends to `mbvd` over ctrl. */
private enum class QueueAction(val label: String) {
    Play("Play"),
    Enqueue("Enqueue"),
    PlayNext("Play Next"),
}

/**
 * The Library destination (design D7): the Service switcher and the media
 * grid, one page at a time. Browse pages come from [MbvBridge.browseJson] on
 * [Dispatchers.IO]; selecting a playable item opens its detail, whose Play /
 * Enqueue / Play Next actions are sent through [CtrlClient] so `mbvd` stays
 * the single owner of the canonical Queue.
 */
@Composable
fun LibraryScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    var service by rememberSaveable { mutableStateOf(LibraryService.Emby) }
    var library by remember { mutableStateOf<String?>(null) }
    var libraryTitle by remember { mutableStateOf<String?>(null) }
    val items = remember { mutableStateListOf<ServiceItem>() }
    var total by remember { mutableIntStateOf(0) }
    var loading by remember { mutableStateOf(true) }
    var loadingMore by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var detailItem by remember { mutableStateOf<ServiceItem?>(null) }
    var actionError by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    BackHandler(enabled = library != null) {
        library = null
        libraryTitle = null
    }

    LaunchedEffect(service, library) {
        loading = true
        error = null
        items.clear()
        try {
            val page = browsePage(service, library, start = 0)
            total = page.total
            items.addAll(page.items)
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (failed: Exception) {
            error = failed.message ?: "the browse call failed"
        }
        loading = false
    }

    fun loadMore() {
        if (loading || loadingMore || items.size >= total) return
        val targetService = service
        val targetLibrary = library
        val start = items.size
        loadingMore = true
        scope.launch {
            try {
                val page = browsePage(targetService, targetLibrary, start)
                if (targetService == service && targetLibrary == library) {
                    total = maxOf(total, page.total)
                    items.addAll(page.items)
                }
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failed: BrowseException) {
                // The already-loaded page stays on screen.
            } finally {
                loadingMore = false
            }
        }
    }

    fun runAction(action: QueueAction, item: ServiceItem) {
        val payload = queueItemJson(service, item, library)
        val payloadItems = JSONArray().put(payload)
        actionError = null
        scope.launch {
            try {
                when (action) {
                    QueueAction.Play -> playFirstAppended(ctrlClient, payloadItems)
                    QueueAction.Enqueue -> ctrlClient.send(UnifiedQueueAppendCmd(payloadItems))
                    QueueAction.PlayNext -> ctrlClient.send(
                        UnifiedQueueAppendCmd(payloadItems, beforeSlotId = slotAfterActive(ctrlClient)),
                    )
                }
                detailItem = null
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (failed: Exception) {
                actionError = failed.message ?: "the command could not be sent"
            }
        }
    }

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .padding(horizontal = 32.dp, vertical = 16.dp),
    ) {
        ServiceSwitcher(
            selected = service,
            onSelect = { next ->
                service = next
                library = null
                libraryTitle = null
            },
        )
        Text(
            text = listOfNotNull(service.label, libraryTitle).joinToString(" / "),
            fontWeight = FontWeight.SemiBold,
            modifier = Modifier.padding(top = 16.dp, bottom = 8.dp),
        )
        val currentError = error
        val currentDetail = detailItem
        val currentActionError = actionError
        when {
            loading -> Text("Loading…")
            currentError != null -> Column {
                Text(currentError, color = MaterialTheme.colorScheme.error)
                Text(
                    "Open Settings to configure this Service.",
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp),
                )
            }
            items.isEmpty() -> Text("Nothing here.")
            else -> LazyVerticalGrid(
                columns = GridCells.Fixed(GRID_COLUMNS),
                modifier = Modifier.weight(1f),
                contentPadding = PaddingValues(vertical = 8.dp),
                horizontalArrangement = Arrangement.spacedBy(16.dp),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) {
                itemsIndexed(items) { index, item ->
                    ItemTile(
                        item = item,
                        onClick = {
                            when {
                                isPlayable(service, item) -> {
                                    actionError = null
                                    detailItem = item
                                }
                                isDrillable(service, item) -> {
                                    library = item.id
                                    libraryTitle = item.title
                                }
                                else -> {
                                    error =
                                        "Podcast shows need an episode list the bridge does not serve yet."
                                }
                            }
                        },
                    )
                    if (index == items.lastIndex && items.size < total && !loadingMore) {
                        LaunchedEffect(items.size) { loadMore() }
                    }
                }
            }
        }
        if (currentDetail != null) {
            ItemDetailDialog(
                item = currentDetail,
                actionError = currentActionError,
                onAction = { action -> runAction(action, currentDetail) },
                onDismiss = { detailItem = null },
            )
        }
    }
}

/** The top Service switcher row (design D7). */
@Composable
private fun ServiceSwitcher(
    selected: LibraryService,
    onSelect: (LibraryService) -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyRow(
        modifier = modifier,
        contentPadding = PaddingValues(horizontal = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        items(LibraryService.entries) { service ->
            val isSelected = service == selected
            Surface(
                onClick = { onSelect(service) },
                selected = isSelected,
                colors = SelectableSurfaceDefaults.colors(
                    containerColor = MaterialTheme.colorScheme.surfaceVariant,
                    contentColor = MaterialTheme.colorScheme.onSurfaceVariant,
                    focusedContainerColor = MaterialTheme.colorScheme.inverseSurface,
                    focusedContentColor = MaterialTheme.colorScheme.inverseOnSurface,
                    selectedContainerColor = MaterialTheme.colorScheme.primaryContainer,
                    selectedContentColor = MaterialTheme.colorScheme.onPrimaryContainer,
                    focusedSelectedContainerColor = MaterialTheme.colorScheme.primary,
                    focusedSelectedContentColor = MaterialTheme.colorScheme.onPrimary,
                ),
            ) {
                Text(
                    service.label,
                    fontWeight = if (isSelected) FontWeight.SemiBold else FontWeight.Normal,
                    modifier = Modifier.padding(horizontal = 20.dp, vertical = 12.dp),
                )
            }
        }
    }
}

/** One media tile: the Coil artwork (or a placeholder) over the two names. */
@Composable
private fun ItemTile(item: ServiceItem, onClick: () -> Unit) {
    Surface(onClick = onClick, modifier = Modifier.fillMaxWidth()) {
        Column {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(1.4f),
                contentAlignment = Alignment.Center,
            ) {
                if (item.imageUrl.isNotEmpty()) {
                    AsyncImage(
                        model = item.imageUrl,
                        contentDescription = item.title,
                        modifier = Modifier.fillMaxSize(),
                        contentScale = ContentScale.Crop,
                    )
                } else {
                    // Emby and Audiobookshelf artwork needs a credential
                    // header the URL cannot carry (U5): a flat placeholder.
                    Box(modifier = Modifier.fillMaxSize().background(PLACEHOLDER_COLOR))
                }
            }
            Column(modifier = Modifier.padding(8.dp)) {
                Text(
                    item.title,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    fontWeight = FontWeight.Medium,
                )
                if (item.subtitle.isNotEmpty()) {
                    Text(
                        item.subtitle,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }
}

/** The item detail: the names plus the three ctrl queue actions. */
@Composable
private fun ItemDetailDialog(
    item: ServiceItem,
    actionError: String?,
    onAction: (QueueAction) -> Unit,
    onDismiss: () -> Unit,
) {
    Dialog(onDismissRequest = onDismiss) {
        Surface(modifier = Modifier.width(DETAIL_WIDTH)) {
            Column(modifier = Modifier.padding(24.dp)) {
                Text(item.title, fontWeight = FontWeight.SemiBold)
                if (item.subtitle.isNotEmpty()) {
                    Text(
                        item.subtitle,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 4.dp),
                    )
                }
                Row(
                    modifier = Modifier.padding(top = 20.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    QueueAction.entries.forEach { action ->
                        Button(onClick = { onAction(action) }) {
                            Text(action.label)
                        }
                    }
                }
                if (actionError != null) {
                    Text(
                        actionError,
                        color = MaterialTheme.colorScheme.error,
                        modifier = Modifier.padding(top = 12.dp),
                    )
                }
            }
        }
    }
}

/**
 * Fetches one browse page through the JNI bridge. Blocking `browseJson` runs
 * on [Dispatchers.IO]; the answer is either a `BrowsePage` or the error
 * envelope.
 */
private suspend fun browsePage(
    service: LibraryService,
    library: String?,
    start: Int,
): BrowsePage = withContext(Dispatchers.IO) {
    val request = JSONObject().put("service", service.wireName)
    if (!library.isNullOrBlank()) request.put("library", library)
    request.put("start", start).put("limit", PAGE_LIMIT)
    parseBrowsePage(MbvBridge.browseJson(request.toString()))
}

/** Reads one `BrowsePage`, or throws [BrowseException] for the error envelope. */
private fun parseBrowsePage(json: String): BrowsePage {
    val page = JSONObject(json)
    if (page.has("error")) {
        throw BrowseException(page.optString("error").ifEmpty { "the browse call failed" })
    }
    val rows = page.optJSONArray("items")
        ?: throw BrowseException("the browse answer held no items")
    val items = buildList {
        for (i in 0 until rows.length()) {
            val row = rows.optJSONObject(i) ?: continue
            add(
                ServiceItem(
                    id = row.optString("id"),
                    title = row.optString("title"),
                    subtitle = row.optString("subtitle"),
                    kind = row.optString("kind"),
                    isFolder = row.optBoolean("isFolder"),
                    imageUrl = row.optString("imageUrl"),
                ),
            )
        }
    }
    return BrowsePage(
        service = page.optString("service"),
        start = page.optInt("start"),
        total = page.optInt("total"),
        items = items,
    )
}

/**
 * The `QueueItem` wire JSON one Service item queues as, matching the daemon's
 * internally tagged enum (`mbv-queue` items.rs): the kind's required fields
 * are filled with the browse row's facts, the display-only ones with blanks.
 */
private fun queueItemJson(
    service: LibraryService,
    item: ServiceItem,
    library: String?,
): JSONObject = when (service) {
    LibraryService.Emby -> JSONObject()
        .put("kind", "Emby")
        .put("id", item.id)
        .put("name", item.title)
        .put("item_type", embyItemType(item.kind))
        .put("is_folder", item.isFolder)
        .put("media_type", "")
        .put("collection_type", "")
        .put("runtime_ticks", 0)
        .put("played", false)
        .put("playback_position_ticks", 0)
        .put("series_id", "")
        .put("series_name", "")
        .put("album_id", "")
        .put("album", "")
        .put("index_number", 0)
        .put("parent_index_number", 0)
        .put("unplayed_item_count", 0)
        .put("path", "")
        .put("artist", item.subtitle)
        .put("sort_name", item.title)
        .put("production_year", 0)
        .put("end_year", 0)
        .put("overview", "")
        .put("premiere_date", "")
        .put("date_added", "")
        .put("total_count", 0)
        .put("container", "")
        .put("video_info", "")
        .put("audio_info", "")
        .put("playlist_item_id", "")
    LibraryService.Audiobookshelf -> JSONObject()
        .put("kind", "AudiobookshelfBook")
        .put("libraryItemId", item.id)
        .put("title", item.title)
        .put("author", item.subtitle)
    LibraryService.Subsonic -> JSONObject()
        .put("kind", "Subsonic")
        .put("library_id", library ?: "")
        .put("group_id", "")
        .put("album_id", "")
        .put("track_id", item.id)
        .put("title", item.title)
        .put("artist", item.subtitle)
        .put("album", "")
        .put("duration_secs", 0)
        .put("cover_id", JSONObject.NULL)
        .put("suffix", JSONObject.NULL)
    LibraryService.Feeds -> JSONObject()
        .put("kind", "Feed")
        .put("guid", item.id)
        .put("title", item.title)
        .put("enclosure_url", JSONObject.NULL)
        .put("link", item.id)
        .put("mime_type", JSONObject.NULL)
        .put("duration_ticks", JSONObject.NULL)
}

/** The Emby `item_type` spelling of one browse row's kind. */
private fun embyItemType(kind: String): String = when (kind) {
    "movie" -> "Movie"
    "series" -> "Series"
    "season" -> "Season"
    "episode" -> "Episode"
    "track" -> "Audio"
    "album" -> "MusicAlbum"
    "artist" -> "MusicArtist"
    "video" -> "Video"
    "book" -> "Book"
    else -> ""
}

/** Whether selecting the row opens its Play / Enqueue / Play Next detail. */
private fun isPlayable(service: LibraryService, item: ServiceItem): Boolean = when (service) {
    LibraryService.Emby -> !item.isFolder
    LibraryService.Audiobookshelf -> item.kind == KIND_BOOK
    LibraryService.Subsonic -> !item.isFolder
    LibraryService.Feeds -> !item.isFolder
}

/** Whether selecting the row opens another browse page one level deeper. */
private fun isDrillable(service: LibraryService, item: ServiceItem): Boolean = when (service) {
    LibraryService.Emby -> item.isFolder
    LibraryService.Audiobookshelf -> item.kind == KIND_FOLDER
    LibraryService.Subsonic -> item.isFolder
    LibraryService.Feeds -> item.kind == KIND_FEED
}

/**
 * Plays [payloadItems] by appending them and then jumping to the first slot
 * the append created: the append is correlated with an `op` id and the play
 * slot id is read off the answered `QueueOpResult`, so `mbvd` stays the owner
 * and no slot id is guessed.
 */
private suspend fun playFirstAppended(ctrlClient: CtrlClient, payloadItems: JSONArray) {
    val knownSlotIds = ctrlClient.queue.value.map { it.slotId }.toHashSet()
    val op = OP_COUNTER.incrementAndGet()
    ctrlClient.send(UnifiedQueueAppendCmd(payloadItems, op = op))
    val result = withTimeoutOrNull(OP_TIMEOUT_MS) {
        ctrlClient.lastQueueOpResult.first { it?.op == op }
    } ?: throw IOException("mbvd did not answer the queue append")
    val applied = result.outcome as? QueueOpOutcome.Applied
        ?: throw IOException(
            "mbvd rejected the queue append: " +
                ((result.outcome as? QueueOpOutcome.Rejected)?.reason ?: "unknown reason"),
        )
    val firstNew = applied.data.snapshot.slots
        .firstOrNull { it.slotId !in knownSlotIds }
        ?: throw IOException("mbvd's answer named no new slot to play")
    ctrlClient.send(UnifiedQueuePlaySlotCmd(firstNew.slotId))
}

/** The slot Play Next lands before: the one after the active slot, or the tail. */
private fun slotAfterActive(ctrlClient: CtrlClient): Long? {
    val queue = ctrlClient.queue.value
    val active = ctrlClient.activeSlotId.value ?: return null
    val index = queue.indexOfFirst { it.slotId == active }
    if (index < 0) return null
    return queue.getOrNull(index + 1)?.slotId
}

/** The browse rows one page holds. */
private const val PAGE_LIMIT = 50

/** The grid's tile columns on a 1080p TV row. */
private const val GRID_COLUMNS = 5

/** The detail dialog's width. */
private val DETAIL_WIDTH = 520.dp

/** The placeholder behind rows whose Service hands out no artwork URL. */
private val PLACEHOLDER_COLOR = Color(0xFF2D353B)

/** Correlated appends wait this long for `mbvd`'s `QueueOpResult`. */
private const val OP_TIMEOUT_MS = 5_000L

/** The ctrl `op` ids this screen mints, unique within the app's uptime. */
private val OP_COUNTER = AtomicLong(System.nanoTime())

/** The browse row kinds the client switches on (browse.rs's closed set). */
private const val KIND_FOLDER = "folder"
private const val KIND_BOOK = "book"
private const val KIND_FEED = "feed"
