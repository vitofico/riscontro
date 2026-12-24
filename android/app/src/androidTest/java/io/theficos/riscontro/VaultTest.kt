package io.theficos.riscontro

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
}
