// Run with node test-clock.cjs. The applet obtains current offsets from Plasma.
const assert = require("node:assert/strict")
const fs = require("node:fs")
const vm = require("node:vm")
const helpers = fs.readFileSync(__dirname + "/worldclock/contents/ui/clock.js","utf8")
const clock = vm.runInNewContext(helpers + "\nclock")
const winter = Date.UTC(2026,11,29,2,45)
const summer = Date.UTC(2026,6,1,23,30)
function verify(now, zone, london, time, label) {
    assert.deepEqual(Array.from(clock(now, zone*3600, london*3600)), [time,label])
}
verify(winter,0,0,"02:45","Today, +0HRS")
verify(winter,-5,0,"21:45","Yesterday, −5HRS")
verify(winter,11,0,"13:45","Today, +11HRS")
verify(winter,5.75,0,"08:30","Today, +5:45HRS")
verify(winter,-3.5,0,"23:15","Yesterday, −3:30HRS")
verify(summer,1,1,"00:30","Today, +0HRS")
verify(summer,0,1,"23:30","Yesterday, −1HR")
verify(Date.UTC(2026,11,31,22,0),4,0,"02:00","Tomorrow, +4HRS")
