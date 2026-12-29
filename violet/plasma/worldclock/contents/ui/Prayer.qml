import QtQuick 2.15
import QtQuick.Controls 2.15 as C
import QtQuick.Layouts 1.15
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "prayer.js" as Sun
import "hijri.js" as Calendar
import "zones.js" as Zones

Rectangle {
    id: page
    color: "#191925"
    property string city
    property string zone
    property real offset
    property var coordinates
    property bool opened: false
    property bool settings: false
    property double now: Date.now()
    property var prefs: ({method:0, estimate:true, full:true, twelve:false, adjust:0, morocco:false, extraStarts:[], alerts:false, locations:{}})
    readonly property string schoolName: Sun.schools[school].label
    readonly property int school: Math.max(0, Sun.schools.map(function(s){return s.name}).indexOf(Plasmoid.configuration.madhhab))
    readonly property var method: Sun.methods[prefs.method]
    readonly property string key: JSON.stringify([city,zone])
    readonly property var coords: prefs.locations[key] || coordinates
    readonly property bool ready: coords.length === 2 && isFinite(offset)
    readonly property int today: ready ? Math.floor((now+offset*1000)/Sun.day) : 0
    readonly property var days: ready ? Sun.schedule(today,coords[0],coords[1],offset,prefs.method,school,prefs.estimate) : []
    readonly property var current: days.length ? days[1] : null
    readonly property var events: Sun.upcoming(days,now)
    readonly property string summary: ready ? Sun.remaining(events[0],now) : "Set location"
    property var announced: ({})
    onTodayChanged: announced=({})
    function change(field,value) {
        var next=Object.assign({},prefs)
        next[field]=value
        prefs=next
        Plasmoid.configuration.prayerSettings=JSON.stringify(next)
    }
    function eventTime(event) {
        var instant=current[event]
        var shift=Sun.zoneOffset(Zones.offsets[zone],Zones.until,instant,offset)
        return (current.estimated[event]?"≈ ":"")+Sun.display(instant,shift,today,prefs.twelve)
    }
    Component.onCompleted: {
        try {
            var saved=JSON.parse(Plasmoid.configuration.prayerSettings)
            if (saved && (!saved.method || Sun.methods[saved.method])) prefs=Object.assign({},prefs,saved)
        } catch (_) {}
    }
    Core.DataSource {
        id: notifications
        engine: "executable"
        onNewData: disconnectSource(sourceName)
    }
    Timer {
        interval: 10000; repeat: true; running:true
        onTriggered: {
            page.now=Date.now()
            if(!page.prefs.alerts) return
            page.events.forEach(function(e){
                var left=Math.ceil((e.at-page.now)/60000)
                if([0,5,10,15].indexOf(left)<0) return
                var token=page.key+e.name+e.at+":"+left
                if(page.announced[token]) return
                page.announced[token]=true
                // Fixed prayer names and integer thresholds only. No location or user text in the command.
                var message=e.name+(e.estimated?" (estimated)":"")+(left?" in "+left+" min":" now")
                notifications.connectSource("notify-send -a 'Violet World Clock' -i preferences-system-time 'Azan' '"+message+"'")
            })
        }
    }
    component Label: Text {
        color:"#efedf8";font.family:"Noto Sans";font.pixelSize:14
        wrapMode:Text.WordWrap;Layout.fillWidth:true
    }
    component Small: Label {color:"#c4bed6";font.pixelSize:12}
    component Button: C.Button {
        implicitHeight:31
        implicitWidth:contentItem.implicitWidth+22
        contentItem: Text {text:parent.text;color:parent.enabled?"white":"#85858d";font.pixelSize:13;verticalAlignment:Text.AlignVCenter;horizontalAlignment:Text.AlignHCenter}
        background: Rectangle {color:parent.down?"#7532db":parent.hovered?"#504567":"#353545";border.color:"#696a77"}
    }
    component Flag: C.CheckBox {
        Layout.fillWidth:true
        implicitHeight:29
        contentItem: Text {
            text:parent.text
            leftPadding:parent.indicator.width+parent.spacing
            color:parent.enabled?"#f3f0ff":"#8c8997"
            font.pixelSize:13; verticalAlignment:Text.AlignVCenter
        }
    }
    component Coordinate: C.TextField {
        Layout.fillWidth:true; Layout.preferredWidth:100
        color:"white"; selectByMouse:true;placeholderTextColor:"#bbb9c9"
        background: Rectangle {color:"#10101a";border.color:parent.activeFocus?"#aa8bff":"#616171"}
    }
    ColumnLayout {
        anchors.fill:parent;anchors.margins:14;spacing:7
        RowLayout {
            Button {text:page.settings?"‹ Times":"‹ Clock";onClicked:if(page.settings)page.settings=false;else page.opened=false}
            Label {
                text:page.settings?"Calculation":"Azan"
                font.bold:true;font.pixelSize:19;horizontalAlignment:Text.AlignHCenter
            }
            Button {text:"Settings";visible:!page.settings;onClicked:page.settings=true}
        }
        Rectangle {Layout.fillWidth:true;height:1;color:"#56526b"}
        RowLayout {
            Label {text:page.city; font.bold:true;font.pixelSize:18;elide:Text.ElideRight;maximumLineCount:1}
            Small {text:page.schoolName+"  ·  "+page.method.id;color:"#ccbaff";Layout.fillWidth:false}
        }
        ColumnLayout {
            visible:!page.settings && page.current!==null
            spacing:5
            Small {
                text:page.current ? new Date(page.today*Sun.day).toISOString().slice(0,10)+"   ·   "+Calendar.hijri(page.today,page.prefs.adjust,page.prefs.morocco,page.prefs.extraStarts)+"   ·   "+(page.prefs.morocco?"Morocco":"Umm al-Qura")+(page.prefs.adjust?" (adjusted)":"") : ""
            }
            Rectangle {
                Layout.fillWidth:true; height:39; color:"#302545";border.color:"#5e4a80"
                Label {anchors.centerIn:parent;text:page.summary;color:"#ffda90";font.bold:true;font.pixelSize:17}
            }
            ListView {
                id: schedule
                Layout.fillWidth:true;Layout.fillHeight:true;clip:true
                model:page.current ? (page.prefs.full ? Sun.all : Sun.prayers) : []
                C.ScrollBar.vertical: C.ScrollBar {}
                delegate: Rectangle {
                    width:schedule.width; height:Math.max(29,Math.min(50,schedule.height/schedule.count))
                    readonly property bool next:page.events.length>0 && page.events[0].name===modelData && page.current && page.events[0].at===page.current[modelData]
                    color:next?"#3a2d55":index%2?"#20202f":"#161622"
                    Label {
                        anchors {left:parent.left;leftMargin:10;verticalCenter:parent.verticalCenter}
                        text:modelData
                        color:Sun.prayers.indexOf(modelData)<0?"#aaa5bc":"white"
                    }
                    Label {
                        anchors {right:parent.right;rightMargin:10;verticalCenter:parent.verticalCenter}
                        font.family:"Hack";font.pixelSize:15
                        text:page.current?page.eventTime(modelData):""
                        color:next?"#ffda90":"#dfd5ff"
                    }
                }
            }
            Small {
                text: page.school===0 && page.method.interval ? "Makkah uses a fixed Isha interval. Zahiri leaves it unavailable. Select an angle method for Isha." : page.school===0 ?
                    "Zahiri · Asr 1×, same as Shafi’i. No high-latitude substitutions. — means no qualifying solar event." :
                    "Asr "+Sun.schools[page.school].factor+"×.  ≈ marks a half-night estimate.  — means unavailable."
            }
            Small {text:page.zone+"   ·   "+page.coords.join(", ");font.pixelSize:11}
        }
        Label {
            visible:!page.settings && page.current===null
            text:"This city needs coordinates. Use Settings to enter its latitude and longitude."
            Layout.fillHeight:true
        }
        Flickable {
            id: options
            visible:page.settings
            Layout.fillWidth:true;Layout.fillHeight:true
            clip:true;contentHeight:form.implicitHeight+12;boundsBehavior:Flickable.StopAtBounds
            C.ScrollBar.vertical: C.ScrollBar {}
            onVisibleChanged: if(visible) {
                contentY=0
                lat.text=page.coords.length ? String(page.coords[0]) : ""
                lon.text=page.coords.length ? String(page.coords[1]) : ""
            }
            ColumnLayout {
                id:form
                width:options.width-18;spacing:6
                Label {text:"Madhhab";color:"#d2bdff";font.bold:true}
                ColumnLayout {
                    Layout.fillWidth:true
                    Repeater {
                        model:Sun.schools
                        Button {
                            Layout.fillWidth:true
                            text:modelData.label
                            background:Rectangle {color:index===page.school?"#7532db":"#353545";border.color:index===page.school?"#c09aff":"#696a77"}
                            onClicked:Plasmoid.configuration.madhhab=modelData.name
                        }
                    }
                }
                Small {text:Sun.schools[page.school].note}
                Small {text:"Asr uses 1× for Zahiri, Shafi’i, Hanbali and Maliki. Only Hanafi uses 2×. High-latitude estimates are a separate app setting."}
                Flag {
                    text:"Estimate missing twilight at half-night"
                    enabled:page.school!==0
                    checked:enabled && page.prefs.estimate
                    onToggled:page.change("estimate",checked)
                }
                Label {text:"Calculation method";color:"#d2bdff";font.bold:true}
                C.ComboBox {
                    Layout.fillWidth:true;model:Sun.methods.map(function(m){return m.id+" · "+m.name})
                    currentIndex:page.prefs.method
                    onActivated:page.change("method",index)
                }
                Small {
                    text:"Fajr "+page.method.fajr+"°  ·  Isha "+(page.method.isha?page.method.isha+"°":page.school===0?"unavailable. Zahiri excludes the 90-minute interval. Choose an angle method.":"90 min after Maghrib")+
                         (page.method.maghrib?"  ·  Maghrib "+page.method.maghrib+"°":"")
                }
                Flag {text:"Show Imsak, sunrise, sunset and midnight";checked:page.prefs.full;onToggled:page.change("full",checked)}
                Flag {text:"12-hour prayer times";checked:page.prefs.twelve;onToggled:page.change("twelve",checked)}
                Flag {text:"Alerts for featured city at 15, 10, 5 min and start";checked:page.prefs.alerts;onToggled:page.change("alerts",checked)}
                Label {text:"Hijri calendar";color:"#d2bdff";font.bold:true}
                RowLayout {
                    Repeater {
                        model:["Umm al-Qura","Morocco"]
                        Button {
                            text:modelData
                            Layout.fillWidth:true
                            background:Rectangle {color:(index===1)===page.prefs.morocco?"#7532db":"#353545";border.color:"#9482ac"}
                            onClicked:page.change("morocco",index===1)
                        }
                    }
                }
                Small {text:page.prefs.morocco ?
                    "Moroccan announcements since 1434 AH. Last month start: "+Calendar.civilDate(Calendar.nextStart(page.prefs.extraStarts,0))+
                    ". Day 30 stays unavailable until the next start is entered. Select the announced date below." :
                    "Saudi Umm al-Qura calendar (1343–1500 AH). Local sightings may differ."}
                RowLayout {
                    visible:page.prefs.morocco
                    Repeater {
                        model:[29,30]
                        Button {
                            property int candidate:Calendar.nextStart(page.prefs.extraStarts,modelData)
                            text:Calendar.civilDate(candidate)
                            enabled:candidate<=page.today+40588+2
                            onClicked:page.change("extraStarts",page.prefs.extraStarts.concat([candidate]))
                        }
                    }
                    Button {
                        text:"Undo"
                        enabled:page.prefs.extraStarts.length>0
                        onClicked:page.change("extraStarts",page.prefs.extraStarts.slice(0,-1))
                    }
                }
                RowLayout {
                    Label {text:"Hijri date adjustment"}
                    C.SpinBox {from:-2;to:2;value:page.prefs.adjust;onValueModified:page.change("adjust",value)}
                }
                Small {text:"Calendar and day adjustment apply to all cities."}
                Label {text:"Prayer coordinates";color:"#d2bdff";font.bold:true}
                Small {text:"Featured city only ("+page.zone+")."}
                RowLayout {
                    Coordinate {id:lat;placeholderText:"Latitude";text:page.coords.length?String(page.coords[0]):""}
                    Coordinate {id:lon;placeholderText:"Longitude";text:page.coords.length?String(page.coords[1]):""}
                    Button {
                        text:"Apply"
                        enabled:lat.text.trim()!=="" && lon.text.trim()!=="" && Math.abs(Number(lat.text))<=90 && Math.abs(Number(lon.text))<=180
                        onClicked:{
                            var places=Object.assign({},page.prefs.locations)
                            places[page.key]=[Number(lat.text),Number(lon.text)]
                            page.change("locations",places)
                            page.settings=false
                        }
                    }
                }
                Small {text:"Calculated locally with PrayTimes.org solar formulas. Times are approximate and depend on your method and location."}
            }
        }
    }
}
