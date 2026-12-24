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

    fun read(): Snapshot {
        val rows = dao.get()
        val row = rows.firstOrNull() ?: return Snapshot()
        // Never provision a replacement key while existing data is locked.
        val existing = store.getKey(alias, null) as? SecretKey ?: throw MissingDeviceKey()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, existing, GCMParameterSpec(128, row.iv))
        return json.decodeFromString(cipher.doFinal(joinRows(rows)).decodeToString())
    }

    fun write(snapshot: Snapshot) {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val bytes = cipher.doFinal(json.encodeToString(snapshot).toByteArray())
        try {
            dao.put(cipher.iv, bytes)
        } catch (e: android.database.sqlite.SQLiteException) {
            throw UnsavedSnapshot(e)
        }
    }

    fun erase() {
        check(attemptAll({ store.deleteEntry(alias) }, { dao.clear() }))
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
