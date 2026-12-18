package dev.ingenious.android.data

import android.content.Context
import dev.ingenious.core.QueueStore

/**
 * Keeps the offline queue (#595) in app-private preferences. It holds
 * message text and approval answers, never the pairing token.
 */
class QueuePrefs(context: Context) : QueueStore {
    private val preferences = context.getSharedPreferences("queue", Context.MODE_PRIVATE)

    override fun load(): String? = preferences.getString(KEY, null)

    override fun save(text: String) {
        preferences.edit().putString(KEY, text).apply()
    }

    private companion object {
        const val KEY = "state"
    }
}
