package io.github.bitmvk.weathernot

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.os.Bundle

/**
 * Every widget, whatever it shows. Hears from Android when one is placed, resized or removed, once an
 * hour, and after the phone starts.
 *
 * Never rename this: phones remember the widgets that people placed by this name.
 */
class ForecastWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = update(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        update(context)

    override fun onDeleted(context: Context, ids: IntArray) = update(context)

    override fun onDisabled(context: Context) = RefreshJob.cancel(context)

    /** Draws from what is saved, as a broadcast has no time for a download. A job does that. */
    private fun update(context: Context) {
        val app = context.applicationContext
        val broadcast = goAsync()
        Widgets.later {
            try {
                Widgets.refresh(app)
            } finally {
                broadcast.finish()
            }
        }
    }
}
