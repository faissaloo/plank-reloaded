import QtQuick 2.15
import QtQuick.Controls 2.15
import QtQuick.Layouts 1.15
import QtQuick.Dialogs 1.3 as Dialogs

ApplicationWindow {
    id: root
    title: "Violet Dock Settings"
    visible: true
    width: 620
    height: 590
    minimumWidth: 536
    minimumHeight: 545
    font.family: "Hack"
    font.pixelSize: 15
    palette.window: "#42434c"
    palette.windowText: "#ffffff"
    palette.button: "#676873"
    palette.buttonText: "#ffffff"
    palette.base: "#202127"
    palette.text: "#ffffff"
    palette.highlight: "#7532db"
    palette.highlightedText: "#ffffff"
    color: palette.window
    property var cfg: JSON.parse(initial)
    property string rgb: "#" + cfg.color.map(function(n) {
        return ("0" + n.toString(16)).slice(-2).toUpperCase()
    }).join("")
    property string preview: ""
    function change(key, value, play) {
        var next = Object.assign({},cfg)
        if (key.length === 1) {
            next.color = cfg.color.slice()
            next.color[Number(key)] = value
        } else next[key] = value
        cfg = next
        preview = play || ""
        flush.restart()
    }
    function toggle(key, name, value){
        var choices = root.cfg[key].filter(function(s){return s !== name})
        if (value) choices.push(name)
        root.change(key, choices, key)
    }
    function send() {
        flush.stop()
        editor.send(JSON.stringify({settings: cfg, preview: preview}))
        preview = ""
    }
    onClosing: if (flush.running) send()
    Timer {id: flush; interval: 32; onTriggered: root.send()}
    Timer {
        interval: 200; running: true; repeat: true
        onTriggered: if (editor.raise_requested()) {
            root.showNormal()
            root.raise()
            root.requestActivate()
        }
    }
    Shortcut {sequence: "Escape"; onActivated: root.close()}

    component Section: Label {
        font.bold: true
        color: "#e0cdff"
        Layout.fillWidth: true
        Layout.topMargin: 6
    }
    component Setting: RowLayout {
        id: row
        property string caption
        property string field
        property int low: 0
        property int high: 100
        property string unit: ""
        property int number: field.length === 1 ? root.cfg.color[Number(field)] : root.cfg[field]
        property string sample: field === "intensity" ? "launch" : ""
        Layout.fillWidth: true
        Layout.preferredHeight: 35
        spacing: 12
        Label { text: row.caption; Layout.preferredWidth: 142 }
        Slider {
            id: slider
            Accessible.name: row.caption
            Layout.fillWidth: true
            from: row.low; to: row.high
            stepSize: 1; snapMode: Slider.SnapAlways
            value: row.number
            onMoved: {
                entry.text = String(Math.round(value))
                root.change(row.field, Math.round(value), pressed ? "" : row.sample)
            }
            onPressedChanged: if (!pressed && row.sample) {
                root.preview = row.sample
                root.send()
            }
        }
        TextField {
            id: entry
            Accessible.name: row.caption + " value"
            Layout.preferredWidth: 72
            Layout.preferredHeight: 30
            horizontalAlignment: TextInput.AlignRight
            selectByMouse: true
            validator: IntValidator { bottom: row.low; top: row.high }
            text: String(row.number)
            onTextEdited: if (acceptableInput) root.change(row.field, Number(text), row.sample)
            onEditingFinished: text = String(row.number)
            onActiveFocusChanged: if (activeFocus) selectAll(); else text = String(row.number)
            color: acceptableInput ? "white" : "#ffb1ae"
            onAccepted: focus = false
        }
        Label {text: row.unit; Layout.preferredWidth: 25}
        onNumberChanged: if (entry && !entry.activeFocus) entry.text = String(number)
    }
    component Flag: CheckBox {
        property string field
        checked: root.cfg[field]
        onToggled: root.change(field,checked)
    }
    Dialogs.ColorDialog {
        id: picker
        title: "Shelf colour"
        showAlphaChannel: false
        onAccepted: root.change("color", [Math.round(color.r*255), Math.round(color.g*255), Math.round(color.b*255)])
    }
    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 18
        spacing: 10
        TabBar {
            id: tabs
            Layout.fillWidth: true
            TabButton { text: "Shelf" }
            TabButton { text: "Motion" }
        }
        StackLayout {
            currentIndex: tabs.currentIndex
            Layout.fillWidth: true
            Layout.fillHeight: true
            ColumnLayout {
                spacing: 5
                Section { text: "Dimensions" }
                Setting { caption: "Icon size"; field: "size"; low: 32; high: 120; unit: "px" }
                Setting { caption: "Magnification"; field: "zoom"; high: 80; unit: "%" }
                Setting { caption: "Thickness"; field: "thickness"; low: 3; high: 30; unit: "px" }
                Setting { caption: "Reflection"; field: "reflection"; unit: "%" }
                Section { text: "Shelf colour" }
                RowLayout {
                    spacing: 12
                    Label { text: "Hex colour"; Layout.preferredWidth: 142 }
                    Rectangle {
                        color: root.rgb; border.color: "#acacbb"; border.width: 1
                        Layout.preferredWidth: 56; Layout.preferredHeight: 30
                        MouseArea { anchors.fill:parent;cursorShape:Qt.PointingHandCursor;onClicked: choose.clicked() }
                    }
                    TextField {
                        id: hexbox
                        Accessible.name: "Hex colour"
                        Layout.preferredWidth: 120
                        selectByMouse: true
                        text: root.rgb
                        validator: RegExpValidator { regExp: /#?[0-9a-fA-F]{6}/ }
                        onTextEdited: if (acceptableInput) {
                            var n = parseInt(text.replace("#",""),16)
                            root.change("color", [n>>16,(n>>8)&255,n&255])
                        }
                        onEditingFinished: text = root.rgb
                        onActiveFocusChanged: if (activeFocus) selectAll(); else text = root.rgb
                        color: acceptableInput ? "white" : "#ffb1ae"
                        onAccepted: focus = false
                        Connections {
                            target: root
                            function onRgbChanged(){ if(!hexbox.activeFocus) hexbox.text = root.rgb }
                        }
                    }
                    Button {
                        id: choose
                        text: "Choose…";Layout.fillWidth: true
                        onClicked: { picker.color = root.rgb; picker.open() }
                    }
                    Item {Layout.preferredWidth:25}
                }
                Setting { caption: "Red"; field:"0";high:255 }
                Setting { caption: "Green"; field:"1";high:255 }
                Setting { caption: "Blue"; field:"2";high:255 }
                RowLayout {
                    Flag {text:"Automatically hide";field:"hide"}
                    Item {Layout.fillWidth:true}
                    Flag {text:"Show running apps";field:"running"}
                }
                Flag { text:"Minimize into dock"; field:"minimize_to_dock" }
                Item { Layout.fillHeight:true }
            }
            ColumnLayout {
                spacing: 10
                RowLayout {
                    Section { text: "Application launch" }
                    Flag { text: "Randomize"; field: "random_launch" }
                }
                GridLayout {
                    columns: 3; columnSpacing: 15; rowSpacing: 2
                    Layout.fillWidth: true
                    Repeater {
                        model: ["Bounce","Backflip","Spin","Jelly","Tumble"]
                        CheckBox {
                            text: modelData; Layout.fillWidth:true
                            checked: root.cfg.launch.indexOf(modelData) !== -1
                            onToggled: root.toggle("launch",modelData,checked)
                        }
                    }
                    Button {text:"Preview";onClicked:{root.preview="launch";root.send()} }
                }
                Setting { caption:"Intensity";field:"intensity";unit:"%" }
                Label {
                    text:"Randomize picks one or more checked effects each time. Only Bounce lifts an icon off the shelf."
                    Layout.fillWidth:true;wrapMode:Text.WordWrap;color:"#d1d1dc";font.pixelSize:14
                }
                RowLayout {
                    Section { text: "Pin removal" }
                    Flag { text: "Randomize"; field: "random_removal" }
                }
                GridLayout {
                    columns:3; columnSpacing:15; rowSpacing:2
                    Layout.fillWidth:true
                    Repeater {
                        model:["Puff","Disintegrate","Explosion","Glitch","Fire"]
                        CheckBox {
                            text:modelData; Layout.fillWidth:true
                            checked:root.cfg.removal.indexOf(modelData) !== -1
                            onToggled:root.toggle("removal",modelData,checked)
                        }
                    }
                    Button {text:"Preview";onClicked:{root.preview="removal";root.send()} }
                }
                Flag {text:"Animate icons and transitions";field:"motion"}
                Item { Layout.fillHeight:true }
            }
        }
        Rectangle {Layout.fillWidth:true; height:1; color:"#252630"}
        RowLayout {
            Button {
                text:"Restore defaults"
                onClicked:{
                    root.cfg=JSON.parse(defaults)
                    root.send()
                }
            }
            Item {Layout.fillWidth:true}
            Label {text:"Changes save automatically";color:"#d1d1dc";font.pixelSize:13}
            Button {text:"Close";highlighted:true;onClicked:root.close()}
        }
    }
}
