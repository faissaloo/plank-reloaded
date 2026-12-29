//--------------------- Copyright Block ----------------------
/*

PrayTimes.js: Prayer Times Calculator (ver 2.3)
Copyright (C) 2007-2011 PrayTimes.org

Developer: Hamid Zarrabi-Zadeh
License: GNU LGPL v3.0

TERMS OF USE:
	Permission is granted to use this code, with or
	without modification, in any website or application
	provided that credit is given to the original work
	with a link back to PrayTimes.org.

This program is distributed in the hope that it will
be useful, but WITHOUT ANY WARRANTY.

PLEASE DO NOT REMOVE THIS COPYRIGHT BLOCK.

*/
// Violet adaptation of faissaloo/azan-gnome-shell-extension dc6bf17.
// See https://praytimes.org/ and the distribution notes in AZAN.md.
// All event values are absolute UTC milliseconds. Null means no event.
var day = 86400000, hour = 3600000, rad = Math.PI / 180
var methods = [
    {id:"MWL", name:"Muslim World League", fajr:18, isha:17},
    {id:"ISNA", name:"Islamic Society of North America", fajr:15, isha:15},
    {id:"Egypt", name:"Egyptian General Authority of Survey", fajr:19.5, isha:17.5},
    {id:"Makkah", name:"Umm Al-Qura, Makkah", fajr:18.5, interval:90},
    {id:"Karachi", name:"University of Islamic Sciences, Karachi", fajr:18, isha:18},
    {id:"Tehran", name:"University of Tehran", fajr:17.7, isha:14, maghrib:4.5},
    {id:"MUI", name:"Majelis Ulama Indonesia", fajr:20, isha:18.75, maghrib:2, noon:4}
]
var schools = [
    {name:"Zahiri", label:"Zahiri (default)", factor:1, note:"One shadow length beyond noon’s shadow. Only real solar crossings. No substitute for missing twilight, sunrise or sunset."},
    {name:"Standard", label:"Shafi’i, Hanbali, Maliki", factor:1, note:"One shadow length beyond noon’s shadow. Missing twilight may use a marked half-night estimate."},
    {name:"Hanafi", label:"Hanafi", factor:2, note:"Two shadow lengths beyond noon’s shadow, so Asr is normally later. Missing twilight may use a marked half-night estimate."}
]
var prayers = ["Fajr","Dhuhr","Asr","Maghrib","Isha"]
var all = ["Imsak","Fajr","Sunrise","Dhuhr","Asr","Sunset","Maghrib","Isha","Midnight"]
function mod(v,n) { return ((v%n)+n)%n }
function sin(x) { return Math.sin(x*rad) }
function cos(x) { return Math.cos(x*rad) }
function solar(t) {
    var d = t/day - 10957.5
    var g = mod(357.529 + .98560028*d,360)
    var q = mod(280.459 + .98564736*d,360)
    var l = q + 1.915*sin(g) + .020*sin(2*g)
    var e = 23.439 - .00000036*d
    var ra = Math.atan2(cos(e)*sin(l),cos(l))/rad
    return {eq:mod(q-ra+180,360)-180, dec:Math.asin(sin(e)*sin(l))/rad}
}
function altitude(t,lat,lon) {
    var sun=solar(t)
    var h=mod(t,day)/day*360 + lon + sun.eq - 180
    var y=sin(lat)*sin(sun.dec) + cos(lat)*cos(sun.dec)*cos(h)
    return Math.asin(Math.max(-1,Math.min(1,y)))/rad
}
// Bisect actual altitude crossings. A grazing extremum or an unreachable
// angle cannot become a time by clamping the inverse cosine.
function crossing(alt,lo,hi,angle,rising) {
    var sign=rising ? 1 : -1
    if (sign*(alt(lo)-angle)>=0 || sign*(alt(hi)-angle)<=0) return null
    while (hi-lo>100) {
        var mid=(lo+hi)/2
        if (sign*(alt(mid)-angle)<0) lo=mid
        else hi=mid
    }
    return (lo+hi)/2
}
function extremum(alt,center,sign) {
    var a=center-3*hour,b=center+3*hour
    for (var i=0;i<22;i++) {
        var left=(2*a+b)/3,right=(a+2*b)/3
        if (sign*alt(left)<sign*alt(right)) a=left
        else b=right
    }
    return (a+b)/2
}
function cycle(date,lat,lon,m,school) {
    // date is the UTC midnight index for the corresponding solar day.
    var mean=date*day + (12-lon/15)*hour
    var noon=mean
    for (var i=0;i<3;i++) noon=mean-solar(noon).eq/15*hour
    function alt(t) {return altitude(t,lat,lon)}
    var low=extremum(alt,noon-day/2,-1)
    var high=extremum(alt,noon,1)
    var end=extremum(alt,noon+day/2,-1)
    function dawn(a) {return crossing(alt,low,high,-a,true)}
    function dusk(a) {return crossing(alt,high,end,-a,false)}
    var sunrise=dawn(.833), sunset=dusk(.833)
    var height=Math.abs(lat)===90 ? -90 : alt(noon)
    var asr=height>0 ? dusk(-Math.atan(1/(school.factor+1/Math.tan(height*rad)))/rad) : null
    var maghrib=sunset===null ? null : m.maghrib ? dusk(m.maghrib) : sunset
    var isha=m.isha ? dusk(m.isha) : null
    if (m.interval && school.name!=="Zahiri" && maghrib!==null) isha=maghrib+m.interval*60000
    return {Fajr:dawn(m.fajr), Sunrise:sunrise, Dhuhr:height>0 ? noon+(m.noon||0)*60000 : null,
        Asr:asr!==null && asr>noon ? asr : null, Sunset:sunset, Maghrib:maghrib, Isha:isha, estimated:{}}
}
function midpoint(a,b) {
    return a!==null && b!==null && b>a && b-a<day ? (a+b)/2 : null
}
function schedule(localDay,lat,lon,offset,method,schoolIndex,estimate) {
    if (![lat,lon,offset,localDay].every(function(n){return typeof n==="number" && isFinite(n)}) ||
        Math.abs(lat)>90 || Math.abs(lon)>180) return []
    var m=methods[method]||methods[0], school=schools[schoolIndex]||schools[0]
    // The date line and political zone boundaries can differ by a whole day.
    var center=localDay-Math.round(offset/86400-lon/360)
    var days=[]
    for(var i=-2;i<=3;i++) days.push(cycle(center+i,lat,lon,m,school))
    if (estimate && school.name!=="Zahiri") {
        for(i=0;i<days.length-1;i++) {
            var a=days[i],b=days[i+1],half=midpoint(a.Sunset,b.Sunrise)
            if(half===null) continue
            if(a.Isha===null && m.isha) {a.Isha=half; a.estimated.Isha=true}
            if(b.Fajr===null) {b.Fajr=half; b.estimated.Fajr=true}
        }
    }
    for(i=1;i<days.length-1;i++) {
        var t=days[i],next=days[i+1]
        t.Imsak=t.Fajr===null ? null : t.Fajr-600000
        t.Midnight=midpoint(t.Sunset,m.id==="Tehran"?next.Fajr:next.Sunrise)
        if(t.estimated.Fajr && t.Imsak!==null) t.estimated.Imsak=true
        if(m.id==="Tehran" && next.estimated.Fajr && t.Midnight!==null) t.estimated.Midnight=true
    }
    return days.slice(1,-1)
}
function upcoming(days,now) {
    var events=[]
    days.forEach(function(d) {
        prayers.forEach(function(name) {
            if(d[name]!==null && isFinite(d[name]) && d[name]>now-60000)
                events.push({name:name,at:d[name],estimated:!!d.estimated[name]})
        })
    })
    return events.sort(function(a,b){return a.at-b.at})
}
function remaining(event,now) {
    if(!event) return "No upcoming prayer"
    var min=Math.ceil((event.at-now)/60000)
    return event.name+(event.estimated?" ≈":"")+(min<=0?" now":" in "+Math.floor(min/60)+"h "+(min%60)+"m")
}
function zoneOffset(table,until,t,fallback) {
    if (!table || t>=until*1000 || t<table[0]*1000) return fallback
    for(var i=table.length-2;i>=0;i-=2) if(t>=table[i]*1000) return table[i+1]
    return fallback
}
function two(n) {return ("0"+n).slice(-2)}
function display(t,off,date,twelve) {
    if(t===null || !isFinite(t) || !isFinite(off)) return "—"
    var local=new Date(t+off*1000),h=local.getUTCHours()
    var diff=Math.floor(local.getTime()/day)-date
    return (twelve?(h%12||12):two(h))+":"+two(local.getUTCMinutes())+":"+two(local.getUTCSeconds())+
        (twelve?(h<12?" am":" pm"):"")+(diff>0?" +1d":diff<0?" −1d":"")
}
