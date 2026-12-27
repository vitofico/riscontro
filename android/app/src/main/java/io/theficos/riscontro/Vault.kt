package io.theficos.riscontro

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.room.*
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.serialization.encodeToString

internal class MissingDeviceKey : IllegalStateException()
internal class UnsavedSnapshot(cause: Exception) : Exception(cause)

private const val CHUNK_BYTES = 256 * 1024

@Entity data class VaultRow(@PrimaryKey val slot: Int, val iv: ByteArray, val ciphertext: ByteArray)
@Dao abstract class VaultDao {
    @Query("SELECT iv FROM VaultRow WHERE slot=0") abstract fun revision(): ByteArray?
    @Query("SELECT * FROM VaultRow ORDER BY slot") abstract fun get(): List<VaultRow>
    @Insert(onConflict = OnConflictStrategy.REPLACE) abstract fun insert(row: VaultRow)
    @Query("DELETE FROM VaultRow") abstract fun clear()
    @Transaction open fun put(iv: ByteArray, bytes: ByteArray) {
        clear()
        for (offset in bytes.indices step CHUNK_BYTES) {
            insert(VaultRow(offset / CHUNK_BYTES, iv, bytes.copyOfRange(offset, minOf(bytes.size, offset + CHUNK_BYTES))))
        }
    }
}
@Database(entities = [VaultRow::class], version = 1, exportSchema = false)
abstract class ReaderDb : RoomDatabase() { abstract fun vault(): VaultDao }

// One active account. Both its credentials and its offline content are encrypted.
// Small chunks keep the encrypted edition within Android cursor window limits.
internal class Vault(
    context: Context,
    database: String = "reader.db",
    private val alias: String = "riscontro.reader.v1"
) {
    private val dao = Room.databaseBuilder(context, ReaderDb::class.java, database).build().vault()
    private val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    private fun key(): SecretKey {
        (store.getKey(alias, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply {
            init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).build())
        }.generateKey()
    }

    // The complete transaction remains authoritative, including for older apps.
    // Bind this discardable projection to that exact commit with authenticated data.
    private val current = java.io.File(context.cacheDir, "$database.current")

    fun currentEdition(): Snapshot? {
        if (!current.isFile) return null
        return try {
            val start=System.nanoTime()
            val revision = dao.revision() ?: return null
            val fetched=System.nanoTime()
            val existing = store.getKey(alias, null) as? SecretKey ?: return null
            val bytes = current.readBytes()
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.DECRYPT_MODE, existing, GCMParameterSpec(128, bytes, 0, 12))
            cipher.updateAAD(revision)
            val plain=cipher.doFinal(bytes, 12, bytes.size - 12)
            val decoded=System.nanoTime()
            val snapshot=json.decodeFromString<Snapshot>(plain.decodeToString())
            val perfTag="RiscontroPerf"
            if (android.util.Log.isLoggable(perfTag, android.util.Log.DEBUG)) {
                android.util.Log.d(perfTag,"projection database_us="+(fetched-start)/1000+
                    " read_decrypt_us="+(decoded-fetched)/1000+" decode_us="+(System.nanoTime()-decoded)/1000)
            }
            snapshot
        } catch (_: Exception) {
            null
        }
    }

    private fun cacheCurrent(snapshot: Snapshot, revision: ByteArray) {
        try {
            if (snapshot.archived.isEmpty()) {
                current.delete()
                return
            }
            val cipher = Cipher.getInstance("AES/GCM/NoPadding")
            cipher.init(Cipher.ENCRYPT_MODE, key())
            cipher.updateAAD(revision)
            val bytes = cipher.doFinal(json.encodeToString(snapshot.copy(archived = emptyList())).toByteArray())
            current.outputStream().use {
                it.write(cipher.iv)
                it.write(bytes)
            }
        } catch (_: Exception) {
            // Eviction, interruption or disk pressure simply falls back to Room.
        }
    }

    fun read(): Snapshot {
        val started=System.nanoTime()
        val rows = dao.get()
        val fetched=System.nanoTime()
        val row = rows.firstOrNull() ?: return Snapshot()
        // Never provision a replacement key while existing data is locked.
        val existing = store.getKey(alias, null) as? SecretKey ?: throw MissingDeviceKey()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, existing, GCMParameterSpec(128, row.iv))
        val raw=cipher.doFinal(joinRows(rows)).decodeToString()
        val decoded=System.nanoTime()
        val result=json.decodeFromString<Snapshot>(raw)
        val tag="RiscontroPerf"
        if (android.util.Log.isLoggable(tag, android.util.Log.DEBUG)) {
            android.util.Log.d(tag, "database_us=" + (fetched-started)/1000 +
                " decrypt_us=" + (decoded-fetched)/1000 + " decode_us=" + (System.nanoTime()-decoded)/1000)
        }
        return result
    }

    fun write(snapshot: Snapshot) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val bytes = cipher.doFinal(json.encodeToString(snapshot).toByteArray())
        try {
            dao.put(cipher.iv, bytes)
            cacheCurrent(snapshot, cipher.iv)
        } catch (e: android.database.sqlite.SQLiteException) {
            throw UnsavedSnapshot(e)
        }
    }

    fun erase() {
        check(attemptAll({ store.deleteEntry(alias) }, { dao.clear() }, { current.delete() }))
    }
}

internal fun joinRows(rows: List<VaultRow>): ByteArray {
    val total = rows.sumOf { it.ciphertext.size.toLong() }
    require(total in 1L..Int.MAX_VALUE.toLong())
    val bytes = ByteArray(total.toInt())
    var offset = 0
    rows.forEachIndexed { index, row ->
        require(row.slot == index && row.iv.contentEquals(rows.first().iv))
        require(row.ciphertext.size in 1..CHUNK_BYTES)
        if (index < rows.lastIndex) require(row.ciphertext.size == CHUNK_BYTES)
        row.ciphertext.copyInto(bytes, offset)
        offset += row.ciphertext.size
    }
    return bytes
}

// A logical estimate before encryption and SQLite overhead. Process stories
// one at a time to avoid constructing another full archive in memory.
internal fun Snapshot.retainedBytes(): List<Long> = listOf(
    edition?.events.orEmpty().sumOf { json.encodeToString(it).toByteArray().size.toLong() },
    archived.sumOf { json.encodeToString(it).toByteArray().size.toLong() },
    json.encodeToString(profile).toByteArray().size.toLong()
)
