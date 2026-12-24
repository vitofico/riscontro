package io.theficos.riscontro

import androidx.room.Room
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class VaultTest {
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
