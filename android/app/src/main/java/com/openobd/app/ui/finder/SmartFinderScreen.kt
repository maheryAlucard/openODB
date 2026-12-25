package com.openobd.app.ui.finder

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.outlined.ArrowBack
import androidx.compose.material.icons.filled.PushPin
import androidx.compose.material.icons.outlined.PushPin
import androidx.compose.material3.AssistChip
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedCard
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openobd.app.core.ObdCoreBridge
import com.openobd.app.model.SearchCategory

@Composable
fun SmartFinderScreen(
    bridge: ObdCoreBridge,
    onClose: () -> Unit,
    onSelectSensor: () -> Unit,
    onSelectFault: () -> Unit,
    onSelectCheck: (String) -> Unit,
) {
    var query by remember { mutableStateOf("") }
    var selectedCategory by remember { mutableStateOf(SearchCategory.ALL) }
    val recentSearches by bridge.recentSearches.collectAsState()
    val pinnedShortcuts by bridge.pinnedShortcuts.collectAsState()
    val dtcs by bridge.dtcs.collectAsState()
    val contextualSuggestions = remember(dtcs) { bridge.contextualDtcSuggestions() }
    val results = remember(query, selectedCategory) {
        bridge.search(query, selectedCategory)
    }

    Scaffold { innerPadding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding)
                .padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                IconButton(onClick = onClose) {
                    Icon(Icons.AutoMirrored.Outlined.ArrowBack, contentDescription = "Back")
                }
                OutlinedTextField(
                    value = query,
                    onValueChange = { query = it },
                    placeholder = { Text("RPM, overheating, P0301, battery…") },
                    singleLine = true,
                    modifier = Modifier.weight(1f),
                )
            }

            LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                items(SearchCategory.entries) { cat ->
                    FilterChip(
                        selected = selectedCategory == cat,
                        onClick = { selectedCategory = cat },
                        label = { Text(cat.label) },
                    )
                }
            }

            LazyColumn(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                if (query.isBlank() && pinnedShortcuts.isNotEmpty()) {
                    item(key = "pinned_header") {
                        Text(
                            text = "Pinned Shortcuts",
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    item(key = "pinned_row") {
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(pinnedShortcuts, key = { "pin-$it" }) { shortcut ->
                                AssistChip(
                                    onClick = { query = shortcut },
                                    label = { Text(shortcut) },
                                    leadingIcon = {
                                        Icon(
                                            Icons.Filled.PushPin,
                                            contentDescription = null,
                                        )
                                    },
                                )
                            }
                        }
                    }
                }

                if (query.isBlank() && recentSearches.isNotEmpty()) {
                    item(key = "recent_header") {
                        Text(
                            text = "Recent Searches",
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                    }
                    item(key = "recent_row") {
                        LazyRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            items(recentSearches, key = { "rec-$it" }) { recent ->
                                AssistChip(
                                    onClick = { query = recent },
                                    label = { Text(recent) },
                                )
                            }
                        }
                    }
                }

                if (query.isBlank() && contextualSuggestions.isNotEmpty()) {
                    item(key = "contextual_header") {
                        Text(
                            text = "Related to Active Faults",
                            style = MaterialTheme.typography.labelLarge,
                            fontWeight = FontWeight.SemiBold,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    items(contextualSuggestions, key = { "ctx-${it.id}" }) { hit ->
                        OutlinedCard(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onSelectFault() },
                        ) {
                            Column(
                                modifier = Modifier.padding(14.dp),
                                verticalArrangement = Arrangement.spacedBy(4.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Text(
                                        text = hit.title,
                                        style = MaterialTheme.typography.titleSmall,
                                        fontWeight = FontWeight.SemiBold,
                                        modifier = Modifier.weight(1f),
                                    )
                                    AssistChip(
                                        onClick = {},
                                        label = { Text(hit.matchReason, maxLines = 1) },
                                    )
                                }
                                Text(hit.subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                        }
                    }
                }

                if (query.isNotBlank() && results.isEmpty()) {
                    item(key = "empty") {
                        Text(
                            text = "No matches for \"$query\". Try a sensor name (RPM), a fault code (P0301) or a symptom (overheating).",
                            style = MaterialTheme.typography.bodyLarge,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.padding(vertical = 24.dp),
                        )
                    }
                }

                items(results, key = { "${it.category}-${it.id}" }) { hit ->
                    val pinKey = hit.id
                    val isPinned = pinnedShortcuts.any { it.equals(pinKey, ignoreCase = true) }
                    OutlinedCard(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (query.isNotBlank()) {
                                    bridge.recordSearch(query)
                                }
                                when (hit.category) {
                                    SearchCategory.FAULT -> onSelectFault()
                                    SearchCategory.CHECK -> onSelectCheck(hit.id)
                                    else -> onSelectSensor()
                                }
                            },
                    ) {
                        Column(
                            modifier = Modifier.padding(14.dp),
                            verticalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = hit.title,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    modifier = Modifier.weight(1f),
                                )
                                AssistChip(
                                    onClick = {},
                                    label = { Text(hit.matchReason, maxLines = 1) },
                                )
                                IconButton(
                                    onClick = { bridge.togglePinnedShortcut(pinKey) },
                                ) {
                                    Icon(
                                        imageVector = if (isPinned) {
                                            Icons.Filled.PushPin
                                        } else {
                                            Icons.Outlined.PushPin
                                        },
                                        contentDescription = if (isPinned) "Unpin" else "Pin",
                                    )
                                }
                            }
                            Text(hit.subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        }
                    }
                }
            }
        }
    }
}
