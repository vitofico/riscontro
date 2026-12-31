package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test
import java.time.Instant

class EventCoverageTest {
    private val date = "2026-03-01"
    private fun report(id: String, step: String, hour: String, rank: Int = 1): Story {
        val source = Source(id,id,"en","Headline",date,origin=id,published_at=date+"T"+hour+":00:00Z")
        return Story(id,1,id,date,"World","WORLD",listOf(source),episode=Episode("incident",step,rank))
    }
    private val first = report("a","strike","09",2)
    private val copy = report("b","strike","11",2)
    private val updated = report("c","response","12")
    private val read = Profile(read=mapOf("a" to Cursor(Instant.parse(date+"T10:00:00Z").toEpochMilli(),1,date,listOf("a"))))
    @Test fun latestVisitSkipsSupersededDetailsUnlessCorrected() {
        val latest = read.copy(read=read.read + ("b" to Cursor(Instant.parse(date+"T13:00:00Z").toEpochMilli(),1,date,listOf("b"))))
        val news = report("new","decision","14")
        for ((specific,vague) in listOf("result" to "forecast","toll-21" to "toll-","death-2" to "death-")) {
            val rows = listOf(first,report("b",specific,"11"),updated,report("d",vague,"15"),news)
            assertEquals(listOf(news,updated),coverageIndex(rows,latest).getValue("incident").updates)
            assertTrue(updated in coverageIndex(rows,read).getValue("incident").updates)
            val correction = rows[3].copy(id="a",version=2)
            assertEquals(listOf(correction,updated),coverageIndex(listOf(rows[1],updated,correction),latest).getValue("incident").updates)
        }
    }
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
        assertEquals(listOf(updated),groupStories(rows,index,preferLatest = true))
        val caughtUp = Profile(read = rows.associate { it.id to it.cursor() })
        val finished = coverageIndex(rows,caughtUp)
        assertEquals(listOf(updated),groupStories(rows,finished,preferLatest = true))
        assertEquals(listOf(main),groupStories(rows,finished,preferLatest = true) { it.id == main.id })
        assertEquals(listOf(updated),groupStories(rows,coverageIndex(rows,read)))
        val late = Profile(read=mapOf("a" to Cursor(Instant.parse(date+"T14:00:00Z").toEpochMilli(),1,date,listOf("a"))))
        assertEquals(updated,coverageIndex(rows,late).getValue("incident").highlight)
        assertEquals(copy,coverageIndex(listOf(copy,updated),Profile()).getValue("incident").lead)
    }
    @Test fun firstAppearanceOrdersStepsEvenWhenSourcesArriveLate() {
        val early=report("e","response","11")
        val latest=report("f","decision","13")
        val repeat=report("g","response","15")
        val padded=first.copy(sources=first.sources+report("new","strike","16").sources)
        val rows=listOf(padded,early,latest,repeat)
        val index=coverageIndex(rows,read)
        val group=index.getValue("incident")
        val nodes=graphNodes(padded,rows)
        assertEquals(listOf("a","e","f"),nodes.map { it.lead.id })
        assertEquals(first.developmentTime(),nodes.first().time)
        val current=graphNodes(repeat,rows)[1]
        assertEquals("g",current.lead.id)
        assertEquals(early.developmentTime(),current.time)
        assertEquals(latest,group.highlight)
        assertEquals(listOf(latest,repeat),group.updates)
        assertEquals(listOf(padded,repeat,latest,early),group.members)
        assertEquals(listOf(latest),groupStories(rows,index))
        val earlier=report("z","background","08",0)
        val previous=read.copy(read=mapOf("z" to read.read.getValue("a").copy(ids=listOf("z"))))
        assertEquals(listOf(latest,repeat,padded),coverageIndex(rows+earlier,previous).getValue("incident").updates)
    }

    @Test fun conciseLeadAndNoForecastAfterResult() {
        val votes=listOf(report("a","result","11",2),report("longer","result","12",2)).map {
            it.copy(sources=it.sources+it.sources.first().copy(id="extra",outlet="Second"))
        }
        val rows=votes+listOf(report("p","projection","13"),report("q","forecast","14"))
        val group=coverageIndex(rows,Profile()).getValue("incident")
        assertEquals(votes.first(),group.lead)
        assertEquals(listOf(votes.first()),group.developments)
        assertEquals(4,group.members.size)
        assertNull(group.highlight)
    }

    @Test fun graphGroupsJointCreditsAndKeepsMissingOriginsSeparate() {
        val source = first.sources.single()
        val story = first.copy(sources = listOf(
            source.copy(id = "x", joint_agencies = listOf("Wire A", "Wire B")),
            source.copy(id = "y", joint_agencies = listOf("Wire B", "Wire A")),
            source.copy(id = "z", origin = "unknown"),
            source.copy(id = "q", origin = ""),
            source.copy(id = "context", context_only = true)
        ))
        val repeat = copy.copy(sources = listOf(story.sources.first()))
        val chains = graphNodes(story, listOf(repeat)).single().chains
        assertEquals(listOf(listOf("x", "y"), listOf("z"), listOf("q")), chains.map { group -> group.map { it.id } })
    }

    @Test fun graphAndCatchUpKeepSeparateDevelopments() {
        val wire = copy.copy(sources = copy.sources.map { it.copy(origin = "a") })
        val rows = listOf(first, wire, updated)
        val nodes = graphNodes(first, rows)
        assertEquals(listOf("a","c"), nodes.map { it.lead.id })
        assertEquals(2, nodes.first().chains.single().size)
        val profile = Profile(read = rows.associate { it.id to it.cursor() })
        assertTrue(coverageIndex(rows,profile).getValue("incident").caughtUp)
        val late = report("late","detour","08")
        assertEquals(listOf(late), coverageIndex(rows + late,profile).getValue("incident").updates)
        val undo = Edit("unread",first.id,cursor = profile.read[first.id])
        assertNull(first.lastCursor(undo.applyTo(profile)))
        val newer = profile.copy(read = mapOf(first.id to first.cursor().copy(at = Long.MAX_VALUE)))
        assertEquals(newer, undo.applyTo(newer))
    }
}
