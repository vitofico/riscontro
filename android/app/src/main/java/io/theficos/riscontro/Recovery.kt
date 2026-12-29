package io.theficos.riscontro

// Cleanup steps are independent. In particular a failed key removal must not
// prevent deletion of rows, or cancellation of the outstanding digest.
internal fun attemptAll(vararg steps: () -> Unit): Boolean {
    var complete = true
    for (step in steps) {
        try {
            step()
        } catch (_: Exception) {
            complete = false
        }
    }
    return complete
}

internal fun Pending.validAt(now: Long) = now - issued in 0L..300_000L
internal fun Pending.accepts(code: String?, now: Long) =
    validAt(now) && code != null && Regex("[0-9a-f]{64}").matches(code)

// Leave a little slack for a 30-minute periodic job that runs early.
internal const val REFRESH_INTERVAL_MS = 25 * 60_000L
internal fun Snapshot.missingEdition() = session != null && (edition == null || editionLanguage != profile.language)
internal fun Snapshot.needsRefresh(now: Long) =
    session != null && (edits.isNotEmpty() || lastRefresh == 0L || now - lastRefresh !in 0L..REFRESH_INTERVAL_MS)

internal fun Snapshot.notificationsEnabled(enabled: Boolean) =
    if (enabled == notifications) this else copy(notifications = enabled, announced = if (enabled) updates() else emptySet())

// Advance only after successful posting. Prune old IDs even if the remaining
// updates could not be delivered. A muted channel must not swallow a new item.
internal fun deliveredIds(previous: Set<String>, current: Set<String>, post: () -> Boolean): Set<String> {
    if (current.any { it !in previous } && post()) return current
    return previous.intersect(current)
}

// The browser redirect is public, so any page can open it. A refusal must not
// consume the pending attempt. A new attempt replaces it and it expires by itself.
internal fun Pending.callbackProblem(code: String?, refused: Boolean, now: Long): Int? = when {
    !validAt(now) -> R.string.login_expired
    refused -> R.string.login_refused
    !accepts(code, now) -> R.string.invalid
    else -> null
}

// The reader can wait these out while a downloaded edition stays readable.
internal val quietProblems = setOf(R.string.offline, R.string.timed_out, R.string.server_unavailable)

internal fun Exception.messageId() = when (this) {
    is UnsavedSnapshot -> R.string.vault_unsaved
    is ResponseTooLarge -> R.string.response_too_large
    is javax.net.ssl.SSLException -> R.string.connection_security
    is android.content.ActivityNotFoundException -> R.string.browser_missing
    is Failure -> messageId()
    is InferenceTimeout -> R.string.inference_timed_out
    is java.io.InterruptedIOException -> R.string.timed_out
    is java.io.IOException -> R.string.offline
    else -> R.string.invalid
}

// Enough to trace a failure with adb. Messages can contain addresses, titles or
// questions, and a server error code is logged only if it looks like one.
internal fun Throwable.diagnostic(): String {
    val reply = (this as? Failure)?.let { " " + it.status + " " + (it.code?.takeIf(Regex("[a-z_]{1,40}")::matches) ?: "-") }.orEmpty()
    val frame = stackTrace.firstOrNull { it.className.startsWith("io.theficos.riscontro.") }
    return javaClass.name + reply + (if (frame == null) "" else " at $frame")
}

internal fun Failure.messageId() = when {
    code == "rate_limited" -> R.string.too_many_attempts
    code == "exhausted" -> R.string.allowance_exhausted
    status == 429 -> R.string.limited
    code == "credentials" -> R.string.rejected
    code == "stale" || code == "missing" -> R.string.story_changed
    code == "busy" -> R.string.ai_busy
    code == "unsupported_response" -> R.string.reading_unverified
    code == "invalid_evidence" -> R.string.ai_evidence
    code == "token" -> R.string.ai_key
    code == "model" || code == "model_rate_limited" -> R.string.ai_unavailable
    status >= 500 -> R.string.server_unavailable
    else -> R.string.invalid
}

internal fun Failure.invalidatesSession() =
    (status == 401 && code == "session") || (status == 409 && code == "identity_changed")

internal inline fun persistSession(session: Session, persist: (Snapshot) -> Unit, revoke: (Session) -> Unit) {
    try {
        persist(Snapshot(session = session))
    } catch (e: Exception) {
        try {
            revoke(session)
        } catch (revokeError: Exception) {
            e.addSuppressed(revokeError)
        }
        throw e
    }
}

// Carry receipts only to a single surviving alias at the same evidence version.
internal fun Snapshot.currentReceipts(): Set<String> {
    val stories = edition?.events.orEmpty()
    val active = stories.map { it.id }.toSet()
    val owners = stories.flatMap { it.aliases.distinct() }.groupingBy { it }.eachCount()
    val receipts = announced.toMutableSet()
    for (story in stories) {
        if (story.aliases.any { it !in active && owners[it] == 1 && "$it:${story.readingVersion}" in announced })
            receipts.add("${story.id}:${story.readingVersion}")
    }
    return receipts
}

internal fun unlockProblem(error: Exception) = when (error) {
    is kotlinx.serialization.SerializationException -> R.string.incompatible_snapshot
    is MissingDeviceKey, is android.security.keystore.KeyPermanentlyInvalidatedException -> R.string.vault_key_missing
    is java.io.IOException, is android.database.sqlite.SQLiteException -> R.string.storage_unavailable
    else -> R.string.unlock_failed
}

internal fun receiptKey(session: String, updates: Set<String>): String {
    val input = (listOf(session) + updates.sorted()).joinToString("") { it.length.toString() + ":" + it }
    return java.security.MessageDigest.getInstance("SHA-256").digest(input.toByteArray()).joinToString("") { "%02x".format(it) }
}

internal fun android.app.NotificationManager.alreadyDelivered(id: Int, key: String) =
    activeNotifications.any { it.id == id && it.notification.extras?.getString("receipt") == key }
