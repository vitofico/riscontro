package io.theficos.riscontro

import org.junit.Assert.*
import org.junit.Test
import java.time.Instant

class EventCoverageTest {
    private val date = "2026-03-01"
    private fun report(id: String, step: String, hour: String, rank: Int = 1): Story {
        val source = Source(id,id,"en","Headline",date,url="https://example.test/$id",origin=id,published_at=date+"T"+hour+":00:00Z")
        return Story(id,1,id,date,"World","WORLD",listOf(source),episode=Episode("incident",step,rank))
    }
    private val first = report("a","strike","09",2)
    private val copy = report("b","strike","11",2)
    private val updated = report("c","response","12")
    @Test fun eventMapKeepsReportsOnTheirExplicitBranches() {
        val other = updated.copy(id="other", episode=null, timeline=listOf("a"))
        val wire = copy.copy(sources=listOf(copy.sources.first().copy(origin="a"), first.sources.first()))
        val hidden = copy.copy(id="hidden", sources=listOf(copy.sources.first().copy(local_only=true)))
        val index = TopicIndex(listOf(other, updated, wire, first, hidden), "")
        val map = index.select(MapSelection(EVENT_TOPIC))
        assertEquals(2, map.pages)
        assertEquals(setOf("a","b","c"), map.rows.map { it.id }.toSet())
        val nodes = reportBranches(index.roots.first().lead, map.rows)
        assertEquals(listOf("a","c"), nodes.map { it.lead.id })
        assertEquals(listOf("a","b"), nodes.first().chains.single().map { it.id })
        assertEquals(listOf(other), index.select(MapSelection(EVENT_TOPIC, edge="s:other")).rows)
    }

    @Test fun networkChecksBothEndpointsAndNeverSwapsInAnotherReport() {
        val a = first.copy(episode=null,sources=copy.sources+first.sources)
        val b = updated.copy(episode=null)
        val plan = EditorialEdition(date,listOf(EditorialItem("a",listOf("a")),EditorialItem("c",listOf("c"))),
            listOf(EditorialConnection("a","c","Budget","Two votes","a","c")))
        fun edges(lead: Story) = TopicIndex(listOf(lead,b),"",plan).network
        assertEquals(first.sources.single(),edges(a).getValue("s:a").single().here.source)
        assertEquals(first.sources.single(),edges(a).getValue("s:c").single().there.source)
        val original=first.sources.single()
        for (invalid in listOf(original.copy(id="other"),original.copy(social=true),
            original.copy(context_only=true),original.copy(local_only=true),original.copy(clipped_title=true),
            original.copy(url=b.sources.single().url))) {
            assertTrue(edges(a.copy(sources=copy.sources+invalid)).values.all { it.isEmpty() })
        }
    }

    @Test fun timelineNeedsTwoMatchingVisibleLinks() {
        val a=first.copy(episode=null,timeline=listOf("b"),links=listOf(StoryLink("b","follow-up","budget","a")))
        val b=copy.copy(episode=null,timeline=listOf("a"),links=listOf(StoryLink("a","background","budget","b")))
        val index=TopicIndex(listOf(a,b),"")
        assertEquals("follow-up",index.network.getValue("s:a").single().kind)
        assertEquals("background",index.network.getValue("s:b").single().kind)
        for (invalid in listOf(b.copy(timeline=emptyList()),b.copy(links=emptyList()),
            b.copy(links=listOf(StoryLink("a","background","policy","b"))))) {
            assertTrue(TopicIndex(listOf(a,invalid),"").network.values.all { it.isEmpty() })
        }
    }

    @Test fun onlyExplicitVisibleBackgroundCanReplaceATwoStoryTimeline() {
        val prior = first.copy(episode=null)
        val link = StoryLink("a","background","coverage")
        val story = copy.copy(episode=null, timeline=listOf("a"), links=listOf(link))
        assertEquals(prior,story.singleBackground(listOf(prior)))
        assertNull(story.singleBackground(emptyList()))
        assertNull(story.singleBackground(listOf(first)))
        assertNull(story.copy(history_gap=true).singleBackground(listOf(prior)))
        assertNull(story.copy(timeline=listOf("a","c")).singleBackground(listOf(prior)))
        assertNull(story.copy(links=listOf(link.copy(kind="related"))).singleBackground(listOf(prior)))
        assertNull(story.singleBackground(listOf(prior.copy(sources=listOf(prior.sources.first().copy(local_only=true))))))
    }

    @Test fun sameStepFromAnotherOutletKeepsEditionLanguage() {
        val local = first.copy(sources = listOf(first.sources.first().copy(lang = "es")))
        val wire = copy.copy(sources = listOf(copy.sources.first().copy(lang = "de")))
        val rows = listOf(wire,local)
        val index = coverageIndex(rows,Profile())
        assertEquals(listOf(wire),groupStories(rows,index,preferLatest = true))
        assertEquals(listOf(local),groupStories(rows,index,preferLatest = true, leads = setOf(local.id)))
        assertEquals(2,index.getValue("incident").articles)
        val next = listOf(updated) + rows
        assertEquals(listOf(updated),groupStories(next,coverageIndex(next,Profile()),preferLatest = true, leads = setOf(local.id)))
    }

    @Test fun keepFreshEditionLeadWithoutChangingArchiveOrResume() {
        val lead = copy.copy(date = "2026-03-02")
        val rows = listOf(updated, first, lead)
        val index = coverageIndex(rows,Profile())
        assertEquals(listOf(updated),groupStories(rows,index,preferLatest = true))
        assertEquals(listOf(lead),groupStories(rows,index,preferLatest = true, leads = setOf(lead.id)))
        assertEquals(listOf(updated),groupStories(rows,index,preferLatest = true, leads = setOf(lead.id)) { it == updated })
    }

    @Test fun broadCoverageKeepsOneVisibleReportPerOtherDevelopmentAndAllOriginals() {
        fun row(id: String, step: String, hour: String, rank: Int = 1): Story {
            val item = report(id,step,hour,rank)
            return item.copy(sources = listOf(item.sources.first().copy(title = id)))
        }
        val foreign = row("foreign","response","14")
        val hidden = row("hidden","evacuation","16")
        val rows = listOf(first,copy,row("old","response","12"),row("new","response","13"),
            foreign.copy(sources = listOf(foreign.sources.first().copy(lang = "fr"))),
            hidden.copy(sources = listOf(hidden.sources.first().copy(local_only = true))),
            row("analysis","coverage","15",0),row("reopen","reopened","11"))
        val issue = Edition(rows,Budget(0,0,0),live=true)
        val all = issue.eventReports(first)
        val parts = issue.reportSections(first,all,"en")
        assertEquals(listOf("a"),parts.lead.map { it.id })
        assertEquals(listOf("new","reopen"),parts.changes.map { it.id })
        assertEquals(listOf("b","old","foreign","analysis"),parts.rest.map { it.id })
        assertEquals(listOf("a","b","old","new","foreign","analysis","reopen"),all.map { it.id })
    }

    @Test fun longLeadKeepsTheOriginalExcerptInTheReader() {
        val excerpt = "The change will affect households across the region. ".repeat(4).trim()
        val lead = first.copy(title = "Regional transport ".repeat(6).trim(), summary = excerpt)
        assertNull(lead.coverSummary("en"))
        assertEquals(excerpt, lead.visibleSummary("en"))
        assertEquals(excerpt, lead.copy(title = "Transport changes").coverSummary("en"))
        assertEquals("Monday only.", lead.copy(summary = "Monday only.").coverSummary("en"))
    }

    @Test fun optionalConnectionOpensOnlyFromItsVisibleLead() {
        val other = copy.copy(id="extra", episode=null)
        val link = EditorialConnection(first.id,other.id,"Transport","Two transport measures")
        val plan = EditorialEdition(first.date,listOf(EditorialItem(first.id,listOf(first.id),link)))
        val issue = Edition(listOf(first,other),Budget(0,0,0),live=true,editorial=plan)
        val snapshot = Snapshot(edition=issue)
        val page = snapshot.frontPage(issue.events,Refinements(),emptySet())
        assertEquals(listOf(first),page.visible)
        assertEquals(other,page.related(first)?.b)
        assertNull(page.related(other))
        assertNull(snapshot.frontPage(issue.events,Refinements(),setOf(other.revision)).related(first))
        assertNull(snapshot.frontPage(listOf(first),Refinements(),emptySet()).related(first))
    }

    @Test fun eventReportsSeparateVisibleMembersFromTopicPeersAndPrivateSources() {
        val src = first.sources.first()
        val other = copy.copy(episode = null, sources = copy.sources + listOf(src,
            src.copy(id = "private", local_only = true), src.copy(id = "context", context_only = true),
            src.copy(id = "post", social = true)))
        val rows = listOf(first, other, updated.copy(episode = null))
        val plan = EditorialEdition(date, listOf(EditorialItem("a", listOf("a","b","absent")),
            EditorialItem("c", listOf("c"))), listOf(EditorialConnection("a","c","Trade")))
        val issue = Edition(rows, Budget(0,0,0), live = true, editorial = plan)
        assertEquals(listOf("a","b"), issue.eventReports(first).map { it.id })
        assertEquals(listOf("a"), issue.copy(events = listOf(first)).eventReports(first).map { it.id })
        assertEquals(1, first.sources.size)
    }

    @Test fun onlyPairVisibleLeadsInTheSameCompletionGroup() {
        val rows = listOf("a","b","c","d","e").map { first.copy(id=it,episode=null) }
        val plan = EditorialEdition(date,rows.map { EditorialItem(it.id,listOf(it.id)) },
            listOf(EditorialConnection("a","d","Trade","Duties on two products"),
                EditorialConnection("d","e","Policy","Changes to import rules")))
        val issue = Edition(rows,Budget(0,0,0),live=true,editorial=plan)
        val snap = Snapshot(edition=issue)
        val page = snap.frontPage(rows,Refinements(),emptySet())
        assertEquals(listOf("a","d","b","c","e"),page.visible.map { it.id })
        assertEquals("d",page.partner(rows.first())?.b?.id)
        assertEquals("a",page.partner(rows[3])?.a?.id)
        assertEquals(listOf("e","a","d","b","c"),page.readingOrder("e"))
        val finished = snap.copy(profile=Profile(read=mapOf("d" to rows[3].cursor())))
        assertNull(finished.frontPage(rows,Refinements(),emptySet()).partner(rows.first()))
        assertNull(snap.frontPage(rows.take(3),Refinements(),emptySet()).partner(rows.first()))
    }

    @Test fun changesRequireTheCompletedVisibleRevision() {
        val now = updated.copy(insight = Insight("policy",FactCheck("unknown",updated.title),
            edition = EditionReading(previous = first.id, detail = "Talks resume.")))
        val profile = Profile(read = mapOf(first.id to first.cursor()))
        assertEquals("Talks resume.", now.catchUp(listOf(first),profile)?.second)
        assertNull(now.catchUp(emptyList(),profile))
        assertNull(now.catchUp(listOf(first.copy(version=2)),profile))
        assertNull(now.catchUp(listOf(first),profile.copy(paused=true)))
        val read = profile.copy(read=mapOf(now.id to now.cursor()))
        assertNull(now.catchUp(listOf(first),read))
        assertEquals("a",now.copy(version=2,sources=now.sources+first.sources).catchUp(listOf(first),read)?.second)
    }

    @Test fun remainingLeadsComeFirstWithoutRefillingTheEdition() {
        val rows=(1..7).map { first.copy(id="lead$it",episode=null) }
        val plan=EditorialEdition(date,rows.take(5).map { EditorialItem(it.id,listOf(it.id)) })
        val issue=Edition(rows,Budget(0,0,0),live=true,editorial=plan)
        val profile=Profile(read=rows.take(3).associate { it.id to it.cursor() })
        val page=Snapshot(edition=issue,profile=profile).frontPage(rows,Refinements(),emptySet())
        assertEquals(3,page.finishedCount)
        assertEquals(rows.slice(3..4)+rows.take(3),page.visible)
        assertEquals(listOf("lead4","lead5"),page.readingOrder("lead4"))
        val paused=Snapshot(edition=issue,profile=profile.copy(paused=true)).frontPage(rows,Refinements(),emptySet())
        assertEquals(rows.take(5),paused.visible)
    }

    @Test fun comparisonProseBelongsToOneVisibleUnchangedSource() {
        val s = first.sources.first().copy(text="A separate account.")
        val check = FactCheck("unknown","New report",revision = 2,
            comparison = s.id,comparison_passage = s.text)
        assertEquals(s.text, check.visibleComparison(s))
        assertNull(check.copy(status="scored").visibleComparison(s))
        assertNull(check.copy(difference="other").visibleComparison(s))
        for (excluded in listOf(s.copy(text=s.text+" Correction."),s.copy(id="other"),s.copy(local_only=true),
            s.copy(social=true),s.copy(context_only=true),s.copy(retrospective=true))) {
            assertNull(check.visibleComparison(excluded))
        }
    }

    @Test fun aSeparateProofMustRemainAvailableAndUnchanged() {
        val s = first.sources.first().copy(text="A new dispatch.")
        val check = FactCheck("scored", "New report", level = 1, revision = 2,
            proofs = listOf(FactProof(s.id,s.text,"report")),excerpt = CheckExcerpt(s.id,s.text))
        assertEquals(s,check.visibleExcerpt(sequenceOf(s)))
        assertNull(check.visibleExcerpt(sequenceOf(s.copy(text=s.text+" Correction."))))
        assertNull(check.visibleExcerpt(sequenceOf(s.copy(local_only=true))))
        assertNull(check.visibleExcerpt(emptySequence()))
    }
    @Test fun anExcerptRequiresTheVisiblePublicSource() {
        val source = copy.sources.first().copy(text = "A separate dispatch")
        val check = FactCheck("unknown", "Claim", revision = 2, excerpt = CheckExcerpt(source.id, source.text))
        assertEquals(source, check.visibleExcerpt(sequenceOf(source)))
        assertNull(check.visibleExcerpt(first.sources.asSequence()))
        assertNull(check.copy(status = "correction").visibleExcerpt(sequenceOf(source)))
        for (excluded in listOf(source.copy(social = true), source.copy(local_only = true),
            source.copy(retrospective = true), source.copy(text = "Revised"), source.copy(context_only = true), source.copy(url = ""))) {
            assertNull(check.visibleExcerpt(sequenceOf(excluded)))
        }
    }

    @Test fun topicBranchesStayOutsideTheEditionAndRespectRemovedEvents() {
        val target = first.copy(id = "more", episode = null)
        val path = EditorialConnection("a","more","Housing","Two rent limits")
        val plan = EditorialEdition(date,listOf(EditorialItem("a",listOf("a"),path)))
        val issue = Edition(listOf(first,target),Budget(0,0,0),live=true,editorial=plan)
        assertEquals(listOf("Housing" to target),issue.topicLinks(first))
        assertEquals(listOf("Housing" to first),issue.topicLinks(target))
        assertTrue(issue.copy(events=listOf(target)).topicLinks(target).isEmpty())
        assertTrue(issue.copy(events=listOf(first)).topicLinks(first).isEmpty())
        assertTrue(issue.topicLinks(first.copy(timeline=listOf("more"))).isEmpty())
        assertEquals(listOf(first),Snapshot(edition=issue).frontPage(issue.events,Refinements(),emptySet()).visible)
    }
    @Test fun savedFeedOrderDoesNotReplaceTodayAfterUpgrade() {
        val rows=(1..7).map { first.copy(id="lead$it",episode=null) }
        val leads=rows.takeLast(3).reversed()
        val plan=EditorialEdition(date,leads.map { EditorialItem(it.id,listOf(it.id)) })
        val issue=Edition(rows,Budget(0,0,0),live=true,editorial=plan)
        for (chronological in listOf(true,false)) {
            val profile=Profile(chronological=chronological,read=mapOf(leads.first().id to leads.first().cursor()))
            val snap=Snapshot(edition=issue,profile=profile,multipleFirst=!chronological)
            val today=snap.frontPage(rows,Refinements(),emptySet())
            assertEquals(leads.drop(1)+leads.first(),today.visible)
            assertEquals(1,today.finishedCount)
            val full=snap.frontPage(rows,Refinements(),emptySet(),expanded=true)
            assertEquals(rows.size,full.visible.size)
            if (chronological) assertEquals(rows,full.visible)
            assertFalse(snap.frontPage(rows,Refinements(unread=true),emptySet()).limited)
        }
    }
    @Test fun overnightUpdatesStayAvailableWithoutReopeningADatedEdition() {
        val next = updated.copy(date = "2026-03-02")
        val rows = listOf(next, first)
        val plan = EditorialEdition(date, listOf(EditorialItem(first.id, listOf(first.id))))
        val snap = Snapshot(edition = Edition(rows, Budget(0,0,0), live = true, editorial = plan))
        val page = snap.frontPage(rows, Refinements(), emptySet())
        assertEquals(listOf(first), page.visible)
        assertTrue(next in page.coverage.getValue("incident").members)
        val returning = snap.copy(profile = read)
        assertEquals(1, returning.frontPage(rows, Refinements(), emptySet()).finishedCount)
        assertEquals(listOf(next), returning.frontPage(rows, Refinements(), emptySet(), true).visible)
    }
    @Test fun serverSelectionKeepsLocalEpisodeAndLeavesFullListAvailable() {
        val one = first.copy(id = "one", episode = null)
        val other = first.copy(id = "other", episode = null)
        val rows = listOf(first,updated,one,other)
        val plan = EditorialEdition(date,listOf(EditorialItem("one",listOf("one")), EditorialItem("a",listOf("a","c"))))
        val snap = Snapshot(edition = Edition(rows,Budget(0,0,0),live = true,editorial = plan))
        val page = snap.frontPage(rows,Refinements(),emptySet())
        assertEquals(listOf(one,updated), page.visible)
        assertEquals(page.stories,snap.frontPage(rows,Refinements(),emptySet(),true).visible)
        assertEquals(listOf(updated),snap.frontPage(rows,Refinements(),setOf(one.revision)).visible)
    }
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
    @Test fun earlierContextUsesDistinctSourcedStepsAndCannotLookForwardOnAReprint() {
        val late = report("late", "strike", "15")
        val next = report("next", "result", "13")
        val rows = listOf(first, copy, updated, late, next)
        val group = coverageIndex(rows, read).getValue("incident")
        assertNull(group.previousDevelopment(late))
        assertEquals(first, group.previousDevelopment(updated))
        assertEquals(updated, group.previousDevelopment(next))
        for (invalid in listOf(
                first.copy(title = updated.title),
                first.copy(history_gap = true),
                first.copy(claims = listOf(Claim("correction", "Earlier text withdrawn", listOf("a")))),
                first.copy(sources = first.sources.map { it.copy(local_only = true) }),
                first.copy(sources = first.sources.map { it.copy(url = updated.sources.first().url) }),
                first.copy(sources = first.sources.map { it.copy(published_at = "") }),
                first.copy(sources = first.sources.map { it.copy(context_only = true) }),
                first.copy(sources = first.sources.map { it.copy(social = true) }),
                first.copy(sources = first.sources.map { it.copy(id = updated.sources.first().id) }),
                report("tie", "strike", "12"))) {
            assertNull(coverageIndex(listOf(invalid, updated), read).getValue("incident").previousDevelopment(updated))
        }
    }

    @Test fun todayLimitsGroupedEventsAndPreservesAllMatchesAndCatchUp() {
        val more = (1..5).map { first.copy(id = "story$it", episode = null) }
        val rows = more + listOf(first, copy, updated)
        val snapshot = Snapshot(profile = read.copy(chronological = true))
        val page = snapshot.frontPage(rows, Refinements(), emptySet())
        assertEquals(more, page.visible)
        assertTrue(page.limited)
        assertEquals(more + updated, page.stories)
        assertFalse(quietPlan(page.visible, page.coverage, snapshot.profile).changes)
        val finished = snapshot.copy(profile = snapshot.profile.copy(read = read.read + more.associate { it.id to it.cursor() }))
        val complete = finished.frontPage(rows, Refinements(), emptySet())
        assertEquals(more, complete.visible)
        assertTrue(quietPlan(complete.visible, complete.coverage, finished.profile).parts.isEmpty())
        val expanded = finished.frontPage(rows, Refinements(), emptySet(), expanded = true)
        assertEquals(listOf(updated), quietPlan(expanded.visible, expanded.coverage, finished.profile).parts.single().steps)
        assertEquals(page.stories, snapshot.frontPage(rows, Refinements(), emptySet(), expanded = true).visible)
        assertEquals(page.stories, snapshot.frontPage(rows, Refinements(language = "en"), emptySet()).visible)
        assertFalse(snapshot.frontPage(rows, Refinements(unread = true), emptySet()).limited)
        assertFalse(snapshot.frontPage(rows, Refinements(sort = EditionSort.NEWEST), emptySet()).limited)
        assertEquals(more, snapshot.frontPage(rows, Refinements(), setOf(first.revision)).visible)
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
