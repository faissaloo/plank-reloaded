function two(n) { return ("0" + n).slice(-2) }
function formatTime(time, showSeconds) {
    return two(time.getUTCHours()) + ":" + two(time.getUTCMinutes()) +
           (showSeconds ? ":" + two(time.getUTCSeconds()) : "")
}
function prayerTime(instant, offset, today) {
    if (instant === null || !isFinite(instant) || !isFinite(offset)) return "—"
    var local = instant + offset * 1000
    var diff = Math.floor(local / 86400000) - today
    return formatTime(new Date(local), true) + (diff > 0 ? " +1d" : diff < 0 ? " −1d" : "")
}
function clock(now, seconds, london) {
    if (!isFinite(seconds) || !isFinite(london)) return ["--:--", ""]
    var instant = now + seconds * 1000
    var time = new Date(instant)
    var delta = Math.floor(instant/86400000) - Math.floor((now+london*1000)/86400000)
    var minutes = Math.round((seconds-london)/60)
    var hours = Math.abs(minutes)/60
    var diff = (minutes < 0 ? "−" : "+") + Math.floor(hours)
    if (minutes % 60) diff += ":" + two(Math.abs(minutes)%60)
    return [formatTime(time, false),
            (delta < 0 ? "Yesterday" : delta > 0 ? "Tomorrow" : "Today") + ", " +
            diff + (hours === 1 ? "HR" : "HRS")]
}
