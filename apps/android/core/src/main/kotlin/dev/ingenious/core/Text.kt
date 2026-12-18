package dev.ingenious.core

import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * Fills a catalogue message's `{name}` placeholders (ADR 0026). A
 * placeholder with no value is left as written, so a missing value shows
 * rather than vanishing.
 */
fun String.fill(vararg values: Pair<String, Any?>): String {
    if (values.isEmpty() || !contains('{')) return this
    val byName = values.toMap()
    return Regex("""\{([A-Za-z][A-Za-z0-9_]*)\}""").replace(this) { match ->
        val name = match.groupValues[1]
        if (byName.containsKey(name)) byName[name].toString() else match.value
    }
}

/**
 * The language chosen on the host, from `GET /api/settings/interface`
 * (#641): a BCP 47 code such as `ta` or `zh-Hans`, or null when nobody has
 * chosen one and the phone follows its own language.
 */
fun hostLanguage(preferences: JsonElement?): String? {
    val language = (preferences as? JsonObject)?.get("language") as? JsonPrimitive ?: return null
    if (!language.isString) return null
    val code = language.content.trim()
    return code.takeIf { Regex("""^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$""").matches(it) }
}
