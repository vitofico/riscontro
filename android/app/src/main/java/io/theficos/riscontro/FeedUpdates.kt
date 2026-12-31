package io.theficos.riscontro

internal fun Snapshot.acceptsRefresh(base: Snapshot): Boolean =
    session != null && session == base.session && edition === base.edition &&
        editionLanguage == base.editionLanguage && editionTag == base.editionTag &&
        lastRefresh == base.lastRefresh && profile == base.profile && edits.isEmpty() &&
        followSystem == base.followSystem

// Persist the latest edition immediately. Only the displayed list stays pinned
// while the reader is using it. Never reuse that list as a network base.
internal fun Screen.commitEdition(next: Snapshot, refreshed: Boolean, hold: Boolean): Screen {
    val old = held ?: snapshot.edition
    val fresh = next.edition
    val sameReader = snapshot.session == next.session
    val screen = copy(snapshot = next, retryEdits = if (sameReader) retryEdits else emptyList())
    if (!sameReader || snapshot.editionLanguage != next.editionLanguage ||
        old == null || fresh == null || old.sources != fresh.sources) {
        return screen.copy(held = null, answer = null, preview = null, previewId = null, across = null)
    }
    if (!refreshed) return screen
    if (hold && old.events.isNotEmpty() && old.events != fresh.events) return screen.copy(held = old)
    return screen.revealEdition()
}

internal fun Screen.revealEdition(): Screen {
    val edition = snapshot.edition
    fun stillCurrent(item: Answer) = item.id.startsWith("research-") ||
        edition?.events?.any { item.matches(it, snapshot.editionLanguage) } == true
    return copy(held = null, answer = answer?.takeIf(::stillCurrent), preview = preview?.takeIf(::stillCurrent))
}

internal fun Screen.displayed(): Screen {
    val old = held ?: return this
    val latest = snapshot.edition ?: return this
    return copy(snapshot = snapshot.withLocalEdition(latest.copy(events = old.events, editorial = old.editorial)))
}

internal fun Screen.newStories(filters: Refinements = Refinements(), dismissed: Set<String> = emptySet()): Int {
    val known = held?.events?.mapTo(hashSetOf()) { it.id } ?: return 0
    val matching = refineEdition(snapshot.edition?.events.orEmpty(), snapshot.profile, filters) {
        snapshot.unfinished(it) != null
    }
    val developments = held.events.mapNotNull { it.episode?.let { e -> e.key to e.step } }.toSet()
    return matching.filter { story ->
        val step = story.episode
        story.id !in known && story.revision !in dismissed && story.aliases.none { it in known } &&
            (step == null || step.rank > 0 && (step.key to step.step) !in developments)
    }.distinctBy { it.episode?.key ?: it.id }.size
}
