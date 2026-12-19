package dev.ingenious.android.notify

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import dev.ingenious.android.IngeniousApp
import dev.ingenious.core.ChatFailure
import dev.ingenious.core.NotifyState
import dev.ingenious.core.Outcome
import dev.ingenious.core.listInbox
import dev.ingenious.core.planNotifications
import java.util.concurrent.TimeUnit
import kotlinx.serialization.json.Json

/**
 * Polls the host's inbox in the background and raises new events as
 * notifications (#592). Android runs it about every 15 minutes, the
 * shortest it allows, while the phone is on a network.
 */
class InboxWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val container = (applicationContext as IngeniousApp).container
        val pairing = container.pairings.pairing.value ?: return Result.success()
        // Anything queued offline goes first (#595).
        if (container.queue.items.value.isNotEmpty()) container.queue.flush(container.http, pairing)
        val prefs = applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val state = prefs.getString(STATE, null)
            ?.let { runCatching { Json.decodeFromString(NotifyState.serializer(), it) }.getOrNull() }
            ?: NotifyState()
        return when (val inbox = listInbox(container.http, pairing)) {
            is Outcome.Ok -> {
                val plan = planNotifications(state, inbox.value)
                val notifier = Notifier(applicationContext)
                notifier.createChannels()
                plan.cancel.forEach(notifier::cancel)
                plan.post.forEach(notifier::post)
                prefs.edit().putString(STATE, Json.encodeToString(NotifyState.serializer(), plan.next)).apply()
                Result.success()
            }
            // Not allowed: the host turned the inbox off for this phone; try again next time.
            is Outcome.Failed -> if (inbox.failure == ChatFailure.Unreachable) Result.retry() else Result.success()
        }
    }

    companion object {
        private const val WORK = "inbox-notifications"
        private const val PREFS = "notify"
        private const val STATE = "state"

        /** Starts polling; a running schedule is kept. */
        fun schedule(context: Context) {
            val request = PeriodicWorkRequestBuilder<InboxWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                .build()
            WorkManager.getInstance(context).enqueueUniquePeriodicWork(WORK, ExistingPeriodicWorkPolicy.KEEP, request)
        }

        /** Stops polling and forgets what was shown, as when the phone is unpaired. */
        fun cancel(context: Context) {
            WorkManager.getInstance(context).cancelUniqueWork(WORK)
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().clear().apply()
        }
    }
}
