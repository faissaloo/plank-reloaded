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
        Layout.minimumHeight: 220
        Layout.preferredWidth: 370
        Layout.preferredHeight: 534
        width: 370
        height: 534
        color: "#0c0c11"
        border.color: "#42434c"
        property bool editing: false
        property bool adding: false
        property bool custom: Directory.places.length === 0
        function addCity(name,zone) {
            root.save(root.cities.concat([[name,zone]]))
            adding = false
            citiesList.positionViewAtEnd()
        }
        function present(name,zone) {
            return root.cities.some(function(c){return c[0].toLowerCase()===name.toLowerCase() && c[1]===zone})
        }
        component Field: Controls.TextField {
            Layout.fillWidth: true
            color: "#fafaff"
            placeholderTextColor: "#aaaab4"
            background: Rectangle { color: "#202127"; border.color: parent.activeFocus ? "#9456ef" : "#50515b" }
        }
        readonly property real pad: Math.max(12, width * .045)
        component Action: Controls.Button {
            implicitHeight: 30
            implicitWidth: Math.max(30, contentItem.implicitWidth + 18)
            contentItem: Text {
                text: parent.text
                color: parent.enabled ? "white" : "#85858d"
                font.family: "Noto Sans"
                font.pixelSize: 15
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                color: parent.down ? "#7532db" : parent.hovered ? "#42434c" : "#24252d"
                border.color: "#50515b"
            }
        }
        RowLayout {
            id: header
            anchors { left: parent.left; right: parent.right; top: parent.top; margins: face.pad }
            spacing: 8
            Text {
                Layout.fillWidth: true
                text: face.adding ? "Add city" : face.editing ? "Edit cities" : "World Clock"
                font.family: "Noto Sans"; font.bold: true; font.pixelSize: 25
                color: "white"
            }
            Action {
                text: "Reset"
                visible: face.editing && !face.adding
                onClicked: root.save(root.initial)
            }
            Action {
                text: face.adding ? "Cancel" : face.editing ? "Done" : "Edit"
                onClicked: if (face.adding) face.adding = false; else face.editing = !face.editing
            }
            Action {
                text: "+"; Accessible.name: "Add city"
                visible: !face.adding
                onClicked: {
                    face.adding = true
                    face.custom = !Directory.places.length
                    search.clear()
                    nickname.clear()
                    search.forceActiveFocus()
                }
            }
        }
        ListView {
            id: citiesList
            visible: !face.adding
            anchors { top: header.bottom; left: parent.left; right: parent.right; bottom: parent.bottom; margins: face.pad }
            clip: true
            model: root.cities
            Controls.ScrollBar.vertical: Controls.ScrollBar {}
            delegate: Item {
                width: citiesList.width
                height: Math.max(54,Math.min(96, citiesList.height / citiesList.count))
                readonly property var reading: Clock.clock(root.now,root.offset(modelData[1]),root.offset("Europe/London"))
                Rectangle { width: parent.width; height: 1; color: "#34343c" }
                Column {
                    anchors { left: parent.left; right: rightPart.left; rightMargin: 8; verticalCenter: parent.verticalCenter }
                    Text { text: reading[1]; color: "#aaaab4"; font.family: "Noto Sans"; font.pixelSize: 12 }
                    Text {
                        text: modelData[0]; color: "#fafaff"
                        font.family: "Noto Sans"; font.pixelSize: Math.min(23,parent.parent.height*.34)
                        width: parent.width; elide: Text.ElideRight
                    }
                }
                Row {
                    id: rightPart
                    anchors { right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 5
                    Text {
                        visible: !face.editing
                        text: reading[0]; color: "#fafaff"
                        font.family: "Noto Sans"; font.weight: Font.Light
                        font.pixelSize: Math.min(citiesList.width*.14,parent.parent.height*.71)
                    }
                    Repeater {
                        model: face.editing ? ["↑","↓","−"] : []
                        Action {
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
                Action {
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
                    background: Rectangle { color: parent.hovered ? "#7532db" : "transparent" }
                    onClicked: face.addCity(modelData[0],modelData[1])
                }
                Text {
                    visible: places.count === 0
                    text: "No match. Use Custom to pick a time zone."
                    color: "#aaaab4"; width: parent.width; wrapMode: Text.WordWrap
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
                    background: Rectangle { color: parent.hovered ? "#7532db" : "transparent" }
                    onClicked: face.addCity(label, model.timeZoneId)
                }
            }
        }
    }
}
