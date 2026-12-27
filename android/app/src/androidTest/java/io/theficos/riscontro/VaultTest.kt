package io.theficos.riscontro

import androidx.room.Room
import okhttp3.ResponseBody.Companion.toResponseBody
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class VaultTest {
    @Test fun nearLimitEditionMemory() {
        val item=Story("a",1,"Report","2026-03-01","Local","IT",emptyList(),summary="x".repeat(22000))
        val encoded = json.encodeToString(Edition.serializer(), Edition(
            List(530){item.copy(id="report"+it)},Budget(1,10,50))).toByteArray()
        assertTrue(encoded.size in (11*1024*1024)..EDITION_BYTES.toInt())
        val api=Api("https://example.org")
        val runtime=Runtime.getRuntime()
        fun used()=runtime.totalMemory()-runtime.freeMemory()
        fun sample(streaming:Boolean):Long {
            val body=encoded.toResponseBody()
            System.gc()
            val base=used()
            val active=java.util.concurrent.atomic.AtomicBoolean(true)
            var peak=base
            val sampler=kotlin.concurrent.thread {
                while(active.get()) {
                    peak=maxOf(peak,used())
                    Thread.sleep(2)
                }
            }
            try {
                val parsed=if(streaming) api.streamEdition(body)
                    else json.decodeFromString(Edition.serializer(),body.string())
                assertEquals(530,parsed.events.size)
                assertEquals(22000,parsed.events.last().summary.length)
            } finally {
                active.set(false)
                sampler.join()
                body.close()
            }
            return peak-base
        }
        val whole=sample(false)
        val stream=sample(true)
        android.util.Log.i("RiscontroBench","edition_bytes="+encoded.size+" whole_delta="+whole+" stream_delta="+stream)
    }

    @android.annotation.SuppressLint("MissingPermission")
    @Test fun deliveredBeforeSnapshotCommit() {
        val registry = InstrumentationRegistry.getInstrumentation()
        val mode = InstrumentationRegistry.getArguments().getString("delivery") ?: return
        val context = registry.targetContext
        val manager = context.getSystemService(android.app.NotificationManager::class.java)
        val updates = setOf("story:2")
        val key = receiptKey("reader", updates)
        val channel = "test-digest"
        if (mode == "post") {
            manager.createNotificationChannel(android.app.NotificationChannel(channel, channel,
                android.app.NotificationManager.IMPORTANCE_LOW))
            manager.notify(526, android.app.Notification.Builder(context, channel)
                .setSmallIcon(R.drawable.news).setContentTitle("Test")
                .addExtras(android.os.Bundle().apply { putString("receipt", key) }).build())
            for (i in 1..50) {
                if (manager.alreadyDelivered(526, key)) {
                    android.util.Log.i("RiscontroBench", "delivery_posted")
                    android.os.Process.killProcess(android.os.Process.myPid())
                }
                Thread.sleep(100)
            }
            error("Test notification was never visible")
        }
        try {
            val delivered = deliveredIds(emptySet(), updates) {
                if (!manager.alreadyDelivered(526, key)) error("Would post duplicate")
                true
            }
            assertEquals(updates, delivered)
            assertFalse(manager.alreadyDelivered(526, receiptKey("reader", setOf("story:3"))))
        } finally {
            manager.cancel(526)
            manager.deleteNotificationChannel(channel)
        }
    }

    @Test fun firstSetupRestart() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val name = "first-start.db"
        if (InstrumentationRegistry.getArguments().getString("phase") == "interrupt") {
            context.deleteDatabase(name)
            val db = Room.databaseBuilder(context, ReaderDb::class.java, name).build()
            db.runInTransaction(Runnable {
                db.vault().put(ByteArray(12), ByteArray(300000))
                android.util.Log.i("RiscontroBench", "setup_pending")
                Thread.sleep(30000)
                error("Process was not interrupted")
            })
        }
        val vault = Vault(context, name, "riscontro.test.first")
        try {
            assertEquals(Snapshot(), vault.read())
            val initial = Snapshot(multipleFirst = !Snapshot().multipleFirst)
            vault.write(initial)
            assertEquals(initial, Vault(context, name, "riscontro.test.first").read())
        } finally {
            vault.erase()
        }
    }

    @Test fun projectionSizeAndEviction() {
        val context=InstrumentationRegistry.getInstrumentation().targetContext
        val vault=Vault(context,"launch.db","riscontro.test.launch")
        val file=java.io.File(context.cacheDir,"launch.db.current")
        val item=Story("current",1,"Report","2026-03-01","Local","IT",emptyList(),summary="x".repeat(4096))
        val current=Snapshot(edition=Edition(listOf(item),Budget(1,10,50)))
        val runtime=Runtime.getRuntime()
        fun heap()=runtime.totalMemory()-runtime.freeMemory()
        try {
            var size=0L
            for (count in listOf(1,25,100,500)) {
                vault.write(current.copy(archived=List(count){item.copy(id="old"+it)}))
                if (size==0L) size=file.length()
                assertEquals(size,file.length())
                System.gc()
                val base=heap()
                val start=System.nanoTime()
                assertEquals(current,vault.currentEdition())
                android.util.Log.i("RiscontroBench","archive=$count projection=$size heap_delta="+(heap()-base)+" restore_us="+(System.nanoTime()-start)/1000)
                assertTrue(file.delete())
                assertNull(vault.currentEdition())
                assertEquals(count,vault.read().archived.size)
            }
        } finally { vault.erase() }
    }

    @Test fun fullArchivePeakAndReopen() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val vault = Vault(context, "capacity.db", "riscontro.test.capacity")
        val item = Story("id",1,"Report","2026-03-01","News","IT",emptyList(),summary="x".repeat(2048))
        val data=Snapshot(edition=Edition(List(500) { item.copy(id="current"+it) },Budget(1,10,50)),
            archived=List(500) { item.copy(id="old"+it) })
        val run=java.util.concurrent.atomic.AtomicBoolean(true)
        val runtime=Runtime.getRuntime()
        fun heap()=runtime.totalMemory()-runtime.freeMemory()
        var peak=heap()
        val baseline=peak
        val sampler=kotlin.concurrent.thread {
            while(run.get()) {
                peak=maxOf(peak,heap())
                Thread.sleep(2)
            }
        }
        try {
            vault.write(data)
            run.set(false)
            sampler.join()
            android.util.Log.i("RiscontroBench","heap_before="+baseline+" peak="+peak+" retained="+data.retainedBytes())
            assertEquals(data.copy(archived = emptyList()), vault.currentEdition())
            assertEquals(data,Vault(context,"capacity.db","riscontro.test.capacity").read())
            val cache = java.io.File(context.cacheDir, "capacity.db.current")
            val stale = cache.readBytes()
            vault.write(data.copy(archived = data.archived.take(1)))
            assertEquals(stale.size, cache.length().toInt())
            cache.writeBytes(stale)
            assertNull(vault.currentEdition())
            assertEquals(1, vault.read().archived.size)
        } finally {
            run.set(false)
            sampler.join()
            vault.erase()
        }
    }
    @Test fun exposureBurst() {
        val exposure=Exposure()
        val keys=List(1500) { "story"+it }
        val start=android.os.Debug.getRuntimeStat("art.gc.bytes-allocated")?.toLongOrNull() ?: return
        val times=LongArray(1000) { i ->
            val then=System.nanoTime()
            val visible=keys.subList(i,i+5).filterTo(mutableSetOf()) { exposure.qualifies(it,80,100) }
            exposure.observe(visible,i*16L,true)
            System.nanoTime()-then
        }
        val end=android.os.Debug.getRuntimeStat("art.gc.bytes-allocated")?.toLongOrNull() ?: return
        android.util.Log.i("RiscontroBench","fling_bytes="+(end-start)+" p95_ns="+times.sorted()[949])
        assertTrue(exposure.opened("story999").isEmpty())
    }
    @Test fun encryptedSnapshotRoundTrip() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val vault = Vault(context, "fixture.db", "riscontro.test")
        val session = Session("https://news.example.org", "test-cookie", "session", "Reader", 42)
        val article = Story("id", 1, "Headline", "2026-01-01", "News", "IT", emptyList(),
            summary = "a".repeat(256 * 1024 + 1))
        val snapshot = Snapshot(session = session, edition = Edition(listOf(article), Budget(1, 10, 50)))
        try {
            vault.write(snapshot)
            assertEquals(snapshot, vault.read())
            vault.erase()
            assertEquals(Snapshot(), vault.read())
        } finally {
            vault.erase()
        }
    }

    @Test fun failedSecondChunkRollsBackTheWholeReplacement() {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val db = Room.inMemoryDatabaseBuilder(context, ReaderDb::class.java).build()
        try {
            val dao = db.vault()
            val original = byteArrayOf(1, 2, 3)
            val iv = ByteArray(12)
            dao.put(iv, original)
            db.openHelper.writableDatabase.execSQL(
                "CREATE TRIGGER reject_second BEFORE INSERT ON VaultRow WHEN NEW.slot = 1 " +
                    "BEGIN SELECT RAISE(ABORT, 'fixture full'); END"
            )
            assertTrue(runCatching { dao.put(iv, ByteArray(256 * 1024 + 1)) }.isFailure)
            assertArrayEquals(original, joinRows(dao.get()))
        } finally {
            db.close()
        }
    }
}
