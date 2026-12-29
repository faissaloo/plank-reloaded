import QtQuick 2.15
import QtQuick.Window 2.15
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
    readonly property bool wired:info.route==="wired"
    readonly property string fallbackName:{
        var choice=(info.outputs||[]).find(function(o){return o.id===info.fallback})
        return choice && choice.kind!=="Speaker"?choice.label:"Speakers"
    }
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
    Window {
        id:settings
        title:"Violet Audio · Settings"
        color:"#343341"
        width:470;height:532;minimumWidth:420;minimumHeight:520
        property string selectedOutput:root.info.output||""
        component Picker:C.ComboBox {
            id:picker
            property string setting
            property string selected
            Layout.fillWidth:true;implicitHeight:32
            textRole:"label"
            currentIndex:(model||[]).map(function(o){return o.id}).indexOf(selected)
            displayText:currentIndex<0?"Unavailable":currentText
            enabled:!root.busy && count>0
            onActivated:root.send(setting,model[index].id)
            contentItem:TextInput {
                text:picker.displayText;verticalAlignment:Text.AlignVCenter
                leftPadding:8;rightPadding:26;color:"#95f2c8";font.family:"Hack";font.pixelSize:12
                enabled:false;readOnly:true;clip:true;autoScroll:false
            }
            indicator:Label {text:"▼";anchors.right:parent.right;anchors.rightMargin:9;anchors.verticalCenter:parent.verticalCenter}
            background:Rectangle {color:"#10101a";border.color:picker.activeFocus?"#ac92db":"#858297"}
        }
        component Heading:Label {font.bold:true;color:"#ffcd71"}
        ColumnLayout {
            anchors.fill:parent;anchors.margins:14;spacing:6
            Heading {text:"Playback output"}
            Picker {
                setting:"output";selected:settings.selectedOutput
                model:(root.info.outputs||[]).filter(function(o){return o.available})
            }
            Heading {text:"Recording input"}
            Picker {setting:"source";selected:root.info.source||"";model:root.info.sources||[]}
            Heading {text:"Paired Bluetooth headphones"}
            Picker {setting:"address";selected:root.info.address||"";model:root.info.paired||[]}
            Heading {text:"Wired headphones"}
            Picker {
                setting:"wired";selected:root.info.wired||"auto"
                model:[{id:"auto",label:"Detect headphone jacks automatically"},{id:"off",label:"Ignore wired headphones"}].concat(
                    (root.info.outputs||[]).filter(function(o){return !o.bluetooth && o.id!==root.info.fallback && o.kind!=="HDMI"}))
            }
            Heading {text:"Fallback output"}
            Picker {
                setting:"fallback";selected:root.info.fallback||""
                model:(root.info.outputs||[]).filter(function(o){return !o.bluetooth && o.kind!=="Headphones" && o.kind!=="Headset" && o.id!==root.info.wired && (o.available || o.id===root.info.fallback)})
            }
            Heading {text:"When headphones disconnect or lose power"}
            Picker {
                setting:"policy";selected:root.info.policy||"quiet"
                model:[{id:"quiet",label:"Set fallback to 0% (default)"},{id:"pause",label:"Pause media and set fallback to 0%"},{id:"system",label:"Use system volume · may play aloud"}]
            }
            C.CheckBox {
                text:"Switch back when Bluetooth reconnects"
                checked:!!root.info.autoReturn
                onToggled:root.send("return",checked?"true":"false")
                contentItem:Label {
                    leftPadding:parent.indicator.width+7
                    verticalAlignment:Text.AlignVCenter;text:parent.text
                }
            }
            Label {
                Layout.fillWidth:true;Layout.fillHeight:true;wrapMode:Text.WordWrap
                text:root.warning || "Changes apply immediately. Shared wired jacks use the system’s unplug event. Pause applies to MPRIS players."
                font.pixelSize:11;color:root.warning?"#ffadad":"#cecadd"
            }
            Key {text:"Done";onClicked:settings.close()}
        }
    }
    Plasmoid.fullRepresentation:Rectangle {
        implicitWidth:416;implicitHeight:160
        Layout.minimumWidth:384;Layout.minimumHeight:152
        color:"#343341";border.color:"#858297"
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:4
            RowLayout {
                Label {text:"V I O L E T   /   A U D I O";color:"#d5beff";font.bold:true;font.pixelSize:10}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {
                    text:root.busy?root.info.pending==="connect"?"CONNECTING":"DISCONNECTING":
                        root.info.connected?"BT  ·  LINKED":"BT  ·  OFFLINE"
                    color:root.info.connected?"#95f2c8":"#c4bed4";font.pixelSize:11
                }
                Key {
                    text:"⚙";Layout.fillWidth:false;Layout.preferredWidth:34;implicitHeight:21
                    contentItem:Label {text:"⚙";font.family:"DejaVu Sans";font.pixelSize:15;horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                    Accessible.name:"Audio settings"
                    C.ToolTip.visible:hovered;C.ToolTip.delay:460;C.ToolTip.text:Accessible.name
                    lit:settings.visible
                    onClicked:{root.send("sync");settings.show();settings.raise();settings.requestActivate()}
                }
            }
            Rectangle {
                Layout.fillWidth:true;Layout.fillHeight:true;color:"#10101a";border.color:"#777488"
                ColumnLayout {
                    anchors.fill:parent;anchors.margins:7;spacing:2
                    RowLayout {
                        Label {
                            Layout.fillWidth:true;font.bold:true;font.pixelSize:14;color:"#ffcd71"
                            text:root.phones?root.info.name:root.wired?"Wired headphones":root.info.route==="speakers"?root.fallbackName:root.info.current||"Audio"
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
                        text:root.warning || (root.busy?"Switching audio…":(root.phones||root.wired)?
                            (root.info.policy==="system"?"Fallback  ·  system volume":root.info.policy==="pause"?"Fallback  ·  pause + 0%":"Fallback  ·  0%"):root.info.route==="speakers" && !root.info.volume?
                            "Raise volume to listen on speakers":root.info.connected?"Bluetooth connected":"Select headphones to reconnect")
                        MouseArea {anchors.fill:parent;onClicked:root.send("sync")}
                    }
                }
            }
            RowLayout {
                spacing:5
                Key {text:root.wired?"Bluetooth":"Headphones";lit:root.phones;onClicked:root.send("phones")}
                Key {text:root.fallbackName;enabled:!root.busy && !!root.info.speakers;lit:root.info.route==="speakers";onClicked:root.send("speakers")}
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
