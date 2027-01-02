package io.theficos.riscontro

import org.junit.Test
import org.junit.Assert.*

class FollowedQuestionTest {
    private val date = "2026-03-01"
    private val report = Source("a","One","en","Rail pass",date,text="The pass costs €29.")
    private val pass = Story("pass",1,"Regional pass",date,"Rail","IT",listOf(report),
        episode=Episode("rail","launch",2))
    private fun change(id:String, hour:String) = pass.copy(id=id, title=id,
        sources=listOf(report.copy(id=id,published_at=date+"T"+hour+":00:00Z")),episode=Episode("rail",id,1))
    private val start = change("sales","10")
    private val price = change("price","14")
    private val watch = FollowedQuestion("pass","rail","price")
    private val info = Insight("policy",FactCheck("scored","Rail pass",2),
        answers=listOf(QuestionAnswer("price","price",report.text)))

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
