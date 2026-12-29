function two(n) { return ("0" + n).slice(-2) }
function clock(now, seconds, london) {
    if (!isFinite(seconds) || !isFinite(london)) return ["--:--", ""]
    var instant = now + seconds * 1000
    var time = new Date(instant)
    var delta = Math.floor(instant/86400000) - Math.floor((now+london*1000)/86400000)
    var minutes = Math.round((seconds-london)/60)
    var hours = Math.abs(minutes)/60
    var diff = (minutes < 0 ? "−" : "+") + Math.floor(hours)
    if (minutes % 60) diff += ":" + two(Math.abs(minutes)%60)
    return [two(time.getUTCHours()) + ":" + two(time.getUTCMinutes()),
            (delta < 0 ? "Yesterday" : delta > 0 ? "Tomorrow" : "Today") + ", " +
            diff + (hours === 1 ? "HR" : "HRS")]
}
