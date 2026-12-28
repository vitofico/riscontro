package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test
import java.time.Instant

class EventCoverageTest {
    private val date = "2026-03-01"
    private fun report(id: String, step: String, hour: String, rank: Int = 1): Story {
        val source = Source(id,id,"en","Headline",date,published_at=date+"T"+hour+":00:00Z")
        return Story(id,1,id,date,"World","WORLD",listOf(source),episode=Episode("incident",step,rank))
    }
    private val first = report("a","strike","09",2)
    private val copy = report("b","strike","11",2)
    private val updated = report("c","response","12")
    private val read = Profile(read=mapOf("a" to Cursor(Instant.parse(date+"T10:00:00Z").toEpochMilli(),1,date,listOf("a"))))
    @Test fun repetitionDoesNotReopenAnEvent() {
        val group = coverageIndex(listOf(first,copy),read).getValue("incident")
        assertTrue(group.caughtUp)
        assertEquals(1,group.developments.size)
        assertEquals(2,group.articles)
        assertEquals(2,group.outlets)
        assertNull(copy.lastCursor(read))
    }
    @Test fun oneCardPreservesDistinctChangesAndSources() {
        val rows=listOf(copy,first,updated,report("d","context","13",0))
        val index=coverageIndex(rows,read)
        assertEquals(listOf(updated),groupStories(rows,index))
        assertEquals(listOf(updated),index.getValue("incident").updates)
        assertEquals(4,index.getValue("incident").members.size)
        assertEquals(2,index.getValue("incident").developments.size)
        assertTrue(coverageIndex(listOf(first),read).isEmpty())
    }
    @Test fun revisionStillSurfacesOnAnOlderHeadline() {
        val corrected = first.copy(version=2)
        assertEquals(listOf(corrected),coverageIndex(listOf(copy,corrected),read).getValue("incident").updates)
        assertEquals(first.episode,json.decodeFromString<Story>(json.encodeToString(Story.serializer(),first)).episode)
    }
    @Test fun multiOutletLeadAndVisibleChange() {
        val main = first.copy(sources=first.sources + first.sources.first().copy(id="z",outlet="Second"))
        val rows = listOf(copy,updated,main)
        val index = coverageIndex(rows,Profile())
        assertEquals(main,index.getValue("incident").lead)
        assertEquals(updated,index.getValue("incident").highlight)
        assertEquals(listOf(main),groupStories(rows,index))
        assertEquals(listOf(updated),groupStories(rows,coverageIndex(rows,read)))
        val late = Profile(read=mapOf("a" to Cursor(Instant.parse(date+"T14:00:00Z").toEpochMilli(),1,date,listOf("a"))))
        assertNull(coverageIndex(rows,late).getValue("incident").highlight)
        assertEquals(copy,coverageIndex(listOf(copy,updated),Profile()).getValue("incident").lead)
    }
}
