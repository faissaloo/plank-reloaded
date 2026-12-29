import QtQuick 2.15
import QtQuick.Window 2.15
import QtQuick.Controls 2.15 as C
import QtQuick.Layouts 1.15
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "CodexBridge" 1.0 as Native

Item {
    id: root
    Plasmoid.backgroundHints: Core.Types.NoBackground
    Plasmoid.preferredRepresentation: Plasmoid.fullRepresentation
    readonly property color mint:"#95f2c8"
    readonly property color gold:"#ffcd71"
    readonly property color lilac:"#c1a3ff"

    readonly property var prefs:Plasmoid.configuration
    component Label:Text {
        font.family:"Hack";font.pixelSize:12;color:"#efecff"
        elide:Text.ElideRight;textFormat:Text.PlainText
    }
    component Key:C.Button {
        id:key
        property bool lit:false
        Layout.fillWidth:true;implicitHeight:25
        contentItem:Label {
            text:key.text;font.bold:true;font.pixelSize:key.text==="⚙"?15:11
            horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter
            color:key.lit?"#ffe3a7":"#f4f2fd"
        }
        background:Rectangle {
            color:key.down?"#221e2d":key.lit?"#6932ba":key.hovered?"#605c72":"#474754"
            border.color:"#151424"
            Rectangle {x:1;y:1;width:parent.width-2;height:1;color:key.down?"#191822":"#aca9bd"}
            Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
        }
    }
    property string message:"Checking local sessions…"
    ListModel { id:threads }
    function update(rows) {
        message=rows?"No active turns":"Local Codex status unavailable"
        rows=rows||[]
        for(var i=0;i<rows.length;i++) threads.set(i,rows[i])
        if(threads.count>rows.length) threads.remove(rows.length,threads.count-rows.length)
    }
    function duration(n) {
        function pad(i) {return (i<10?"0":"")+i}
        return (n>=3600?Math.floor(n/3600)+":":"")+pad(Math.floor(n/60)%60)+":"+pad(n%60)
    }
    Native.Reader {
        id:reader
        onSample:root.update(JSON.parse(data))
        onFailed:root.update(null)
    }
    Timer {running:true;repeat:true;triggeredOnStart:true;interval:1000*Math.max(1,prefs.seconds);onTriggered:reader.poll()}
    Plasmoid.fullRepresentation:Rectangle {
        implicitWidth:416;implicitHeight:176
        Layout.minimumWidth:320;Layout.minimumHeight:112
        color:"#343341";border.color:"#858297"
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:5
            RowLayout {
                Label {text:"V I O L E T   /   C O D E X";font.bold:true;font.pixelSize:10;color:lilac}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {text:threads.count+" OPEN";color:mint;font.bold:true}
                Key {
                    text:"⚙";implicitHeight:21;Layout.fillWidth:false;Layout.preferredWidth:34
                    Accessible.name:"Codex settings";lit:settings.visible
                    onClicked:{settings.show();settings.raise();settings.requestActivate()}
                }
            }
            Rectangle {
                Layout.fillWidth:true;Layout.fillHeight:true;color:"#10101a";border.color:"#757185"
                Label {anchors.centerIn:parent;visible:!threads.count;text:root.message;color:lilac}
                ListView {
                    anchors.fill:parent;anchors.margins:2;clip:true;model:threads
                    boundsBehavior:Flickable.StopAtBounds
                    C.ScrollBar.vertical:C.ScrollBar {id:scroll}
                    delegate:Item {
                        width:ListView.view.width;height:44
                        readonly property bool recent:model.quiet<180
                        Rectangle {x:4;y:7;width:3;height:30;color:recent?mint:gold}
                        ColumnLayout {
                            anchors.fill:parent;anchors.leftMargin:14;anchors.rightMargin:8+(scroll.size<1?scroll.width:0);spacing:0
                            RowLayout {
                                Label {Layout.fillWidth:true;font.bold:true;font.pixelSize:13
                                    text:prefs.names?model.name:"Thread "+model.short}
                                Label {text:root.duration(model.elapsed);color:recent?mint:gold}
                            }
                            RowLayout {
                                Label {Layout.fillWidth:true;color:"#b4aeca";font.pixelSize:11
                                    text:(prefs.names&&model.project!==model.name?model.project+"  ·  ":"")+"#"+model.short}
                                Label {font.pixelSize:11;color:recent?mint:gold
                                    text:recent?"In progress":"Quiet for "+root.duration(model.quiet)}
                            }
                        }
                        Rectangle {anchors.bottom:parent.bottom;width:parent.width;height:1;color:"#343341"}
                    }
                }
            }
        }
        Window {
            id:settings;title:"Violet Codex · Settings";color:"#343341";flags:Qt.Dialog
            width:360;height:150;minimumWidth:340;minimumHeight:150
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;spacing:10
                Key {text:"Thread and project names   "+(prefs.names?"ON":"OFF");lit:prefs.names
                    onClicked:prefs.names=!prefs.names}
                RowLayout {
                    Label {text:"Refresh"}
                    Repeater {model:[1,2,5,10]
                        Key {text:modelData+" s";lit:prefs.seconds===modelData;onClicked:prefs.seconds=modelData}
                    }
                }
                Label {Layout.fillWidth:true;wrapMode:Text.WordWrap;color:lilac
                    text:"Times show turn duration. Amber means no recorded activity for three minutes."}
            }
        }
    }
}
