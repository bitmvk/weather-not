package io.github.bitmvk.weathernot

import android.app.Activity
import android.appwidget.AppWidgetManager
import android.content.Intent
import android.os.Bundle

/** What Android opens to edit a widget. It only passes on to the app, which has the settings. */
class WidgetSettings : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val none = AppWidgetManager.INVALID_APPWIDGET_ID
        val id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, none)
        if (id != none) {
            setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
            startActivity(Widgets.toApp(this, "weathernot://widget/$id"))
        }
        finish()
    }
}
