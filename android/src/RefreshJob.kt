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
        // Not where the drawing is done: a resized widget should not have to wait for a slow server.
        thread(name = "refresh") {
            Widgets.fetch(this)
            Widgets.later {
                Widgets.update(this)
                // If it failed, the next hour is soon enough to try again.
                jobFinished(job, false)
            }
        }
        return true
    }

    /** Android wants the network or the power back. True asks for another go later. */
    override fun onStopJob(job: JobParameters) = true

    internal companion object {
        private const val ID = 1

        fun schedule(context: Context) {
            val jobs = context.getSystemService(JobScheduler::class.java)
            // Asking again would stop one that is running.
            if (jobs.getPendingJob(ID) != null) return
            val job = JobInfo.Builder(ID, ComponentName(context, RefreshJob::class.java))
            jobs.schedule(job.setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY).build())
        }

        fun cancel(context: Context) = context.getSystemService(JobScheduler::class.java).cancel(ID)
    }
}
