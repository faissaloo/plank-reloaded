// Standalone tests for the exact same script imported by Plasma.
const assert = require("node:assert/strict")
const fs = require("node:fs")
const vm = require("node:vm")
const s = {}
vm.runInNewContext(fs.readFileSync(__dirname+"/worldclock/contents/ui/prayer.js","utf8"), s)
const clock = {}
vm.runInNewContext(fs.readFileSync(__dirname+"/worldclock/contents/ui/clock.js","utf8"), clock)
const date = text => Date.parse(text)/s.day
const winter = date("2026-12-21"), summer = date("2026-06-21")
const london = (day, school=0, estimates=true, method=0) =>
    s.schedule(day,51.5,-.12,day===summer?3600:0,method,school,estimates)
function absent(times, names) {
    for (const n of names.split(" ")) {
        assert.strictEqual(times[n],null,n+" should be absent")
        assert.equal(clock.prayerTime(times[n],0,0),"—")
        assert.ok(!times.estimated[n])
    }
}
for(const day of [winter,summer,date("2026-03-20"),date("2026-09-22")]) {
    const [zahiri,standard,hanafi] = [0,1,2].map(i=>london(day,i)[1])
    assert.equal(zahiri.Asr,standard.Asr)
    assert.ok(hanafi.Asr>standard.Asr && hanafi.Asr<standard.Sunset)
    const cot = t=>1/Math.tan(s.altitude(t,51.5,-.12)*Math.PI/180)
    for(const [t,f] of [[zahiri,1],[standard,1],[hanafi,2]]) {
        assert.ok(Math.abs(cot(t.Asr)-cot(t.Dhuhr)-f)<.001)
    }
}
const june = london(summer)
absent(june[1],"Imsak Fajr Isha")
assert.ok(june[1].Sunrise<june[1].Sunset)
assert.ok(Math.abs(s.altitude(june[1].Sunrise,51.5,-.12)+.833)<.001)
assert.equal(s.upcoming(june,june[1].Maghrib+61000)[0].at,june[2].Dhuhr)
assert.ok(s.upcoming(june,summer*s.day).every(e=>e.name!=="Isha" && e.name!=="Fajr"))
for(const school of [1,2]) {
    const t=london(summer,school)
    assert.equal(t[1].Isha,(t[1].Sunset+t[2].Sunrise)/2)
    assert.ok(t[1].estimated.Isha && t[1].estimated.Fajr)
    absent(london(summer,school,false)[1],"Fajr Isha")
}
const polar=(day,lat,school=0)=>s.schedule(day,lat,18.96,3600,0,school,true)[1]
for(const lat of [69.65,78.22,89.5,-69.65,-78.22]) {
    const light=polar(lat>0?summer:winter,lat)
    const dark=polar(lat>0?winter:summer,lat)
    absent(light,"Imsak Fajr Sunrise Sunset Maghrib Isha Midnight")
    absent(dark,"Sunrise Dhuhr Asr Sunset Maghrib Midnight")
    assert.ok(light.Dhuhr!==null)
}
const tromso=polar(winter,69.65)
assert.ok(tromso.Fajr && tromso.Isha) // actual twilight can occur without sunrise
absent(polar(summer,69.65,2),"Fajr Isha")
const noSun=s.schedule(winter,89,0,0,0,0,true)
assert.equal(s.upcoming(noSun,winter*s.day).length,0)
assert.equal(s.remaining(undefined,0),"No upcoming prayer")
assert.equal(s.schedule(summer,NaN,2,0,0,0,true).length,0)
const dec=london(winter)
assert.equal(s.upcoming(dec,dec[1].Isha+60000)[0].at,dec[2].Fajr)
assert.notEqual(dec[2].Fajr,dec[1].Fajr+s.day)
assert.equal(s.remaining({at:dec[1].Fajr,name:"Fajr"},dec[1].Fajr-1),"Fajr in 0h 1m")
assert.equal(s.remaining({at:dec[1].Fajr,name:"Fajr"},dec[1].Fajr),"Fajr now")
assert.equal(clock.prayerTime(61000,0,0),"00:01:01")
assert.equal(clock.prayerTime(0,0,0),"00:00:00")
assert.equal(clock.prayerTime(0,-3600,0),"23:00:00 −1d")
assert.equal(clock.prayerTime(23*s.hour,3600,0),"00:00:00 +1d")
for (const offset of [-18000,0,20700,39600]) {
    const at = winter*s.day + 16*s.hour + 45000
    assert.equal(clock.prayerTime(at,offset,winter).slice(0,5),clock.clock(at,offset,0)[0])
}
assert.equal(london(winter,0,true,3)[1].Isha,null)
const makkah=london(winter,1,false,3)[1]
assert.equal(makkah.Isha-makkah.Maghrib,5400000)
const delta=london(winter,0,true,6)[1].Dhuhr-dec[1].Dhuhr
assert.equal(delta,240000)
const spring=Date.parse("2026-03-29T01:00Z")
const table=[0,0,spring/1000,3600]
assert.equal(s.zoneOffset(table,2e9,spring-1,123),0)
assert.equal(s.zoneOffset(table,2e9,spring,123),3600)
const dateline=s.schedule(winter,1.87,-157.4,14*3600,0,0,true)
assert.equal(Math.floor((dateline[1].Dhuhr+14*s.hour)/s.day),winter)
absent(polar(summer,90),"Fajr Sunrise Dhuhr Asr Sunset Maghrib Isha Midnight")

const calendar = {}
vm.runInNewContext(fs.readFileSync(__dirname+"/worldclock/contents/ui/hijri.js","utf8"), calendar)
const hijri = (iso, shift=0) => calendar.hijri(date(iso),shift)
assert.equal(hijri("1924-07-31"),"Hijri date unavailable")
assert.equal(hijri("1924-08-01"),"1 Muharram 1343 AH")
assert.equal(hijri("1979-11-20"),"1 Muharram 1400 AH")
assert.equal(hijri("2024-03-11"),"1 Ramadan 1445 AH")
assert.equal(hijri("2024-04-10",-1),"30 Ramadan 1445 AH")
assert.equal(hijri("2024-04-09",1),"1 Shawwal 1445 AH")
assert.equal(hijri("2077-11-16"),"30 Dhu al-Hijjah 1500 AH")
assert.equal(hijri("2077-11-17"),"Hijri date unavailable")
assert.equal(calendar.starts.length,158*12+1)
for (const start of calendar.starts.slice(0,-1)) {
    assert.match(calendar.hijri(start-40588,0),/^1 /)
    assert.doesNotMatch(calendar.hijri(start-40588,-1),/^1 /)
}
console.log("Prayer times, shadow factors, polar cases, estimates, DST and Hijri boundaries passed")

const ma = (iso, extra=[]) => calendar.hijri(date(iso),0,true,extra)
assert.equal(ma("2012-11-15"),"Hijri date unavailable")
assert.equal(ma("2012-11-16"),"1 Muharram 1434 AH")
assert.equal(ma("2025-03-02"),"1 Ramadan 1446 AH")
assert.equal(ma("2026-12-29"),"19 Rajab 1448 AH")
assert.equal(hijri("2026-12-29"),"20 Rajab 1448 AH")
assert.equal(ma("2027-01-09"),"Hijri date unavailable")
for(const length of [29,30]) {
    const next = calendar.nextStart([],length)
    assert.equal(ma("2027-01-09",[next]),length===29?"1 Sha‘ban 1448 AH":"30 Rajab 1448 AH")
    assert.equal(ma(calendar.civilDate(next),[next]),"1 Sha‘ban 1448 AH")
}
calendar.morocco.forEach((start,i)=>{
    assert.match(ma(calendar.civilDate(start)),/^1 /)
    if(i) assert.ok([29,30].includes(start-calendar.morocco[i-1]))
})
console.log("Moroccan dates and next-month announcements passed")
