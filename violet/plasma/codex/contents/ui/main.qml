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
    property int active:0
    property int limit:50
    property bool more:false
    property string notice:""
    function refresh() {reader.poll(prefs.includeInactive?limit:0)}
    function update(result) {
        if(result && result.launch!==undefined) {
            notice=result.launch
            dismiss.restart()
            return
        }
        active=result?result.active:0
        more=!!(result && result.more)
        var rows=result?result.rows:null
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
    Timer {id:dismiss;interval:4000;onTriggered:root.notice=""}
    Timer {running:true;repeat:true;triggeredOnStart:true;interval:1000*Math.max(1,prefs.seconds);onTriggered:root.refresh()}
    Plasmoid.fullRepresentation:Rectangle {
        implicitWidth:416;implicitHeight:176
        Layout.minimumWidth:320;Layout.minimumHeight:112
        color:"#343341";border.color:"#858297"
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:5
            RowLayout {
                Label {text:"V I O L E T   /   C O D E X";font.bold:true;font.pixelSize:10;color:lilac}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {text:root.active+" ACTIVE";color:mint;font.bold:true}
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
                    id:list
                    footer:Key {
                        width:list.width;visible:root.more;height:visible?30:0;text:"Show more threads"
                        onClicked:{root.limit+=50;root.refresh()}
                    }
                    anchors.fill:parent;anchors.margins:2;clip:true;model:threads
                    boundsBehavior:Flickable.StopAtBounds
                    C.ScrollBar.vertical:C.ScrollBar {id:scroll}
                    delegate:Rectangle {
                        id:entry
                        color:hit.pressed?"#543481":hit.containsMouse||activeFocus?"#302646":"transparent"
                        activeFocusOnTab:true
                        Accessible.role:Accessible.Button
                        Accessible.name:(prefs.names?model.name:model.short)+" "+model.status
                        function open(thread) {reader.resume(thread,prefs.resumeCommand)}
                        Accessible.onPressAction:open(model.threadId)
                        Keys.onReturnPressed:open(model.threadId)
                        Keys.onSpacePressed:open(model.threadId)
                        MouseArea {
                            id:hit;anchors.fill:parent;hoverEnabled:true;cursorShape:Qt.PointingHandCursor
                            property string pressedThread
                            onPressed:pressedThread=model.threadId
                            onClicked:entry.open(pressedThread)
                        }
                        readonly property bool running:model.status==="Active"
                        readonly property color accent:running?(recent?mint:gold):lilac
                        width:ListView.view.width;height:44
                        readonly property bool recent:model.quiet<180
                        Rectangle {x:4;y:7;width:3;height:30;color:entry.accent}
                        ColumnLayout {
                            anchors.fill:parent;anchors.leftMargin:14;anchors.rightMargin:8+(scroll.size<1?scroll.width:0);spacing:0
                            RowLayout {
                                Label {Layout.fillWidth:true;font.bold:true;font.pixelSize:13
                                    text:prefs.names?model.name:"Thread "+model.short}
                                Label {text:root.duration(model.elapsed)+(entry.running?"":" ago");color:entry.accent}
                            }
                            RowLayout {
                                Label {Layout.fillWidth:true;color:"#b4aeca";font.pixelSize:11
                                    text:(prefs.names&&model.project!==model.name?model.project+"  ·  ":"")+"#"+model.short}
                                Label {font.pixelSize:11;color:entry.accent
                                    text:!entry.running?model.status:recent?"In progress":"Quiet for "+root.duration(model.quiet)}
                            }
                        }
                        Rectangle {anchors.bottom:parent.bottom;width:parent.width;height:1;color:"#343341"}
                    }
                }
            }
        }
        Rectangle {
            anchors.centerIn:parent;visible:root.notice!=="";color:"#343341";border.color:gold
            width:alertLabel.width+24;height:34
            Label {id:alertLabel;anchors.centerIn:parent;text:root.notice;color:gold}
        }
        Window {
            id:settings;title:"Violet Codex · Settings";color:"#343341";flags:Qt.Dialog
            width:400;height:304;minimumWidth:360;minimumHeight:300
            onVisibleChanged:if(visible) command.text=prefs.resumeCommand
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;spacing:10
                Label {text:"Codex command";color:lilac;font.bold:true}
                RowLayout {
                    C.TextField {
                        id:command;Layout.fillWidth:true;selectByMouse:true;color:mint
                        font.family:"Hack";font.pixelSize:12;Accessible.name:"Codex command"
                        background:Rectangle {color:"#10101a";border.color:command.activeFocus?lilac:"#858297"}
                        onAccepted:if(save.enabled) save.clicked()
                    }
                    Key {id:save;Layout.fillWidth:false;Layout.preferredWidth:62;text:"Save"
                        enabled:command.text.trim()!=="" && command.text.trim()!==prefs.resumeCommand
                        opacity:enabled?1:0.55
                        onClicked:prefs.resumeCommand=command.text.trim()}
                }
                Label {text:"The thread ID is appended automatically.";color:lilac}
                Key {text:"Show idle and closed threads   "+(prefs.includeInactive?"ON":"OFF")
                    lit:prefs.includeInactive
                    onClicked:{
                        prefs.includeInactive=!prefs.includeInactive
                        root.limit=50
                        list.positionViewAtBeginning()
                        root.refresh()
                    }}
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
