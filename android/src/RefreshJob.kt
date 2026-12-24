package io.github.bitmvk.weathernot

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import kotlin.concurrent.thread

/** Downloads the forecast for the home screen as soon as there is a network, and draws it. */
class RefreshJob : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        isRunning = true
        // Not where the drawing is done: a resized widget should not have to wait for a slow server.
        thread(name = "refresh") {
            Widgets.fetch(this)
            Widgets.later {
                // Still due if it failed, or if the app went to another place meanwhile.
                val again = Widgets.update(this)
                isRunning = false
                jobFinished(job, again)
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

        /** Takes the place of a job that waits to try again, so that one goes now. */
        fun schedule(context: Context) {
            // It would be stopped half-way.
            if (isRunning) return
            val job = JobInfo.Builder(ID, ComponentName(context, RefreshJob::class.java))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setBackoffCriteria(PAUSE_MS, JobInfo.BACKOFF_POLICY_LINEAR)
            context.getSystemService(JobScheduler::class.java).schedule(job.build())
        }

        fun cancel(context: Context) = context.getSystemService(JobScheduler::class.java).cancel(ID)
    }
}
