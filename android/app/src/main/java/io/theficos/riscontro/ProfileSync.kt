package io.theficos.riscontro

internal data class SyncedProfile(val profile: Profile, val initialEdition: Pair<Edition, String?>?)

// Saving edits must not depend on edition availability. Only the first profile
// needs an edition to supply default countries. Rebase against a fresh revision
// after conflicts, and skip the PUT if a lost acknowledgement already committed.
internal fun Api.syncProfile(snapshot: Snapshot, fallback: String): SyncedProfile {
    for (attempt in 1..3) {
        val remote = profile()
        val merged = merge(remote, snapshot.edits, fallback)
        // A conflict may also mean source visibility changed on another
        // device. Never return an edition from a previous revision.
        val initial = if (merged.initialized) null else edition(merged.language, snapshot)
        val preferences = if (merged.initialized) merged else merged.copy(
            initialized = true, pins = merged.pins.ifEmpty { checkNotNull(initial).first.defaultCountries })
        val result = try {
            if (snapshot.edits.isEmpty() && remote.profile != null && merged.initialized) remote
            else {
                val proposed = payload(remote, preferences)
                if (proposed.profile == remote.profile) remote else save(proposed)
            }
        } catch (e: Failure) {
            if (e.status == 409 && e.code == "conflict" && attempt < 3) continue
            throw e
        }
        val committed = if (result === remote) merged else merge(result, emptyList(), fallback)
        return SyncedProfile(committed, initial.takeIf { merged.language == committed.language })
    }
    error("Unreachable retry state")
}
