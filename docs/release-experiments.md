# Repeating release experiments

Keep observations, personal names, review keys, text and vectors outside version control. Run from the repository root with Python 3. Use the corresponding scripts/test_*.py cases as small input examples. Keep synthetic and field results separate.

## Publisher and reader evidence

* Run python3 scripts/publisher_report.py week.json with start (ISO date) and observations. Inspect missingDays before comparing finance yield, topics with each endpoint withheld, access categories and authorship. Reporting region needs editorial attribution. An endpoint locale does not establish it.
* Run python3 scripts/evidence_review.py TASK cases.json. Use admission for bilingual judgements at matched density, passages for unique fact IDs and German compounds, retrieval for local and translated top-three results, lead links and three-candidate ranking, and lookups for incremental origins, delay and usable citations. Use the same labelled cases on both sides. A missing denominator has no score.
* Run python3 scripts/route_benchmark.py for the controlled replay, or add --snapshot PATH for approved saved sources, pair labels, two model IDs and matching vector maps keyed by source ID. See fixture() for the schema. Compare errors before changing routes. Report the short duplicate pair count alongside false diversity. Reusing the first vector per whitespace-normalized title is an offline experiment.
* With local model bundles installed, run python3 translation/evaluate.py NEW_DIRECTORY. Keep the key away from reviewers until they have scored review.csv. Run again with --score DIRECTORY. Interpret withheld outputs separately from latency.
* Pipe aggregate vector request log lines into python3 scripts/vector_budget.py. Each batch size needs twenty observations. The estimate uses sequential p95 timings and reserves ten seconds of a 90-second deadline. Check failures separately before changing configuration.

## Device and host limits

Enable debug logging with adb shell setprop log.tag.RiscontroPerf DEBUG for a test session. Capture RiscontroPerf and RiscontroBench during cold starts, archive tests and flings. The ready frame interval starts at Activity creation and includes overlapping work. Database, decryption and decoding are component times. Fling figures include all allocations in the process. Repeat on the target device with identical data and font settings. Check filter announcements with TalkBack, and check wired and Bluetooth removal and reconnection during playback.

The small reader check uses SMALL_HOST=1 bash .github/ci/image.sh IMAGE REVISION. It caps the reader at 256 MiB with no extra swap, makes 64 authenticated reads at concurrency eight and records peak bytes when cgroup v2 exposes them. PostgreSQL runs separately. The database interruption test exercises a 500-event refresh and concurrent reads independently. Neither measurement sizes the translation worker. Budget for it separately and measure model startup on the target CPU. Hosted publish logs record image pull and unpack together, which may reuse layers. Local model timings exclude registry transfer.
