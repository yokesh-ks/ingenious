package dev.ingenious.android.ui

import androidx.compose.runtime.Composable
import dev.ingenious.android.R
import dev.ingenious.core.ChatFailure

/** What to tell the user when the host didn't do what the phone asked. */
@Composable
fun failureText(failure: ChatFailure, host: String): String = when (failure) {
    ChatFailure.Unreachable -> tr(R.string.android_failure_unreachable, "host" to host)
    ChatFailure.NotAllowed -> tr(R.string.android_failure_notAllowed)
    ChatFailure.Gone -> tr(R.string.android_failure_gone)
    is ChatFailure.Refused -> if (failure.reason != null) {
        tr(R.string.android_failure_refusedBecause, "reason" to failure.reason)
    } else {
        tr(R.string.android_failure_refused, "status" to failure.status)
    }
}
