package io.github.bitmvk.weathernot

import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.os.Bundle

open class ForecastWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = drawAll(context)

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        drawAll(context)

    override fun onDeleted(context: Context, ids: IntArray) = drawAll(context)

    override fun onDisabled(context: Context) {
        val noOtherKindIsLeftEither = Widgets.placed(context).isEmpty()
        if (noOtherKindIsLeftEither) RefreshJob.cancel(context)
    }

    private fun drawAll(context: Context) {
        val broadcastThatHasNoTimeForADownload = goAsync()
        Widgets.refresh(context.applicationContext, broadcastThatHasNoTimeForADownload::finish)
    }
}

class BarryWidget : ForecastWidget()

class WeekWidget : ForecastWidget()

class HoursWidget : ForecastWidget()

class GraphWidget : ForecastWidget()

class SmallWidget : ForecastWidget()

internal val KINDS = listOf(
    ForecastWidget::class.java,
    BarryWidget::class.java,
    WeekWidget::class.java,
    HoursWidget::class.java,
    GraphWidget::class.java,
    SmallWidget::class.java,
)
