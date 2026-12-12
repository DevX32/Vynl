package com.vynl.vynl_mobile.data

enum class LyricsStatus {
    Loading,
    Ready,
    Missing,
    Failed,
}

data class LyricLine(
    val timeMs: Long,
    val text: String,
    val words: List<LyricWord>,
    val roman: String? = null,
)

data class LyricWord(
    val timeMs: Long,
    val text: String,
    val endMs: Long? = null,
)

data class Lyrics(
    val kind: String,
    val text: String,
    val lines: List<LyricLine>,
) {
    val isSynced: Boolean
        get() = kind == "lrc" || kind == "ttml"

    val synced: Boolean
        get() = isSynced && lines.any { it.timeMs >= 0 }

    fun activeIndex(positionMs: Long): Int {
        if (lines.isEmpty()) return -1
        var index = -1
        for ((position, line) in lines.withIndex()) {
            if (line.timeMs < 0) continue
            if (line.timeMs <= positionMs) index = position else break
        }
        if (index == lines.size - 1 && index >= 0 && positionMs - lines[index].timeMs > LAST_LINE_GRACE_MS) {
            return -1
        }
        return index
    }

    val hasDisplayable: Boolean
        get() = lines.isNotEmpty() || stripStamps(text).isNotBlank()

    companion object {
        private const val LAST_LINE_GRACE_MS = 10_000L

        fun parse(kind: String, text: String): Lyrics {
            if (kind == "ttml") {
                return Lyrics(kind, text, withEstimatedWords(parseTtml(text)))
            }
            return Lyrics(kind, text, withEstimatedWords(parseLrc(text)))
        }

        private val TIMESTAMP_GROUP = Regex("\\[[^\\]]*\\]")

        private fun parseLrc(text: String): List<LyricLine> {
            val lines = mutableListOf<LyricLine>()
            val meta = lrcMeta(text)
            for (raw in text.lines()) {
                val trimmed = raw.trim()
                if (trimmed.isEmpty()) continue
                if (!trimmed.startsWith("[")) continue
                var end = 0
                val stampRun = mutableListOf<MatchResult>()
                for (group in TIMESTAMP_GROUP.findAll(trimmed)) {
                    if (group.range.first != end) break
                    stampRun += group
                    end = group.range.last + 1
                }
                if (stampRun.isEmpty()) continue
                val body = trimmed.substring(end)
                val times = mutableListOf<Long>()
                for (group in stampRun) {
                    times += parseStamp(group.value.substring(1, group.value.length - 1))
                }
                if (times.isEmpty()) continue
                val clean = stripTags(body)
                if (isCreditLine(clean)) continue
                for (time in times) {
                    lines += LyricLine(time, clean, wordsOf(body))
                }
            }
            val sorted = lines.sortedBy { it.timeMs }
            return sorted.filterIndexed { i, line -> !(i < 3 && line.timeMs in 0 until 10_000 && isHeaderLine(line.text, meta)) }
        }

        private val P_REGEX = Regex("<p\\b([^>]*)>(.*?)</p>", RegexOption.DOT_MATCHES_ALL)
        private val SPAN_REGEX = Regex("<span\\b([^>]*)>(.*?)</span>", RegexOption.DOT_MATCHES_ALL)
        private val ATTR_REGEX = { name: String -> Regex("\\b$name\\s*=\\s*\"([^\"]*)\"") }
        private val ROMAN_ROLE = Regex("translat|roman|romaji|translit", RegexOption.IGNORE_CASE)

        private fun ttmlAttr(attrs: String, name: String): String? =
            ATTR_REGEX(name).find(attrs)?.groupValues?.get(1)

        private fun ttmlTime(value: String?): Long? {
            if (value == null) return null
            val base = value.trim()
            val trimmed = if (base.endsWith("s")) base.substring(0, base.length - 1) else base
            if (trimmed.isEmpty()) return null
            if (!trimmed.contains(':')) {
                return trimmed.toDoubleOrNull()?.let { (it * 1000).toLong() }
            }
            val parts = trimmed.split(':')
            val seconds = parts.last().trim().toDoubleOrNull() ?: return null
            val minutes = parts[parts.size - 2].trim().toDoubleOrNull() ?: return null
            val hours = if (parts.size >= 3) parts[parts.size - 3].trim().toDoubleOrNull() ?: 0.0 else 0.0
            return ((hours * 3600.0 + minutes * 60.0 + seconds) * 1000).toLong()
        }

        private fun parseTtml(text: String): List<LyricLine> {
            val lines = mutableListOf<LyricLine>()
            for (match in P_REGEX.findAll(text)) {
                val attrs = match.groupValues[1]
                val time = ttmlTime(ttmlAttr(attrs, "begin")) ?: continue
                val body = match.groupValues[2]
                val words = mutableListOf<LyricWord>()
                val romanParts = mutableListOf<String>()
                for (span in SPAN_REGEX.findAll(body)) {
                    val spanAttrs = span.groupValues[1]
                    val role = ttmlAttr(spanAttrs, "ttm:role")
                        ?: ttmlAttr(spanAttrs, "role")
                        ?: ""
                    val isRoman = ROMAN_ROLE.containsMatchIn(role.lowercase())
                    val begin = if (isRoman) null else ttmlTime(ttmlAttr(spanAttrs, "begin"))
                    val end = if (isRoman) null else ttmlTime(ttmlAttr(spanAttrs, "end"))
                    val spanText = stripTags(span.groupValues[2]).trim()
                    if (spanText.isEmpty()) continue
                    if (isRoman) {
                        romanParts += spanText
                        continue
                    }
                    if (begin == null) continue
                    words += LyricWord(begin, spanText, end)
                }
                val clean = if (words.isNotEmpty()) {
                    words.joinToString(" ") { it.text }.trim()
                } else {
                    stripTags(body).trim()
                }
                val roman = romanParts.joinToString(" ").trim().ifBlank { null }
                if (clean.isBlank() && words.isEmpty()) continue
                if (isCreditLine(clean)) continue
                lines += LyricLine(time, clean, words, roman)
            }
            return lines.sortedBy { it.timeMs }
        }

        private fun parseStamp(stamp: String): List<Long> {
            val times = mutableListOf<Long>()
            for (part in stamp.split('[')) {
                val trimmed = part.trim().trimEnd(']').trim()
                val pieces = trimmed.split(':')
                if (pieces.size < 2) continue
                val seconds = pieces.last().replace(',', '.').toDoubleOrNull() ?: continue
                val minutes = pieces[pieces.size - 2].toDoubleOrNull() ?: continue
                times += ((minutes * 60.0 + seconds) * 1000.0).toLong()
            }
            return times
        }

        private fun stripTags(body: String): String =
            body.replace(Regex("<[^>]*>"), "").trim()

        private fun wordsOf(body: String): List<LyricWord> {
            if (!body.contains('<')) return emptyList()
            val words = mutableListOf<LyricWord>()
            val pattern = Regex("<(\\d{1,3}):(\\d{1,2}(?:[.:]\\d{1,3})?)>([^<]*)")
            for (match in pattern.findAll(body)) {
                val minutes = match.groupValues[1].toDoubleOrNull() ?: continue
                val seconds = match.groupValues[2].replace(',', '.').toDoubleOrNull() ?: continue
                val text = match.groupValues[3].trim()
                if (text.isEmpty()) continue
                words += LyricWord(((minutes * 60.0 + seconds) * 1000.0).toLong(), text)
            }
            return words
        }

        private fun withEstimatedWords(lines: List<LyricLine>): List<LyricLine> {
            if (lines.isEmpty()) return lines
            return lines.mapIndexed { index, line ->
                if (line.words.isEmpty() && line.timeMs >= 0L && !isInstrumental(line.text)) {
                    val end = nextTimedLine(lines, index, line.timeMs)
                    line.copy(words = distributeWords(line.text, line.timeMs, end))
                } else {
                    line
                }
            }
        }

        private fun nextTimedLine(lines: List<LyricLine>, index: Int, after: Long): Long {
            for (i in index + 1 until lines.size) {
                if (lines[i].timeMs > after) return lines[i].timeMs
            }
            return after + 4_000L
        }

        private fun distributeWords(text: String, start: Long, end: Long): List<LyricWord> {
            val parts = text.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
            if (parts.isEmpty()) return emptyList()
            val span = (end - start).coerceAtLeast(1L)
            val slice = span.toDouble() / parts.size
            return parts.mapIndexed { index, part ->
                LyricWord((start + index * slice).toLong(), part)
            }
        }
    }
}

fun wordEndAt(words: List<LyricWord>, index: Int): Long {
    val word = words[index]
    word.endMs?.takeIf { it > word.timeMs }?.let { return it }
    if (index + 1 < words.size) {
        val next = words[index + 1]
        if (next.timeMs > word.timeMs) return next.timeMs
    }
    return word.timeMs + 450L
}

fun wordFill(words: List<LyricWord>, index: Int, positionMs: Long): Float {
    val word = words[index]
    if (positionMs <= word.timeMs) return 0f
    val end = wordEndAt(words, index)
    val span = end - word.timeMs
    if (span <= 0L) return 1f
    return ((positionMs - word.timeMs).toFloat() / span).coerceIn(0f, 1f)
}

private val SYMBOLS_ONLY = Regex("^[\\s\\p{P}\\p{S}]+$")
private val CREDIT_LINE = Regex(
    "^(?:composed|written|lyrics?|produced|arranged|music|performed|sung|vocals?|rap|mixed|mastered|engineered|recorded|programmed|published|translated|romanized|transcribed|courtesy|source)\\b\\s*(?:by|:)|^(?:作词|作詞|作曲|编曲|編曲|制作人|製作人|演唱|翻译|翻譯|词|詞|曲)\\s*[:：]",
    RegexOption.IGNORE_CASE,
)

private fun isCreditLine(text: String): Boolean {
    val t = text.trim()
    if (t.isEmpty()) return false
    if (CREDIT_LINE.containsMatchIn(t)) return true
    return (t.startsWith("℗") || t.startsWith("©") || t.startsWith("(")) &&
        Regex("\\b(?:by|records|music|copyright|rights)\\b", RegexOption.IGNORE_CASE).containsMatchIn(t)
}

private fun lrcMeta(text: String): Pair<String, String> {
    var title = ""
    var artist = ""
    for (raw in text.lineSequence()) {
        val line = raw.trim()
        if (title.isEmpty()) Regex("^\\[ti:\\s*(.*?)\\s*]", RegexOption.IGNORE_CASE).find(line)?.let { title = it.groupValues[1].trim() }
        if (artist.isEmpty()) Regex("^\\[ar:\\s*(.*?)\\s*]", RegexOption.IGNORE_CASE).find(line)?.let { artist = it.groupValues[1].trim() }
        if (title.isNotEmpty() && artist.isNotEmpty()) break
    }
    return title to artist
}

private fun isHeaderLine(text: String, meta: Pair<String, String>): Boolean {
    val t = text.trim().lowercase()
    if (t.isEmpty()) return false
    val title = meta.first.trim().lowercase()
    val artist = meta.second.trim().lowercase()
    if (title.isNotEmpty() && artist.isNotEmpty()) {
        if (t == "$title - $artist" || t == "$artist - $title") return true
        if (t == "$title — $artist" || t == "$artist — $title") return true
    }
    if (title.isNotEmpty() && t == title) return true
    return false
}
private val WRAP_OPEN = Regex("^[\\[({<\u3010\uff08\\s\u266a\u266b\u2669\u266c*]+")
private val WRAP_CLOSE = Regex("[\\s:;,.·\u2026~\uff5e\\-\u2013\u2014_)\\]}>\uff09\u3011\u266a\u266b\u2669\u266c*]+$")
private val STAMP_RE = Regex("\\[[ \\t]*(\\d{1,3}):(\\d{1,2})(?::(\\d{1,4}))?(?:[.,](\\d{1,4}))?[ \\t]*]")
private val WORD_TAG_RE = Regex("<[ \\t]*(\\d{1,3}):(\\d{1,2})(?::(\\d{1,4}))?(?:[.,](\\d{1,4}))?[ \\t]*>")
private val WHITESPACE_RE = Regex("\\s+")
private val INSTRUMENTAL_WORD = Regex(
    "^(?:instrumental|inst\\.?|interlude|intermission|outro|intro|solo|break|bridge|" +
        "build[\\s._-]?up|fade[\\s._-]?(?:out|in)|prelude|postlude|reprise|" +
        "silence|soundcheck|music)$",
    RegexOption.IGNORE_CASE,
)
private val INSTRUMENTAL_PHRASE = Regex(
    "^(?:(?:instrumental|inst\\.?|music)[\\s._-]+(?:break|solo|section|pass|part|interlude|intro|outro)|" +
        "(?:guitar|piano|string|sax|synth|drum|flute|violin|cello|trumpet|organ)[\\s._-]*solo|" +
        "no\\s+lyrics?|end\\s+of\\s+song)$",
    RegexOption.IGNORE_CASE,
)

fun isInstrumental(text: String): Boolean {
    val value = text.trim()
    if (value.isEmpty()) return true
    if (SYMBOLS_ONLY.matches(value)) return true
    val unwrapped = WRAP_OPEN.replace(value, "").let { WRAP_CLOSE.replace(it, "") }.trim()
    if (unwrapped.isEmpty()) return true
    if (SYMBOLS_ONLY.matches(unwrapped)) return true
    return INSTRUMENTAL_WORD.matches(unwrapped) || INSTRUMENTAL_PHRASE.matches(unwrapped)
}

fun stripStamps(text: String): String =
    text.lines()
        .joinToString("\n") { line ->
            line.replace(STAMP_RE, "").replace(WORD_TAG_RE, "")
        }
        .replace(Regex("\n{3,}"), "\n\n")
        .trim()

fun stanzasOf(text: String): List<List<String>> {
    val stanzas = mutableListOf<List<String>>()
    var current = mutableListOf<String>()
    for (raw in text.lines()) {
        val line = raw.replace(STAMP_RE, "").replace(WORD_TAG_RE, "").replace(WHITESPACE_RE, " ").trim()
        if (line.isEmpty()) {
            if (current.isNotEmpty()) {
                stanzas += current
                current = mutableListOf()
            }
            continue
        }
        if (isCreditLine(line)) continue
        current += line
    }
    if (current.isNotEmpty()) stanzas += current
    return stanzas
}
