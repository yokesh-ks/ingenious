package dev.ingenious.android.ui

import androidx.annotation.PluralsRes
import androidx.annotation.StringRes
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.pluralStringResource
import androidx.compose.ui.res.stringResource
import dev.ingenious.core.fill

/** A catalogue string with its `{name}` placeholders filled (#653). */
@Composable
fun tr(@StringRes id: Int, vararg values: Pair<String, Any?>): String = stringResource(id).fill(*values)

/** A counted catalogue string; `{count}` is filled with [count]. */
@Composable
fun trn(@PluralsRes id: Int, count: Int, vararg values: Pair<String, Any?>): String =
    pluralStringResource(id, count).fill("count" to count, *values)
