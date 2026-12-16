package io.github.slatkin.mbv

import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.tv.material3.MaterialTheme
import androidx.tv.material3.Surface
import androidx.tv.material3.Text
import java.util.Locale

/** Formats a runtime/position tick count as `m:ss` or `h:mm:ss`. */
internal fun formatTicks(ticks: Long): String {
    if (ticks <= 0) return "0:00"
    val totalSeconds = ticks / TICKS_PER_SECOND
    val hours = totalSeconds / 3600
    val minutes = (totalSeconds % 3600) / 60
    val seconds = totalSeconds % 60
    return if (hours > 0) {
        String.format(Locale.US, "%d:%02d:%02d", hours, minutes, seconds)
    } else {
        String.format(Locale.US, "%d:%02d", minutes, seconds)
    }
}

/**
 * The Queue destination (design D7): the canonical queue as pushed by `mbvd`
 * over ctrl, with the active slot highlighted. D-pad controls: select plays a
 * slot, long-select removes it, and the header button clears the queue. Every
 * mutation goes to the Player owner through [CtrlClient]; the screen renders
 * only the daemon-confirmed state.
 */
@Composable
fun QueueScreen(ctrlClient: CtrlClient, modifier: Modifier = Modifier) {
    val queue by ctrlClient.queue.collectAsState()
    val activeSlotId by ctrlClient.activeSlotId.collectAsState()
    val connectionState by ctrlClient.connectionState.collectAsState()

    Column(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .padding(24.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(
                "Queue",
                style = MaterialTheme.typography.headlineMedium,
                modifier = Modifier.weight(1f),
            )
            Surface(
                onClick = { ctrlClient.sendAsync(UnifiedQueueClearCmd) },
                enabled = queue.isNotEmpty(),
            ) {
                Text(
                    "Clear queue",
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 10.dp),
                    style = MaterialTheme.typography.labelLarge,
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        if (queue.isEmpty()) {
            val state = connectionState
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text(
                    when (state) {
                        CtrlConnectionState.Connected -> "Queue is empty"
                        is CtrlConnectionState.Incompatible -> state.message
                        else -> "Waiting for mbvd..."
                    },
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        } else {
            LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items(queue, key = { it.slotId }) { slot ->
                    QueueRow(
                        slot = slot,
                        isActive = slot.slotId == activeSlotId,
                        onPlay = { ctrlClient.sendAsync(UnifiedQueuePlaySlotCmd(slot.slotId)) },
                        onRemove = { ctrlClient.sendAsync(UnifiedQueueRemoveSlotCmd(slot.slotId)) },
                    )
                }
            }
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun QueueRow(
    slot: QueueSlot,
    isActive: Boolean,
    onPlay: () -> Unit,
    onRemove: () -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(8.dp)
    val background = if (focused) MaterialTheme.colorScheme.surfaceVariant else Color.Transparent
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .onFocusChanged { focused = it.isFocused }
            .combinedClickable(onClick = onPlay, onLongClick = onRemove)
            .background(background, shape)
            .border(
                width = if (isActive) 2.dp else 0.dp,
                color = MaterialTheme.colorScheme.primary,
                shape = shape,
            )
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) {
        Column {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (isActive) {
                    Text(
                        "Now playing",
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.primary,
                    )
                    Spacer(Modifier.width(8.dp))
                }
                Text(
                    slot.item.title.ifEmpty { "(untitled)" },
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = if (isActive) FontWeight.Bold else FontWeight.Normal,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
            }
            val subtitle = buildString {
                if (slot.item.subtitle.isNotEmpty()) append(slot.item.subtitle)
                if (slot.item.runtimeTicks >= TICKS_PER_SECOND) {
                    if (isNotEmpty()) append(" - ")
                    append(formatTicks(slot.item.runtimeTicks))
                }
            }
            if (subtitle.isNotEmpty()) {
                Text(
                    subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }
    }
}
