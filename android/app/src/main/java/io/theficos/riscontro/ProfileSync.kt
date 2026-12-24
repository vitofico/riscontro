package io.theficos.riscontro

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonPrimitive

internal data class SyncedProfile(val profile: Profile, val initialEdition: Pair<Edition, String?>?, val conflicted: Boolean, val followSystem: Boolean)

// Saving edits must not depend on edition availability. Only the first profile
// needs an edition to supply default countries. Rebase against a fresh revision
// after conflicts, and skip the PUT if a lost acknowledgement already committed.
internal fun Api.syncProfile(snapshot: Snapshot, fallback: String): SyncedProfile {
    for (attempt in 1..3) {
        val remote = profile()
        val merged = merge(remote, snapshot.edits, fallback)
        // The device preference stays in the encrypted snapshot. Never send a
        // synthetic "system" value or replace another device’s explicit language.
        val remoteLanguage = remote.profile?.get("language")?.jsonPrimitive?.content.orEmpty()
        val followSystem = snapshot.followSystem ?: (remoteLanguage !in languages &&
            snapshot.edits.none { it.field == "language" })
        val requestedLanguage = if (followSystem) fallback else merged.language
        // A conflict may also mean source visibility changed on another
        // device. Never return an edition from a previous revision.
        val initial = if (merged.initialized) null else edition(requestedLanguage, snapshot)
        val preferences = if (merged.initialized) merged else merged.copy(
            initialized = true, pins = merged.pins.ifEmpty { checkNotNull(initial).first.defaultCountries })
        val result = try {
            if (snapshot.edits.isEmpty() && remote.profile != null && merged.initialized) remote
            else {
                val full = payload(remote, preferences)
                // Leave an unset account language unset when saving unrelated preferences.
                val proposed = if (followSystem && remoteLanguage !in languages)
                    full.copy(profile = JsonObject(checkNotNull(full.profile) - "language")) else full
                if (proposed.profile == remote.profile) remote else save(proposed)
            }
        } catch (e: Failure) {
            if (e.status == 409 && e.code == "conflict" && attempt < 3) continue
            throw e
        }
        val committed = if (result === remote) merged else merge(result, emptyList(), fallback)
        val local = if (followSystem) committed.copy(language = fallback) else committed
        return SyncedProfile(local, initial.takeIf { requestedLanguage == local.language }, attempt > 1, followSystem)
    }
    error("Unreachable retry state")
}
