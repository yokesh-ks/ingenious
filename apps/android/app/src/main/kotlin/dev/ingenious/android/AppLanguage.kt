package dev.ingenious.android

import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat

/**
 * Follows the language chosen on the host (#641, #653). The connection
 * reads it on every handshake and calls [follow]; Android keeps the choice
 * for the app and recreates the screen in it.
 */
object AppLanguage {
    /**
     * Uses [code] for the app's strings, or the phone's own language when
     * it is null. Returns whether the language changed. Call it on the main
     * thread.
     */
    fun follow(code: String?): Boolean {
        val wanted = if (code == null) {
            LocaleListCompat.getEmptyLocaleList()
        } else {
            LocaleListCompat.forLanguageTags(code)
        }
        if (AppCompatDelegate.getApplicationLocales().toLanguageTags() == wanted.toLanguageTags()) return false
        AppCompatDelegate.setApplicationLocales(wanted)
        return true
    }
}
