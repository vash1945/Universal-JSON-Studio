package expo.modules.ujsengine

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import expo.modules.kotlin.Promise
import expo.modules.kotlin.exception.CodedException
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import java.io.File
import java.security.MessageDigest

private const val OPEN_REQUEST = 4712

object Native {
  init {
    System.loadLibrary("ujs_android")
  }

  external fun open(fd: Int, lines: Boolean, dir: String): String
  external fun children(fd: Int, parent: Long, offset: Long, limit: Int): String
  external fun save(fd: Int, dir: String, patches: String): String
  external fun restore(fd: Int, dir: String): String
  external fun selfTest(dir: String): String
  external fun read(fd: Int, start: Long, end: Long): String
  external fun backup(fd: Int, dir: String, op: String, name: String): String
  external fun raw(fd: Int, dir: String, op: String, a: Long, b: Long, value: String): String
  external fun searchStart(
    fd: Int, query: String, inKey: Boolean, inValue: Boolean, types: String, drafts: String,
    keys: String, sort: Int
  ): String
  external fun searchStep(slot: Int, limit: Int): String
}

class UjsEngineModule : Module() {
  private var pending: Promise? = null

  private val context: Context
    get() = appContext.reactContext ?: throw CodedException("Context tidak tersedia")

  private fun detach(uri: String, mode: String): Int =
    context.contentResolver.openFileDescriptor(Uri.parse(uri), mode)?.detachFd()
      ?: throw CodedException("Tidak bisa membuka file")

  // Backup dan jurnal disimpan per file, di penyimpanan privat aplikasi.
  private fun workDir(uri: String): String {
    val id = MessageDigest.getInstance("SHA-256").digest(uri.toByteArray())
      .take(8).joinToString("") { "%02x".format(it) }
    return File(context.filesDir, "work/$id").apply { mkdirs() }.absolutePath
  }

  // Perlu ruang untuk draft dan backup.
  private fun requireSpace(uri: String) {
    val size = context.contentResolver.openFileDescriptor(Uri.parse(uri), "r")?.use { it.statSize } ?: 0L
    if (context.filesDir.usableSpace < size * 2 + 50_000_000) {
      throw CodedException("Ruang penyimpanan tidak cukup untuk backup")
    }
  }

  private fun prefs() = context.getSharedPreferences("ujs", Context.MODE_PRIVATE)

  override fun definition() = ModuleDefinition {
    Name("UjsEngine")

    AsyncFunction("pick") { promise: Promise ->
      val activity = appContext.currentActivity ?: throw CodedException("Activity tidak tersedia")
      if (pending != null) throw CodedException("Dialog masih terbuka")
      val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
        addCategory(Intent.CATEGORY_OPENABLE)
        type = "*/*"
        addFlags(
          Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or
            Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
        )
      }
      pending = promise
      activity.startActivityForResult(intent, OPEN_REQUEST)
    }

    OnActivityResult { _, payload ->
      if (payload.requestCode != OPEN_REQUEST) return@OnActivityResult
      val promise = pending ?: return@OnActivityResult
      pending = null
      val uri = payload.data?.data
      if (payload.resultCode != Activity.RESULT_OK || uri == null) {
        promise.resolve(null)
        return@OnActivityResult
      }
      val resolver = context.contentResolver
      // Sebagian provider tidak memberi izin permanen; izin sementara tetap dipakai.
      runCatching {
        resolver.takePersistableUriPermission(
          uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
        )
      }
      val name = resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { if (it.moveToFirst()) it.getString(0) else null } ?: "tanpa-nama"
      promise.resolve(mapOf("uri" to uri.toString(), "name" to name))
    }

    AsyncFunction("open") { uri: String, lines: Boolean ->
      Native.open(detach(uri, "r"), lines, workDir(uri))
    }

    AsyncFunction("children") { uri: String, parent: Double, offset: Double, limit: Int ->
      Native.children(detach(uri, "r"), parent.toLong(), offset.toLong(), limit)
    }

    AsyncFunction("save") { uri: String, patches: String ->
      val dir = workDir(uri)
      requireSpace(uri)
      Native.save(detach(uri, "rw"), dir, patches)
    }

    AsyncFunction("restore") { uri: String ->
      Native.restore(detach(uri, "rw"), workDir(uri))
    }

    AsyncFunction("searchStart") { uri: String, query: String, inKey: Boolean, inValue: Boolean, types: String, drafts: String, collect: String ->
      // collect = "<sort>\u0000<key>\u0000<key>..."
      val cut = collect.indexOf('\u0000')
      val sort = if (cut < 0) -1 else collect.substring(0, cut).toInt()
      val keys = if (cut < 0) "" else collect.substring(cut + 1)
      Native.searchStart(detach(uri, "r"), query, inKey, inValue, types, drafts, keys, sort)
    }

    AsyncFunction("searchStep") { slot: Int, limit: Int -> Native.searchStep(slot, limit) }

    AsyncFunction("raw") { uri: String, op: String, a: Double, b: Double, value: String ->
      val save = op == "save"
      if (save) requireSpace(uri)
      Native.raw(detach(uri, if (save) "rw" else "r"), workDir(uri), op, a.toLong(), b.toLong(), value)
    }

    Function("freeSpace") { -> context.filesDir.usableSpace.toDouble() }

    // Pilihan tema: "system", "light", atau "dark".
    Function("getTheme") { -> prefs().getString("theme", "system") }
    Function("setTheme") { value: String -> prefs().edit().putString("theme", value).apply() }

    AsyncFunction("read") { uri: String, start: Double, end: Double ->
      Native.read(detach(uri, "r"), start.toLong(), end.toLong())
    }

    AsyncFunction("backup") { uri: String, op: String, name: String ->
      if (op == "create" || op == "restore") requireSpace(uri)
      Native.backup(detach(uri, if (op == "restore") "rw" else "r"), workDir(uri), op, name)
    }

    AsyncFunction("selfTest") { ->
      Native.selfTest(File(context.cacheDir, "selftest").absolutePath)
    }
  }
}
