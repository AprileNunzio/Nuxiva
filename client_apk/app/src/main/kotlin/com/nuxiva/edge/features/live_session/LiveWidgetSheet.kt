package com.nuxiva.edge.features.live_session

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.nuxiva.edge.R
import com.nuxiva.logic.live.LiveWidget

@Composable
fun LiveWidgetSheet(
    widgets: List<LiveWidget>,
    onApprovePilot: (String) -> Unit,
    onDismiss: (String) -> Unit,
    modifier: Modifier = Modifier,
) {
    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        widgets.forEach { widget ->
            Surface(
                shape = RoundedCornerShape(18.dp),
                color = Color(0xFF0F1B2E).copy(alpha = 0.94f),
                tonalElevation = 4.dp,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        when (widget) {
                            is LiveWidget.TimerWidget -> {
                                Text(widget.label, style = MaterialTheme.typography.titleSmall, color = Color.White)
                                Text(
                                    stringResource(R.string.live_widget_timer_seconds, widget.remainingSeconds),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = Color(0xFF38BDF8),
                                )
                            }
                            is LiveWidget.PilotActionWidget -> {
                                Text(widget.appLabel, style = MaterialTheme.typography.titleSmall, color = Color.White)
                                Text(widget.actionSummary, style = MaterialTheme.typography.bodySmall, color = Color(0xFF94A3B8))
                            }
                            is LiveWidget.MetricWidget -> {
                                Text(widget.title, style = MaterialTheme.typography.labelMedium, color = Color(0xFF94A3B8))
                                Text(widget.value, style = MaterialTheme.typography.titleMedium, color = Color(0xFF22D3EE))
                            }
                            is LiveWidget.AlertWidget -> {
                                Text(widget.source, style = MaterialTheme.typography.titleSmall, color = if (widget.urgent) Color(0xFFF43F5E) else Color.White)
                                Text(widget.message, style = MaterialTheme.typography.bodySmall, color = Color(0xFFCBD5E1))
                            }
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        if (widget is LiveWidget.PilotActionWidget && widget.requiresConfirm) {
                            Button(onClick = { onApprovePilot(widget.id) }) {
                                Text(stringResource(R.string.live_btn_approve))
                            }
                        }
                        OutlinedButton(onClick = { onDismiss(widget.id) }) {
                            Text(stringResource(R.string.live_btn_dismiss))
                        }
                    }
                }
            }
        }
    }
}
