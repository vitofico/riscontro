package io.theficos.riscontro

import org.junit.Test
import org.junit.Assert.*

class QuietTest {
    private val date = "2026-03-01"
    private val report = Source("a","One","en","Rail pass",date,text="The pass costs €29.")
    private val pass = Story("pass",1,"Regional pass",date,"Rail","IT",listOf(report),
        episode=Episode("rail","launch",2))
    private fun change(id:String, hour:String) = pass.copy(id=id, title=id,
        sources=listOf(report.copy(id=id,published_at=date+"T"+hour+":00:00Z")),episode=Episode("rail",id,1))
    private val start = change("sales","10")
    private val price = change("price","14")
    private val other = pass.copy(id="other",episode=null)
    private val watch = FollowedQuestion("pass","rail","price")
    private val read = Profile(read=mapOf("pass" to pass.cursor()))
    private val info = Insight("policy",FactCheck("scored","Rail pass",2),
        answers=listOf(QuestionAnswer("price","price",report.text)))

    @Test fun onlyChangedStepsInOrder() {
        val copy = pass.copy(id="wire")
        val rows = listOf(other,price,start,copy,pass)
        val plan = quietPlan(rows,coverageIndex(rows,read),read)
        assertTrue(plan.changes)
        assertEquals(listOf(start,price),plan.parts.single().steps)
        assertEquals(4,plan.parts.single().members.size)
        assertEquals(1,plan.minutes)
        val repeat = listOf(pass,copy)
        assertTrue(quietPlan(repeat,coverageIndex(repeat,read),read).parts.isEmpty())
        assertFalse(quietPlan(rows,coverageIndex(rows,read),read.copy(paused=true)).changes)
        assertEquals(5,quietPlan((1..12).map { other.copy(id=it.toString()) },emptyMap(),read).parts.size)
        assertTrue(quietPlan(listOf(pass.copy(version=2)),emptyMap(),read).changes)
    }

    @Test fun quietSessionFollowsProgressButCannotCrossReaderOrPrivacyChanges() {
        val user = Session("https://example.test", "mock", "id", "user", Long.MAX_VALUE)
        val snapshot = Snapshot(session = user, edition = Edition(listOf(pass), Budget(0,0,0)))
        val session = QuietSession(quietPlan(listOf(pass), emptyMap(), snapshot.profile), snapshot)
        assertTrue(session.matches(snapshot.copy(profile = read)))
        assertFalse(session.matches(snapshot.copy(session = null)))
        assertFalse(session.matches(snapshot.copy(session = user.copy(id = "other"))))
        assertFalse(session.matches(snapshot.copy(session = user.copy(origin = "https://other.example"))))
        assertFalse(session.matches(snapshot.copy(profile = read.copy(paused = true))))
        assertFalse(session.matches(snapshot.copy(profile = read.copy(retention = 0))))
        assertFalse(session.matches(snapshot.copy(profile = read.copy(clearAt = 123))))
        assertFalse(session.matches(snapshot.copy(editionLanguage = "de")))
        assertFalse(session.matches(snapshot.copy(edition = snapshot.edition!!.copy(
            sources = Selection(emptyList(), listOf("One"))))))
    }

    @Test fun completionPreservesNewVersionsAndLongArticles() {
        val rows=listOf(pass,start,price)
        val plan=quietPlan(rows,coverageIndex(rows,read),read)
        val snapshot=Snapshot(edition=Edition(rows+other,Budget(0,0,0)),profile=read,
            checkpoints=mapOf("sales" to Checkpoint(System.currentTimeMillis(),1,1,1,"full")))
        val part=plan.parts.single()
        assertEquals(listOf("price"),part.completion(snapshot).map { it.key })
        val next=snapshot.edition!!.copy(events=listOf(pass,start,price.copy(version=2)))
        val refreshed = Screen(snapshot).commitEdition(snapshot.copy(edition=next), refreshed=true, hold=true)
        assertEquals(1, refreshed.displayed().snapshot.edition!!.events.last { it.id == price.id }.version)
        assertTrue(part.completion(refreshed.snapshot).isEmpty())
        assertTrue(part.completion(snapshot.copy(profile=read.copy(paused=true))).isEmpty())
    }

    @Test fun lateWireCannotReplaceAConfirmedNewPrice() {
        val old = start.copy(insight=info.copy(answers=listOf(QuestionAnswer("price","sales","The pass costs €25."))),
            sources=start.sources.map { it.copy(text="The pass costs €25.") })
        val repeat = old.copy(id="wire",sources=old.sources.map { it.copy(published_at=date+"T19:00:00Z") })
        assertEquals(report.text,watch.resolve(listOf(repeat,pass,price.copy(insight=info),old)).quote)
    }

    @Test fun onlyVisibleAttributedAnswersFromTheSameEvent() {
        val cited=price.copy(insight=info)
        assertNull(watch.resolve(listOf(pass, cited.copy(episode=null))).quote)
        assertEquals(report.text, watch.resolve(listOf(pass,cited)).quote)
        assertNull(watch.resolve(listOf(cited.copy(sources=emptyList()))).quote)
        assertNull(watch.resolve(listOf(cited.copy(sources=listOf(price.sources.first().copy(text="Withdrawn"))))).quote)
        val corrected = cited.copy(insight=info.copy(check=info.check.copy(status="correction")))
        assertNull(watch.resolve(listOf(pass,corrected)).quote)
        val saved = Snapshot().withQuestion(watch,true).withQuestion(watch,true)
        assertEquals(listOf(watch),json.decodeFromString(Snapshot.serializer(),json.encodeToString(Snapshot.serializer(),saved)).questions)
        assertTrue(saved.withQuestion(watch,false).questions.isEmpty())
    }
}
