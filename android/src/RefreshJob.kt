package io.github.bitmvk.weathernot

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Handler
import kotlin.concurrent.thread

/**
 * Updates the forecast for the home screen when the last one gets old, as soon as there is a network, and
 * draws it.
 */
class RefreshJob : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        isRunning = true
        // Not where the drawing is done: a resized widget should not have to wait for a slow server.
        thread(name = "refresh") {
            Widgets.fetch(this)
            Widgets.later {
                val wait = Widgets.update(this)
                isRunning = false
                // Still due if it failed, or if the app went to another place meanwhile.
                jobFinished(job, wait == 0L)
                // The main thread is what ends this job. The next one would stop it if it came earlier.
                if (wait != null && wait > 0) Handler(mainLooper).post { schedule(applicationContext, wait) }
            }
        }
        return true
    }

    /** Android wants the network or the power back. True asks for another go later. */
    override fun onStopJob(job: JobParameters): Boolean {
        isRunning = false
        return true
    }

    internal companion object {
        private const val ID = 1

        /** After a failure. Every further one in a row adds as much again. */
        private const val PAUSE_MS = 5 * 60 * 1000L

        @Volatile private var isRunning = false

        /** In [wait] seconds, or when Android next lets it. Takes the place of a job that is still waiting. */
        fun schedule(context: Context, wait: Long) {
            // It would be stopped half-way.
            if (isRunning) return
            val job = JobInfo.Builder(ID, ComponentName(context, RefreshJob::class.java))
                .setMinimumLatency(wait * 1000)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setBackoffCriteria(PAUSE_MS, JobInfo.BACKOFF_POLICY_LINEAR)
            context.getSystemService(JobScheduler::class.java).schedule(job.build())
        }

        fun cancel(context: Context) = context.getSystemService(JobScheduler::class.java).cancel(ID)
    }
}
