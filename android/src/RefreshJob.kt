package io.github.bitmvk.weathernot

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.os.Handler
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread

class RefreshJob : JobService() {
    override fun onStartJob(job: JobParameters): Boolean {
        running = job
        fetchBesideTheDrawingSoThatResizingAWidgetNeverWaitsForAServer(job)
        val goesOnInTheBackground = true
        return goesOnInTheBackground
    }

    private fun fetchBesideTheDrawingSoThatResizingAWidgetNeverWaitsForAServer(job: JobParameters) {
        thread(name = "refresh") {
            Widgets.fetchBlocking(this)
            Widgets.later { finish(job, Widgets.drawAll(this)) }
        }
    }

    private fun finish(job: JobParameters, next: NextUpdate) {
        val noLaterJobHasStarted = running === job
        if (noLaterJobHasStarted) running = null
        val isStillDue = next == NextUpdate.DueIn(seconds = 0)
        val shouldRunAgain = isStillDue || next == NextUpdate.TryAgainAfterAFailure
        jobFinished(job, shouldRunAgain)
        if (!shouldRunAgain) onceTheMainThreadHasEndedThisJob { schedule(applicationContext, next) }
    }

    private fun onceTheMainThreadHasEndedThisJob(work: () -> Unit) = Handler(mainLooper).post(work)

    override fun onStopJob(anotherCopyOfTheJobThatStarted: JobParameters): Boolean {
        running = null
        val shouldRunAgain = true
        return shouldRunAgain
    }

    internal companion object {
        private const val ID = 1

        private val PAUSE_THAT_GROWS_WITH_EVERY_FAILURE_IN_MS = TimeUnit.MINUTES.toMillis(5)

        @Volatile private var running: JobParameters? = null

        fun schedule(context: Context, next: NextUpdate) = when (next) {
            NextUpdate.NotWanted -> Unit
            is NextUpdate.DueIn -> scheduleIn(context, TimeUnit.SECONDS.toMillis(next.seconds))
            NextUpdate.TryAgainAfterAFailure -> scheduleIn(context, PAUSE_THAT_GROWS_WITH_EVERY_FAILURE_IN_MS)
        }

        private fun scheduleIn(context: Context, milliseconds: Long) {
            val wouldStopTheOneThatIsRunning = running != null
            if (wouldStopTheOneThatIsRunning) return
            val job = JobInfo.Builder(ID, ComponentName(context, RefreshJob::class.java))
                .setMinimumLatency(milliseconds)
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                .setBackoffCriteria(PAUSE_THAT_GROWS_WITH_EVERY_FAILURE_IN_MS, JobInfo.BACKOFF_POLICY_LINEAR)
            context.getSystemService(JobScheduler::class.java).schedule(job.build())
        }

        fun cancel(context: Context) = context.getSystemService(JobScheduler::class.java).cancel(ID)
    }
}
