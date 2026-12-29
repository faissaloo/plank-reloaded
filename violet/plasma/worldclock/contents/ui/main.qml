import QtQuick 2.15
import QtQuick.Layouts 1.15
import QtQuick.Controls 2.15 as Controls
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import org.kde.plasma.private.digitalclock 1.0 as Zones
import "clock.js" as Clock
import "directory.js" as Directory

Item {
    id: root
    readonly property var initial: [
        ["London","Europe/London"], ["Dubai","Asia/Dubai"],
        ["Jakarta","Asia/Jakarta"], ["Kuala Lumpur","Asia/Kuala_Lumpur"],
        ["Algiers","Africa/Algiers"], ["Montreal","America/Toronto"],
        ["Melbourne","Australia/Melbourne"]
    ]
    property var cities: initial
    property double now: Date.now()
    function save(list) {
        cities = list
        Plasmoid.configuration.cities = JSON.stringify(list)
    }
    Component.onCompleted: {
        try {
            var stored = JSON.parse(Plasmoid.configuration.cities)
            if (Array.isArray(stored) && stored.length) cities = stored
        } catch (_) {}
    }
    function offset(zone) {
        var source = times.data[zone]
        return source ? Number(source.Offset) : NaN
    }
    Core.DataSource {
        id: times
        engine: "time"
        connectedSources: ["Europe/London"].concat(root.cities.map(function(c) { return c[1] }).filter(function(z,i,a) {return z !== "Europe/London" && a.indexOf(z) === i}))
        interval: 60000
        intervalAlignment: Core.Types.AlignToMinute
        onNewData: root.now = Date.now()
    }
    Plasmoid.backgroundHints: Core.Types.NoBackground
    Plasmoid.preferredRepresentation: (Plasmoid.formFactor === Core.Types.Horizontal || Plasmoid.formFactor === Core.Types.Vertical) ? Plasmoid.compactRepresentation : Plasmoid.fullRepresentation
    Plasmoid.compactRepresentation: Core.IconItem {
        source: "preferences-system-time"
        MouseArea { anchors.fill: parent; onClicked: Plasmoid.expanded = !Plasmoid.expanded }
    }
    Plasmoid.fullRepresentation: Rectangle {
        id: face
        Layout.minimumWidth: 300
        Layout.minimumHeight: 360
        Layout.preferredWidth: 408
        Layout.preferredHeight: 558
        width: 370
        height: 534
        color: "#343341"
        border.color: "#858297"
        property bool editing: false
        property bool adding: false
        property bool custom: Directory.places.length === 0
        function beginAdd() {
            face.adding = true
            face.custom = !Directory.places.length
            search.clear()
            nickname.clear()
            search.forceActiveFocus()
        }
        function addCity(name,zone,coords) {
            root.save(root.cities.concat([[name,zone].concat(coords || [])]))
            adding = false
            citiesList.positionViewAtEnd()
        }
        function present(name,zone) {
            return root.cities.some(function(c){return c[0].toLowerCase()===name.toLowerCase() && c[1]===zone})
        }
        component Field: Controls.TextField {
            Layout.fillWidth: true
            color: "#fafaff"
            placeholderTextColor: "#c4bed6"
            background: Rectangle { color: "#10101a"; border.color: parent.activeFocus ? "#9456ef" : "#50515b" }
        }
        readonly property real pad: 8
        property int focusCity: 0
        readonly property var selected: root.cities[Math.min(focusCity,root.cities.length-1)]
        readonly property var location: {
            if (selected.length >= 4) return selected.slice(2,4)
            var defaults = {
                "Europe/London":[51.5,-.12], "Asia/Dubai":[25.25,55.28],
                "Asia/Jakarta":[-6.17,106.83], "Asia/Kuala_Lumpur":[3.17,101.7],
                "Africa/Algiers":[36.76,3.05], "America/Toronto":[45.47,-73.75],
                "Australia/Melbourne":[-37.82,144.97]
            }
            var known = root.initial.some(function(c){return c[0] === selected[0] && c[1] === selected[1]})
            return known ? defaults[selected[1]] : []
        }
        function zoneHour(city) {
            return ((root.now/1000+root.offset(city[1]))%86400)/3600
        }
        Prayer {
            id: azan
            anchors.fill: parent
            visible: opened
            city: face.selected[0]
            zone: face.selected[1]
            offset: root.offset(zone)
            coordinates: face.location
        }
        Item {
            id: instrument
            anchors.fill: parent
            visible: !face.editing && !face.adding && !azan.opened
            readonly property int columns: width >= 345 ? 3 : 2
            readonly property real rows: Math.min(3,Math.ceil((root.cities.length-1)/columns))
            readonly property real dialSize:Math.min(width-24,Math.max(156,height-86-rows*72))
            RowLayout {
                anchors {left:parent.left;right:parent.right;top:parent.top;margins:7}
                spacing:7
                ClockKey {text:"EDIT";onClicked:face.editing=true}
                ClockTitle {section:"World Clock"}
                ClockKey {text:"+";implicitWidth:48;Accessible.name:"Add city";onClicked:face.beginAdd()}
            }
            Rectangle {
                id:display
                anchors {left:parent.left;right:parent.right;margins:8}
                y:38;height:globe.height+8
                color:"#10101a";border.color:"#757185"
                readonly property real shift:root.offset(face.selected[1])
                readonly property var localDate:new Date(root.now+(isFinite(shift)?shift:0)*1000)
                readonly property string utc:Math.abs(shift)%3600 ? (Math.floor(Math.abs(shift)/3600)+":"+Clock.two(Math.abs(shift/60)%60)) : String(Math.abs(shift)/3600)
                Repeater {
                    model:2
                    Column {
                        visible:display.width>=340 && isFinite(display.shift)
                        x:index===0?10:display.width-width-10
                        y:9;spacing:2
                        Text {
                            anchors.horizontalCenter:parent.horizontalCenter
                            text:index===0?["SUN","MON","TUE","WED","THU","FRI","SAT"][display.localDate.getUTCDay()]||"":"UTC"
                            color:"#bcaae8";font.family:"Hack";font.pixelSize:10;font.bold:true
                        }
                        Text {
                            text:index===0?display.localDate.toISOString().slice(5,10).split("-").reverse().join("/"):(display.shift<0?"−":"+")+display.utc
                            color:"#95f2c8";font.family:"Hack";font.pixelSize:12
                        }
                    }
                }
            }
            Dial {
                id:globe
                anchors.horizontalCenter:parent.horizontalCenter
                y:display.y+4;width:instrument.dialSize;height:width
                readonly property var reading: Clock.clock(root.now,root.offset(face.selected[1]),root.offset("Europe/London"))
                city: face.selected[0]
                timeText: reading[0]
                offsetText: reading[1]
                latitude: face.location.length ? face.location[0] : 18
                longitude: face.location.length ? face.location[1] : root.offset(face.selected[1])/240
                located: face.location.length === 2
                hour: face.zoneHour(face.selected)
                markers: root.cities.map(function(c){return face.zoneHour(c)})
                Behavior on longitude { NumberAnimation { duration: 380; easing.type: Easing.InOutQuad } }
                Behavior on latitude { NumberAnimation { duration: 380; easing.type: Easing.InOutQuad } }
            }
            Rectangle {
                id:prayerBar
                height:27
                anchors {left:parent.left;right:parent.right;margins:8}
                y:display.y+display.height+4
                color:openPrayer.pressed?"#221e2d":openPrayer.containsMouse?"#605c72":"#474754"
                border.color:"#151424"
                Rectangle {x:1;y:1;width:parent.width-2;height:1;color:"#9996ae"}
                Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
                Text {
                    anchors {left:parent.left; leftMargin:9; right:countdown.left; rightMargin:5; verticalCenter:parent.verticalCenter}
                    elide: Text.ElideRight
                    text: "AZAN  ·  "+azan.schoolName
                    font.family: "Hack"; font.pixelSize: 11; color: "#f4f2fd"
                }
                Text {
                    anchors {right:parent.right;rightMargin:9;verticalCenter:parent.verticalCenter}
                    id: countdown
                    text: azan.summary+"  ›"
                    color:"#ffcd71";font.family:"Hack";font.pixelSize:12
                }
                MouseArea {
                    id:openPrayer
                    anchors.fill:parent; hoverEnabled:true
                    cursorShape:Qt.PointingHandCursor
                    Accessible.name:"Prayer times for "+face.selected[0]
                    onClicked: azan.opened=true
                }
            }
            GridView {
                id: bank
                anchors { left:parent.left; right:parent.right; margins:6 }
                y: prayerBar.y+prayerBar.height+2
                height: Math.max(0,parent.height-y-6)
                clip: true
                cellWidth: width/instrument.columns
                cellHeight: Math.min(100,Math.max(64,height/Math.max(1,instrument.rows)))
                model: root.cities.length-1
                Controls.ScrollBar.vertical: Controls.ScrollBar {}
                delegate: Item {
                    width: bank.cellWidth; height: bank.cellHeight
                    readonly property int cityIndex: index < face.focusCity ? index : index+1
                    readonly property var city: root.cities[cityIndex] || face.selected
                    readonly property var reading: Clock.clock(root.now,root.offset(city[1]),root.offset("Europe/London"))
                    readonly property bool day: face.zoneHour(city)>=6 && face.zoneHour(city)<18
                    Rectangle {
                        anchors.fill:parent; anchors.margins:2
                        color: touch.containsMouse ? "#392b55" : "#10101a"
                        border.color:"#757185"
                        Rectangle {anchors.bottom:parent.bottom; width:parent.width; height:1; color:"#616271"}
                        Rectangle {anchors.right:parent.right; height:parent.height; width:1; color:"#616271"}
                    }
                    Column {
                        width: parent.width-12
                        anchors.centerIn:parent
                        Text {
                            width: parent.width; text:city[0]
                            horizontalAlignment: Text.AlignHCenter; color:"#efedf8"
                            font.family:"Noto Sans"; font.pixelSize:13; font.bold:true
                            fontSizeMode:Text.Fit; minimumPixelSize:11; elide:Text.ElideRight
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text:reading[0]; color: day ? "#ffcd71" : "#95f2c8"
                            font.family:"Hack"; font.pixelSize:Math.min(24,bank.cellWidth*.195)
                        }
                        Text {
                            anchors.horizontalCenter: parent.horizontalCenter
                            text:reading[1].replace("Yesterday","Yest.").replace("Tomorrow","Tom.")
                            color:"#b1afc1";font.pixelSize:10; font.family:"Hack"
                        }
                    }
                    MouseArea {
                        id:touch
                        anchors.fill:parent; hoverEnabled:true
                        cursorShape:Qt.PointingHandCursor
                        onClicked: face.focusCity=cityIndex
                        Accessible.name:city[0]+" "+reading[0]
                    }
                }
            }
        }
        RowLayout {
            id: header
            visible: face.editing || face.adding
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: face.pad }
            spacing: 8
            ClockTitle {section:face.adding?"Add city":"Cities"}
            ClockKey {
                text: "Reset"
                visible: face.editing && !face.adding
                onClicked: root.save(root.initial)
            }
            ClockKey {
                text: face.adding ? "Cancel" : face.editing ? "Done" : "Edit"
                onClicked: if (face.adding) face.adding = false; else {face.focusCity = 0; face.editing = false}
            }
            ClockKey {
                text: "+"; Accessible.name: "Add city"
                visible: !face.adding
                onClicked: face.beginAdd()
            }
        }
        ListView {
            id: citiesList
            visible: face.editing && !face.adding
            anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom; margins: face.pad }
            clip: true
            model: root.cities
            Controls.ScrollBar.vertical: Controls.ScrollBar {}
            delegate: Item {
                width: citiesList.width
                height: Math.max(54,Math.min(96, citiesList.height / citiesList.count))
                readonly property var reading: Clock.clock(root.now,root.offset(modelData[1]),root.offset("Europe/London"))
                Rectangle {anchors.fill:parent;color:index%2?"#1b1a29":"#10101a"}
                Column {
                    anchors { left: parent.left; leftMargin:7; right: rightPart.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    Text { text: reading[1]; color: "#c4bed6"; font.family: "Noto Sans"; font.pixelSize: 12 }
                    Text {
                        text: modelData[0]; color: "#95f2c8"
                        font.family: "Noto Sans"; font.pixelSize: Math.min(16,parent.parent.height*.31)
                        width: parent.width; elide: Text.ElideRight
                    }
                }
                Row {
                    id: rightPart
                    anchors { right: parent.right; rightMargin:6; verticalCenter: parent.verticalCenter }
                    spacing: 5
                    Text {
                        visible: !face.editing
                        text: reading[0]; color: "#fafaff"
                        font.family: "Noto Sans"; font.weight: Font.Light
                        font.pixelSize: Math.min(citiesList.width*.14,parent.parent.height*.71)
                    }
                    Repeater {
                        model: face.editing ? ["↑","↓","−"] : []
                        ClockKey {
                            property int row: parent.parent.rowIndex
                            text: modelData
                            enabled: index === 0 ? row > 0 : index === 1 ? row < root.cities.length-1 : root.cities.length > 1
                            Accessible.name: ["Move up","Move down","Remove"][index]
                            onClicked: {
                                var list = root.cities.slice()
                                var entry = list.splice(row,1)[0]
                                if (index < 2) list.splice(row + (index === 0 ? -1 : 1),0,entry)
                                root.save(list)
                            }
                        }
                    }
                }
                property int rowIndex: index
            }
        }
        ColumnLayout {
            visible: face.adding
            anchors.fill: citiesList
            RowLayout {
                Field {
                    id: search
                    placeholderText: face.custom ? "Search time zones" : "Search cities"
                }
                ClockKey {
                    visible: Directory.places.length > 0
                    text: face.custom ? "Cities" : "Custom"
                    onClicked: {
                        face.custom = !face.custom
                        search.clear()
                        if (face.custom) nickname.forceActiveFocus()
                        else search.forceActiveFocus()
                    }
                }
            }
            Field { id: nickname; visible: face.custom; placeholderText: "City name (optional)"; maximumLength: 64 }
            ListView {
                id: places
                visible: !face.custom
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true
                model: {
                    if (!face.adding || face.custom) return []
                    var q = search.text.toLowerCase().trim()
                    if (!q.length) return Directory.places
                    var matching = [], other = []
                    Directory.places.forEach(function(c) {
                        var pos = c[0].toLowerCase().indexOf(q)
                        if (pos === 0) matching.push(c)
                        else if (pos > 0 || c[2].toLowerCase().indexOf(q) >= 0) other.push(c)
                    })
                    return matching.concat(other)
                }
                onModelChanged: positionViewAtBeginning()
                Controls.ScrollBar.vertical: Controls.ScrollBar {}
                delegate: Controls.ItemDelegate {
                    width: places.width
                    enabled: !face.present(modelData[0],modelData[1])
                    contentItem: Text {
                        text: modelData[0] + "  ·  " + modelData[2]
                        color: enabled ? "#fafaff" : "#81818c"; elide: Text.ElideRight
                    }
                    background: Rectangle { color: parent.hovered ? "#6932ba" : index%2?"#1b1a29":"#10101a" }
                    onClicked: face.addCity(modelData[0],modelData[1],modelData.slice(3,5))
                }
                Text {
                    visible: places.count === 0
                    text: "No match. Use Custom to pick a time zone."
                    color: "#c4bed6"; width: parent.width; wrapMode: Text.WordWrap
                }
            }
            ListView {
                id: results
                visible: face.custom
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true
                model: Zones.TimeZoneFilterProxy {
                    sourceModel: Zones.TimeZoneModel {}
                    filterString: search.text
                }
                delegate: Controls.ItemDelegate {
                    width: results.width
                    property string label: nickname.text.trim() || model.city || model.timeZoneId
                    enabled: !model.isLocalTimeZone && !face.present(label,model.timeZoneId)
                    contentItem: Text {
                        text: model.city + "  ·  " + model.region
                        color: enabled ? "#fafaff" : "#81818c"; elide: Text.ElideRight
                    }
                    background: Rectangle { color: parent.hovered ? "#6932ba" : index%2?"#1b1a29":"#10101a" }
                    onClicked: face.addCity(label, model.timeZoneId)
                }
            }
        }
    }
}
