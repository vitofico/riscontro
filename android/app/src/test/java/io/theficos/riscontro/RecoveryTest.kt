package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test

class RecoveryTest {
    @Test fun reconnectCannotResumeAnInterruptedSpeechRun() {
        val playback = SpeechRun()
        val beforeDisconnect = playback.generation
        playback.cancel()
        assertFalse(playback.accepts(beforeDisconnect))
        // Reconnecting produces no new play request. Even after an explicit
        // new run, delayed utterance callbacks from the old run stay stale.
        val next = playback.generation
        assertTrue(playback.accepts(next))
        assertFalse(playback.accepts(beforeDisconnect))
    }

    @Test fun distinguishStorageFromIncompatibleData() {
        assertEquals(R.string.storage_unavailable, unlockProblem(java.io.IOException()))
        assertEquals(R.string.incompatible_snapshot, unlockProblem(kotlinx.serialization.SerializationException("invalid")))
    }

    @Test fun aRestartReconstructsTheSameNotificationReceipt() {
        val previous = receiptKey("one", setOf("a:1","b:1"))
        assertEquals(previous, receiptKey("one", setOf("b:1","a:1")))
        assertNotEquals(previous, receiptKey("two", setOf("a:1","b:1")))
        assertNotEquals(previous, receiptKey("one", setOf("a:1","b:2")))
    }

    @Test fun oldOfflineSnapshotAndRenamedStoryStayReadable() {
        val old = """{"edition":{"events":[{"id":"new","aliases":["old"],"version":2,
          "title":"Headline","date":"2026-03-01","topic":"Local","country":"IT","sources":[]}],
          "budget":{"spent":0,"limit":5,"automatic":50}},"announced":["old:2"]}"""
        val state = json.decodeFromString(Snapshot.serializer(), old)
        assertTrue(state.exportedVersions.isEmpty())
        assertTrue("new:2" in state.currentReceipts())
        assertEquals(setOf("new:2"), deliveredIds(state.currentReceipts(), setOf("new:2")) {
            error("Alias migration posted a duplicate alert")
        })
        assertFalse("new:2" in state.copy(announced=setOf("old:1")).currentReceipts())
        val edition = state.edition!!
        val split = edition.copy(events=edition.events + edition.events.first().copy(id="another"))
        assertFalse("new:2" in state.copy(edition=split).currentReceipts())
    }

    @Test fun previousItalianCacheHidesForeignCardsUntilTranslated() {
        val spanish = Source("r", "El Mundo", "es", "Noticias", "2026-12-25", text = "El presidente", local_only = true)
        val old = Story("es", 1, spanish.title, spanish.date, "Esteri", "WORLD", listOf(spanish))
        val translated = old.copy(id = "it", title = "Notizie", display_lang = "it", summary = "El Mundo · ES — El presidente")
        val data = Snapshot(editionLanguage = "it", edition = Edition(listOf(old,translated), Budget(0, 10, 0), live = true),
            editionTag = "old", lastRefresh = 123L)
        val filtered = data.withItalianCards()
        val card = filtered.edition!!.events.single()
        assertEquals("Notizie", card.title)
        assertEquals("", card.summary)
        assertEquals(spanish, card.sources.single())
        assertNull(filtered.editionTag)
        // The only published lead is unavailable, but the translated story is still readable.
        val plan = EditorialEdition(old.date, listOf(EditorialItem(old.id, listOf(old.id))))
        val restored = data.copy(edition = data.edition!!.copy(editorial = plan)).withItalianCards()
        assertEquals(plan.copy(items = emptyList()), restored.edition!!.editorial)
        assertEquals(listOf(card), restored.edition!!.events)
        assertEquals(2, data.copy(editionLanguage = "es").withItalianCards().edition!!.events.size)
    }

    @Test fun sanitizingOneExcerptPreservesTheOfflineEditionAndOnlyVisibleLinks() {
        val source = Source("r", "Daily", "en", "Original", "2026-12-25", text = "Original excerpt")
        val story = Story("a", 1, "Titolo", source.date, "Esteri", "WORLD", listOf(source),
            display_lang = "it", summary = source.text)
        val keep = EditorialConnection("a", "b", "Commercio")
        val remove = EditorialConnection("b", "c", "Scuola")
        val plan = EditorialEdition(source.date, listOf(
            EditorialItem("a", listOf("a", "c")), EditorialItem("b", listOf("b"), remove),
            EditorialItem("c", listOf("c"))), listOf(keep, remove))
        val issue = Edition(listOf(story, story.copy(id = "b"), story.copy(id = "c", display_lang = "en")),
            Budget(0, 0, 0), live = true, editorial = plan)
        val restored = Snapshot(editionLanguage = "it", edition = issue).withItalianCards()
        val visible = requireNotNull(restored.edition)
        assertTrue(visible.events.all { it.summary.isEmpty() })
        assertEquals(plan.copy(items = listOf(EditorialItem("a",listOf("a")), EditorialItem("b",listOf("b"))),
            connections = listOf(keep)), visible.editorial)
        assertEquals(restored, restored.withItalianCards())
    }

    @Test fun onlyCredentialsSuggestAnAccountProblem() {
        for ((failure, expected) in listOf(
            Failure(400, "unsupported_response") to R.string.reading_unverified,
            Failure(400, "invalid_evidence") to R.string.ai_evidence,
            Failure(409, "stale") to R.string.story_changed,
            Failure(409, "busy") to R.string.ai_busy,
            Failure(401, "token") to R.string.ai_key,
            Failure(503, "model_rate_limited") to R.string.ai_unavailable,
            Failure(429, "exhausted") to R.string.allowance_exhausted,
            Failure(429, "rate_limited") to R.string.too_many_attempts,
            Failure(429, null) to R.string.limited,
            Failure(503, "database") to R.string.server_unavailable,
            Failure(502, null) to R.string.server_unavailable,
            Failure(400, null) to R.string.invalid,
            Failure(401, "credentials") to R.string.rejected
        )) {
            assertEquals(expected, failure.messageId())
            assertFalse(failure.invalidatesSession())
        }
    }

    private val session = Session("https://news.example.org", "cookie", "reader", "Reader", Long.MAX_VALUE)

    @Test fun aLateScrollNeverCreditsTheIdleGap() {
        val exposure = ReadingExposure()
        exposure.reset(10L)
        assertEquals(30_000L, exposure.touch(100_010L))
        assertEquals(32_000L, exposure.touch(102_010L))
        exposure.reset(120_000L)
        assertEquals(3_000L, exposure.touch(123_000L))
    }

    @Test fun queuedQuestionsRequireTheSameAccountAndSelectedEditionLanguage() {
        val request = Snapshot(session = session, profile = Profile(language = "it"), editionLanguage = "it")
        val edited = request.copy(profile = Profile(language = "es"))
        assertTrue(request.canDispatch(request))
        assertFalse(edited.canDispatch(request))
        assertFalse(edited.canDispatch(edited))
        assertFalse(request.copy(session = null).canDispatch(request))
        assertFalse(edited.copy(editionLanguage = "es").canDispatch(request))
    }

    @Test fun failedDeletionStillAttemptsOtherIndependentCleanup() {
        val steps = mutableListOf<Int>()
        assertFalse(attemptAll(
            { steps.add(1); error("failed") },
            { steps.add(2) },
            { steps.add(3); error("failed") },
            { steps.add(4) }
        ))
        assertEquals(listOf(1, 2, 3, 4), steps)
        assertTrue(attemptAll({ steps.clear() }))
    }

    @Test fun failedSessionWriteRevokesOnceAndPreservesOriginalError() {
        var attempts = 0
        val error = assertThrows(IllegalStateException::class.java) {
            persistSession(session, { error("write failed") }) {
                assertSame(session, it)
                attempts++
                error("revoke failed")
            }
        }
        assertEquals("write failed", error.message)
        assertEquals(1, attempts)
        persistSession(session, { assertEquals(session, it.session) }) { attempts++ }
        assertEquals(1, attempts)
    }

    @Test fun sessionExpiryRequiresAnAuthoritativeResponse() {
        assertTrue(Failure(401, "session").invalidatesSession())
        assertTrue(Failure(409, "identity_changed").invalidatesSession())
        assertFalse(Failure(503, "session").invalidatesSession())
        assertFalse(Failure(401, "token").invalidatesSession())
        assertFalse(Failure(500, "identity_changed").invalidatesSession())
    }

    @Test fun malformedCallbackDoesNotInvalidateAnOtherwiseLiveAttempt() {
        val pending = Pending(session.origin, "test", 100)
        val code = "c".repeat(64)
        assertFalse(pending.accepts(null, 100))
        assertFalse(pending.accepts("invalid", 101))
        assertTrue(pending.accepts(code, 300100))
        assertFalse(pending.accepts(code, 300101))
        assertFalse(pending.accepts(code, 99))
    }

    @Test fun quietCommitsHoldTheOriginalOrderAndRespectEvidenceBoundaries() {
        val story = Story("a",1,"A","2026-03-07","News","IT",emptyList())
        val edition = Edition(listOf(story),Budget(0,0,0))
        val old = Snapshot(session, edition = edition, editionLanguage = "en")
        val answer = Answer("a",1,"en","Why?",emptyList())
        val start = Screen(old,answer = answer)
        val additional = story.copy(id="b")
        val next = old.copy(edition = edition.copy(events = listOf(additional,story)), editionTag = "next")
        val pending = start.commitEdition(next,true,true)
        assertSame(edition,pending.held)
        assertEquals(edition,pending.displayed().snapshot.edition)
        assertNull(pending.displayed().snapshot.editionTag)
        assertEquals("next",pending.snapshot.editionTag)
        assertSame(answer,pending.revealEdition().answer)
        val later = next.copy(edition = edition.copy(events = listOf(additional,story.copy(version=2))))
        val two = pending.commitEdition(later,true,true)
        assertEquals(1,two.newStories())
        assertSame(edition,two.held)
        assertSame(answer,two.answer)
        assertNull(two.revealEdition().answer)
        assertNull(two.commitEdition(later,true,false).held)
        for (incompatible in listOf(next.copy(session=null), next.copy(editionLanguage="it"),
            next.copy(edition=edition.copy(sources=Selection(emptyList(),listOf("muted")))))) {
            val result = two.commitEdition(incompatible,true,true)
            assertNull(result.held)
            assertNull(result.answer)
        }
    }

    @Test fun frontPageCountsOnlyRelevantStoriesAndResumesTheMostRecent() {
        val first = Story("a",1,"A","2026-03-07","News","IT",emptyList())
        val stories = listOf(first,first.copy(id="b"),first.copy(id="c",version=2),first.copy(id="d"))
        val snapshot = Snapshot(session, edition = Edition(stories, Budget(0,0,0)),
            profile = Profile(read = mapOf("a" to first.cursor(), "c" to first.cursor())),
            checkpoints = mapOf("d" to Checkpoint(100,1,1,0)))
        val all = snapshot.frontPage(stories,Refinements(),emptySet())
        assertEquals(4,all.total)
        assertEquals(3,all.unread)
        assertEquals("d",all.resume?.id)
        assertEquals(ReadingState.UPDATED,snapshot.readingState(stories[2]))
        val filtered = snapshot.frontPage(stories,Refinements(unread=true),setOf("b:1","d:1"))
        assertEquals(listOf("c"),filtered.stories.map { it.id })
        assertNull(filtered.resume)
        // A hidden story returns with new evidence, including in the count of new stories.
        assertEquals(listOf("a","c","d"),snapshot.frontPage(stories,Refinements(),setOf("b:1","c:1")).stories.map { it.id })
        val waiting = Screen(snapshot, held = Edition(listOf(first), Budget(0,0,0)))
        assertEquals(2,waiting.newStories(dismissed = setOf("b:1","c:1")))
        assertTrue(snapshot.acceptsRefresh(snapshot))
        assertFalse(snapshot.copy(session=null).acceptsRefresh(snapshot))
        assertFalse(snapshot.edit(Edit("saved","a",true)).acceptsRefresh(snapshot))
        assertFalse(snapshot.excluding(listOf("paper")).acceptsRefresh(snapshot))
    }

    @Test fun refusedSignInIsReportedWithoutSpendingTheAttempt() {
        val pending = Pending(session.origin, "test", 100)
        val code = "a".repeat(64)
        assertNull(pending.callbackProblem(code, false, 200))
        assertEquals(R.string.login_refused, pending.callbackProblem(null, true, 200))
        assertEquals(R.string.invalid, pending.callbackProblem("invalid", false, 200))
        assertEquals(R.string.invalid, pending.callbackProblem(null, false, 200))
        assertEquals(R.string.login_expired, pending.callbackProblem(null, true, 400_000))
    }

    @Test fun onlyMessagesWithoutTheirOwnRecoveryCanBeDismissed() {
        assertTrue(Screen(problem = R.string.offline).canDismissProblem())
        for (problem in listOf(null, R.string.cleanup_failed, R.string.unlock_failed, R.string.vault_key_missing,
                R.string.incompatible_snapshot, R.string.storage_unavailable)) {
            assertFalse(Screen(problem = problem).canDismissProblem())
        }
    }

    @Test fun backwardsTimeRefreshesButFreshSnapshotStaysQuiet() {
        val saved = Snapshot(session = session, lastRefresh = 100_000)
        assertTrue(saved.needsRefresh(99_999))
        assertFalse(saved.needsRefresh(100_000))
        assertFalse(saved.needsRefresh(100_000 + REFRESH_INTERVAL_MS))
        assertTrue(saved.needsRefresh(100_001 + REFRESH_INTERVAL_MS))
        assertTrue(saved.edit(Edit("saved", "news", true)).needsRefresh(100_001))
        assertFalse(Snapshot().needsRefresh(100_000))
    }

    @Test fun blockedNotificationsDoNotSwallowCurrentUpdates() {
        val updates = setOf("a:2", "b:2")
        val pending = deliveredIds(setOf("a:1", "b:2"), updates) { false }
        assertEquals(setOf("b:2"), pending)
        val posted = deliveredIds(pending, updates) { true }
        assertEquals(updates, posted)
        assertEquals(posted, deliveredIds(posted, updates) { error("duplicate notification") })
        assertEquals(emptySet<String>(), deliveredIds(posted, emptySet()) { error("empty digest") })
    }

    @Test fun enablingTwicePreservesUnsentChanges() {
        val event = Story("a", 1, "Headline", "2026-01-02", "Local", "IT", emptyList())
        val edition = Edition(listOf(event), Budget(0, 5, 0))
        val enabled = Snapshot(session, edition = edition, profile = Profile(following = listOf("a")))
            .notificationsEnabled(true)
        assertEquals(setOf("a:1"), enabled.announced)
        val changed = enabled.copy(edition = edition.copy(events = listOf(event.copy(version = 2))))
        assertSame(changed, changed.notificationsEnabled(true))
        assertEquals(setOf("a:2"), changed.updates() - changed.announced)
        assertTrue(changed.notificationsEnabled(false).announced.isEmpty())
    }

    @Test fun sessionAndPendingDiagnosticsOmitSecrets() {
        val secret = "private-canary"
        assertFalse(Snapshot(session = session.copy(cookie = secret)).toString().contains(secret))
        val pending = Pending(session.origin, secret, 100)
        assertFalse(Snapshot(pending = pending).toString().contains(secret))
        assertThrows(IllegalArgumentException::class.java) { Snapshot(session, pending) }
    }

    @Test fun mutingRemovesBothActiveAndArchivedEvidenceAndInvalidatesTheValidator() {
        val source = Source("source", "A", "en", "Report", "2026-01-02")
        val kept = Story("id", 1, "Headline", "2026-01-02", "Local", "IT", listOf(source))
        val excluded = kept.copy(id = "other", sources = listOf(source.copy(outlet = "B")))
        val mixed = kept.copy(id = "mixed", sources = kept.sources + excluded.sources)
        val stories = listOf(kept, excluded, mixed)
        val edition = Edition(stories, Budget(0, 5, 0), sources = Selection(listOf("A", "B"), emptyList()))
        val snapshot = Snapshot(session, edition = edition, archived = stories, editionTag = "old", lastRefresh = 1)
        val uncertain = snapshot.excluding(listOf("B"), confirmed = false)
        assertEquals(edition.sources, uncertain.edition?.sources)
        assertEquals(listOf(kept), uncertain.edition?.events)
        assertNull(uncertain.editionTag)
        val result = snapshot.excluding(listOf("B"))
        assertNull(result.editionTag)
        assertEquals(0L, result.lastRefresh)
        assertEquals(listOf(kept), result.edition?.events)
        assertEquals(listOf(kept), result.archived)
        assertEquals(listOf("B"), result.edition?.sources?.muted)
        assertNull(snapshot.withLocalEdition(edition.copy(budget = Budget(1, 5, 0))).editionTag)
        assertSame(session, result.session)
        val edits = listOf(Edit("saved", "id", true))
        val recovered = snapshot.copy(edits = edits).withoutEvidence()
        assertEquals(edits, recovered.edits)
        assertSame(session, recovered.session)
        assertNull(recovered.edition)
        assertNull(recovered.editionTag)
        assertTrue(recovered.archived.isEmpty())
    }

    @Test fun aSlowServerIsNotReportedAsOffline() {
        assertEquals(R.string.timed_out, java.net.SocketTimeoutException().messageId())
        assertEquals(R.string.timed_out, java.io.InterruptedIOException("timeout").messageId())
        assertEquals(R.string.inference_timed_out, InferenceTimeout().messageId())
        assertEquals(R.string.offline, java.net.UnknownHostException().messageId())
    }

    @Test fun failureLogNamesTheCauseWithoutContent() {
        val reply = Failure(503, "database").diagnostic()
        assertTrue(reply, reply.startsWith("io.theficos.riscontro.Failure 503 database at io.theficos.riscontro.RecoveryTest."))
        assertFalse("private" in Failure(400, "A private question").diagnostic())
        val local = IllegalStateException("A private question").diagnostic()
        assertTrue(local, local.startsWith("java.lang.IllegalStateException at io.theficos.riscontro.RecoveryTest."))
        assertFalse("private" in local)
    }
}
