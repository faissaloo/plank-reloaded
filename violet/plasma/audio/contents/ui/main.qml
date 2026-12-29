import QtQuick 2.15
import QtQml 2.15 as Q
import QtQuick.Layouts 1.15
import QtQuick.Controls 2.15 as C
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "AudioBridge" 1.0 as Native

Item {
    id:root
    Plasmoid.backgroundHints:Core.Types.NoBackground
    Plasmoid.preferredRepresentation:Plasmoid.fullRepresentation
    property var info:({pending:"",volume:0})
    property string warning:""
    readonly property bool phones:info.route==="phones"
    readonly property bool busy:!!info.pending
    function send(action, value) {client.send(action, value || "")}
    Native.Audio {
        id:client
        onUpdate:{
            root.info=JSON.parse(json)
            root.warning=root.info.error || ""
        }
        onError:root.warning=message
        Component.onCompleted:root.send("sync")
    }
    component Label:Text {
        font.family:"Hack";font.pixelSize:12;color:"#efecff"
        elide:Text.ElideRight;textFormat:Text.PlainText
    }
    component Key:C.Button {
        id:key
        property bool lit:false
        enabled:!root.busy
        Layout.fillWidth:true;Layout.preferredWidth:90;implicitHeight:29
        contentItem:Label {
            text:key.text;font.bold:true;font.pixelSize:11
            verticalAlignment:Text.AlignVCenter;horizontalAlignment:Text.AlignHCenter
            color:!key.enabled?"#96909f":key.lit?"#ffe3a7":"#f4f2fd"
        }
        background:Rectangle {
            color:key.down?"#221e2d":key.lit?"#6932ba":key.hovered?"#605c72":"#474754"
            border.color:"#151424"
            Rectangle {x:1;y:1;width:parent.width-2;height:1;color:key.down?"#191822":"#aca9bd"}
            Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
        }
    }
    Plasmoid.fullRepresentation:Rectangle {
        implicitWidth:416;implicitHeight:160
        Layout.minimumWidth:384;Layout.minimumHeight:152
        color:"#343341";border.color:"#858297"
        ColumnLayout {
            anchors.fill:parent;anchors.margins:9;spacing:5
            RowLayout {
                Label {text:"V I O L E T   /   A U D I O";color:"#d5beff";font.bold:true;font.pixelSize:10}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {
                    text:root.busy?root.info.pending==="connect"?"CONNECTING":"DISCONNECTING":
                        root.info.connected?"BT  ·  LINKED":"BT  ·  OFFLINE"
                    color:root.info.connected?"#95f2c8":"#c4bed4";font.pixelSize:11
                }
            }
            Rectangle {
                Layout.fillWidth:true;Layout.fillHeight:true;color:"#10101a";border.color:"#777488"
                ColumnLayout {
                    anchors.fill:parent;anchors.margins:7;spacing:2
                    RowLayout {
                        Label {
                            Layout.fillWidth:true;font.bold:true;font.pixelSize:14;color:"#ffcd71"
                            text:root.phones?root.info.name:root.info.route==="speakers"?"Built-in speakers":root.info.current||"Audio"
                        }
                        Label {
                            text:root.phones?(root.info.codec||"").toUpperCase():root.info.connected?root.info.name:""
                            font.pixelSize:11;color:"#c2b0ee"
                        }
                        Label {
                            visible:!!root.info.connected && root.info.battery!=null
                            text:"BAT "+root.info.battery+"%";color:"#95f2c8";font.pixelSize:11
                        }
                    }
                    Label {
                        Layout.fillWidth:true;font.pixelSize:11;color:root.warning?"#ffa29e":"#ccc4dc"
                        text:root.warning || (root.busy?"Switching audio…":root.phones && root.info.speakers?
                            "Speaker fallback  ·  0%":root.info.route==="speakers" && !root.info.volume?
                            "Raise volume to listen on speakers":root.info.connected?"Bluetooth connected":"Select headphones to reconnect")
                        MouseArea {anchors.fill:parent;onClicked:root.send("sync")}
                    }
                }
            }
            RowLayout {
                spacing:5
                Key {text:"Headphones";lit:root.phones;onClicked:root.send("phones")}
                Key {text:"Speakers";enabled:!root.busy && !!root.info.speakers;lit:root.info.route==="speakers";onClicked:root.send("speakers")}
                Key {
                    text:root.info.connected?"Disconnect":"Connect"
                    onClicked:root.send(root.info.connected?"disconnect":"phones")
                }
            }
            RowLayout {
                Key {
                    text:root.info.muted?"Unmute":"Mute";lit:!!root.info.muted
                    Layout.fillWidth:false;Layout.preferredWidth:70;implicitHeight:24
                    onClicked:root.send("mute",root.info.sink+"|")
                }
                C.Slider {
                    id:level
                    property string target:""
                    Layout.fillWidth:true;from:0;to:100;stepSize:1;padding:0;implicitHeight:22
                    enabled:!root.busy && !!root.info.sink
                    Accessible.name:"Output volume"
                    Q.Binding {target:level;property:"value";value:root.info.volume||0;when:!level.pressed;restoreMode:Q.Binding.RestoreNone}
                    onPressedChanged:{
                        if(pressed)target=root.info.sink
                        else root.send("volume",target+"|"+Math.round(value))
                    }
                    onMoved:if(!pressed)root.send("volume",root.info.sink+"|"+Math.round(value))
                    background:Rectangle {
                        y:(level.height-height)/2;height:8;width:level.width;color:"#10101a";border.color:"#797489"
                        Rectangle {x:1;y:2;height:4;width:level.position*(parent.width-2);color:root.info.muted?"#817891":"#95f2c8"}
                    }
                    handle:Rectangle {
                        x:level.visualPosition*(level.width-width);y:(level.height-height)/2
                        width:13;height:18;color:"#ccc8d9";border.color:"#211c31"
                        Rectangle {anchors.centerIn:parent;width:3;height:10;color:"#655577"}
                    }
                }
                Label {Layout.preferredWidth:39;horizontalAlignment:Text.AlignRight;text:Math.round(level.value)+"%"}
            }
        }
    }
}
