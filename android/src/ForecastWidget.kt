package io.github.bitmvk.weathernot

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.os.Bundle

/**
 * The wide widget. Hears from Android when it is placed, resized or tapped, once an hour, and after
 * the phone starts.
 *
 * Never rename this: phones remember the widgets that people placed by this name.
 */
class ForecastWidget : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action == REWRITE) update(context, rewrite = true) else super.onReceive(context, intent)
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = update(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        update(context)

    override fun onDisabled(context: Context) = RefreshJob.cancel(context)

    /** Draws from what is saved, as a broadcast has no time for a download. A job does that. */
    private fun update(context: Context, rewrite: Boolean = false) {
        val app = context.applicationContext
        val broadcast = goAsync()
        Widgets.later {
            try {
                if (Widgets.update(app, rewrite)) RefreshJob.schedule(app)
            } finally {
                broadcast.finish()
            }
        }
    }

    internal companion object {
        const val REWRITE = "io.github.bitmvk.weathernot.REWRITE"
    }
}
