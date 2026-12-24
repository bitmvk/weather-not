package io.github.bitmvk.weathernot

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.os.Bundle

/**
 * A widget in Android's list. All of them work the same, and each can be changed to another in its
 * settings. Hears from Android when one is placed, resized or removed, once an hour, and after the
 * phone starts.
 *
 * Never rename these: phones remember the widgets that people placed by these names.
 */
open class ForecastWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = update(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        update(context)

    override fun onDeleted(context: Context, ids: IntArray) = update(context)

    /** The last one of its kind is gone. There can still be others. */
    override fun onDisabled(context: Context) {
        if (Widgets.placed(context).isEmpty()) RefreshJob.cancel(context)
    }

    /** Draws from what is saved, as a broadcast has no time for a download. A job does that. */
    private fun update(context: Context) = Widgets.refresh(context.applicationContext, goAsync()::finish)
}

class BarryWidget : ForecastWidget()

class WeekWidget : ForecastWidget()

class HoursWidget : ForecastWidget()

class GraphWidget : ForecastWidget()

class SmallWidget : ForecastWidget()

/** In the order of `Kind::ALL` in `src/ui/widget.rs`. */
internal val KINDS = listOf(
    ForecastWidget::class.java,
    BarryWidget::class.java,
    WeekWidget::class.java,
    HoursWidget::class.java,
    GraphWidget::class.java,
    SmallWidget::class.java,
)
