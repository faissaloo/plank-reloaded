// Keep a stable cycle even as the displayed query changes after each Tab.
function matches(library, query) {
    var needle = query.trim().toLowerCase()
    if (!needle) return []
    var seen = Object.create(null), first = [], rest = []
    for (var i=0; i<library.length; ++i) {
        var song = library[i], fields = [song.title, song.artist, song.album]
        for (var j=0; j<fields.length; ++j) {
            var text = fields[j] || "", key = text.toLowerCase()
            var at = key.indexOf(needle)
            if (at < 0 || seen[key]) continue
            seen[key] = true
            if (at === 0) first.push(text)
            else rest.push(text)
        }
    }
    return first.concat(rest)
}

function preview(query, next) {
    if (!next || !query.trim() || next === query) return ""
    if (next.toLowerCase().startsWith(query.toLowerCase())) return next.slice(query.length)
    return "  →  " + next
}
