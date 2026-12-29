import QtQuick 2.15
import QtQuick.Window 2.15
import QtQuick.Controls 2.15 as C
import QtQuick.Layouts 1.15
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "MonitorBridge" 1.0 as Native

Item {
    id: root
    Plasmoid.backgroundHints: Core.Types.NoBackground
    Plasmoid.preferredRepresentation: Plasmoid.fullRepresentation
    readonly property color mint:"#95f2c8"
    readonly property color gold:"#ffcd71"
    readonly property color lilac:"#c1a3ff"
    readonly property color blue:"#81ceff"
    readonly property var prefs:Plasmoid.configuration
    property var s:({})
    property string warning:""
    function pct(n) { return n==null?"—":n+"%" }
    function quantity(n,rate) {
        if (n==null) return "—"
        var bits=rate && prefs.bits, base=bits?1000:1024
        var units=bits?["b","kb","Mb","Gb","Tb"]:["B","KiB","MiB","GiB","TiB"]
        if (bits) n*=8
        var i=0
        while (n>=base && i<4) {n/=base;i++}
        return n.toFixed(i && n<100?1:0)+" "+units[i]+(rate?"/s":"")
    }
    component Label:Text {
        font.family:"Hack";font.pixelSize:12;color:"#efecff"
        elide:Text.ElideRight;textFormat:Text.PlainText
    }
    component Key:C.Button {
        id:key
        property bool lit:false
        Layout.fillWidth:true;implicitHeight:25
        contentItem:Label {
            text:key.text;font.bold:true;font.pixelSize:11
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
    component Panel:Rectangle {
        Layout.fillWidth:true;color:"#10101a";border.color:"#757185"
    }
    Plasmoid.fullRepresentation:Rectangle {
        id:deck
        implicitWidth:416;implicitHeight:480
        Layout.minimumWidth:390;Layout.minimumHeight:452
        color:"#343341";border.color:"#858297"
        function poll() { reader.poll(prefs.adapter,prefs.latency,prefs.detail) }
        Native.Reader {
            id:reader
            onFailed:root.warning="Monitor unavailable"
            onSample:{
                var next=JSON.parse(data)
                if (!next.total) { root.warning="Sensors unavailable";return }
                if (next.name!==s.name) traffic.clear()
                root.s=next
                root.warning=""
                systemGraph.append([s.cpu,100*s.used/s.total,s.gpuLoad])
                traffic.append([s.down,s.up])
            }
        }
        Timer {
            interval:Math.max(1,prefs.seconds)*1000;running:true;repeat:true;triggeredOnStart:true
            onTriggered:deck.poll()
        }
        Window {
            id:settings
            title:"Violet Monitor · Settings";color:"#343341"
            width:396;height:300;minimumWidth:380;minimumHeight:300
            flags:Qt.Dialog | Qt.WindowTitleHint | Qt.WindowCloseButtonHint
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;spacing:8
                Label {text:"NETWORK INTERFACE";color:gold;font.bold:true}
                C.ComboBox {
                    id:picker
                    Layout.fillWidth:true;implicitHeight:32
                    contentItem:TextInput {
                        enabled:false;readOnly:true;clip:true;autoScroll:false;font.family:"Hack";font.pixelSize:12
                        text:picker.displayText;verticalAlignment:Text.AlignVCenter
                        leftPadding:8;rightPadding:26;color:mint
                    }
                    indicator:Label {text:"▼";anchors.right:parent.right;anchors.rightMargin:9;anchors.verticalCenter:parent.verticalCenter}
                    background:Rectangle {color:"#10101a";border.color:picker.activeFocus?"#ac92db":"#858297"}
                    property var choices:[""].concat(s.options||[]).concat(prefs.adapter && (s.options||[]).indexOf(prefs.adapter)<0?[prefs.adapter]:[])
                    model:choices.map(function(x){return x||"Automatic · default route"})
                    currentIndex:choices.indexOf(prefs.adapter)
                    onActivated:{prefs.adapter=choices[index];deck.poll()}
                }
                RowLayout {
                    Label {text:"Update every";Layout.preferredWidth:116}
                    Repeater {
                        model:[1,2,5]
                        Key {
                            text:modelData+" s";lit:prefs.seconds===modelData
                            onClicked:{prefs.seconds=modelData;systemGraph.clear();traffic.clear();deck.poll()}
                        }
                    }
                }
                RowLayout {
                    Label {text:"Transfer rate";Layout.preferredWidth:116}
                    Key {text:"Bytes/s";lit:!prefs.bits;onClicked:prefs.bits=false}
                    Key {text:"Bits/s";lit:prefs.bits;onClicked:prefs.bits=true}
                }
                Key {
                    text:"Gateway ping   "+(prefs.latency?"ON":"OFF");lit:prefs.latency
                    onClicked:{prefs.latency=!prefs.latency;deck.poll()}
                }
                Label {
                    Layout.fillWidth:true;wrapMode:Text.WordWrap;color:"#d2c9e7"
                    text:"When enabled, sends one ping to the selected IPv4 gateway every 5–6 seconds. History holds 60 samples."
                }
                Item {Layout.fillHeight:true}
                Key {text:"Done";onClicked:settings.close()}
            }
        }
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:5
            RowLayout {
                spacing:7
                Label {text:"V I O L E T   /   M O N I T O R";font.bold:true;font.pixelSize:10;color:"#d5beff"}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {
                    text:warning||(s.online?"LINKED":"OFFLINE");color:s.online&&!warning?mint:gold;font.pixelSize:11
                }
                Key {
                    text:"⚙";Layout.fillWidth:false;Layout.preferredWidth:34;implicitHeight:21
                    contentItem:Label {text:"⚙";font.family:"DejaVu Sans";font.pixelSize:15;horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                    Accessible.name:"Monitor settings";lit:settings.visible
                    C.ToolTip.visible:hovered;C.ToolTip.delay:460;C.ToolTip.text:Accessible.name
                    onClicked:{settings.show();settings.raise();settings.requestActivate()}
                }
            }
            Panel {
                Layout.fillHeight:true;Layout.preferredHeight:168
                ColumnLayout {
                    anchors.fill:parent;anchors.margins:8;spacing:5
                    RowLayout {
                        Repeater {
                            model:["CPU","RAM",s.gpu||"GPU"]
                            RowLayout {
                                Layout.fillWidth:true;Layout.preferredWidth:120;spacing:6
                                Label {text:modelData;color:systemGraph.inks[index];font.pixelSize:11}
                                Label {
                                    text:pct([s.cpu,s.total?Math.round(100*s.used/s.total):null,s.gpuLoad][index])
                                    font.pixelSize:19;font.bold:true;color:systemGraph.inks[index]
                                }
                            }
                        }
                    }
                    Trace {id:systemGraph;inks:[mint,lilac,gold];Layout.fillWidth:true;Layout.fillHeight:true}
                    Row {
                        Layout.fillWidth:true;height:9;spacing:2
                        Repeater {
                            model:s.cores||[]
                            Rectangle {
                                width:Math.max(1,(parent.width+2)/Math.max(1,(s.cores||[]).length)-2)
                                height:9;color:"#29343d"
                                Rectangle {height:9;width:parent.width*(modelData||0)/100;color:mint}
                                MouseArea {
                                    anchors.fill:parent;hoverEnabled:true
                                    C.ToolTip.visible:containsMouse;C.ToolTip.text:"CPU "+index+"   "+pct(modelData)
                                }
                            }
                        }
                    }
                    RowLayout {
                        Label {text:"CPU "+(s.temp==null?"—":s.temp+" °C");color:mint}
                        Label {Layout.fillWidth:true;horizontalAlignment:Text.AlignHCenter;text:"FAN "+((s.fans||[]).join(" / ")||"—")+" RPM";font.pixelSize:11}
                        Label {text:s.mhz==null?"":s.mhz?"GPU "+s.mhz+" MHz":"GPU idle";color:gold}
                    }
                    RowLayout {
                        Label {text:"RAM "+quantity(s.used)+" / "+quantity(s.total);color:lilac;Layout.fillWidth:true}
                        Label {text:"SWAP "+quantity(s.swap);color:"#c8bce1"}
                    }
                }
            }
            Panel {
                Layout.fillHeight:true;Layout.preferredHeight:126
                ColumnLayout {
                    anchors.fill:parent;anchors.margins:8;spacing:4
                    RowLayout {
                        Label {text:"↓ "+quantity(s.down,true);color:blue;font.pixelSize:16;font.bold:true;Layout.fillWidth:true}
                        Label {text:"↑ "+quantity(s.up,true);color:gold;font.pixelSize:16;font.bold:true}
                    }
                    Trace {id:traffic;inks:[blue,gold];ceiling:0;Layout.fillWidth:true;Layout.fillHeight:true}
                    RowLayout {
                        Label {text:s.name||"No network";Layout.fillWidth:true;color:blue}
                        Label {text:s.signal==null?"":"Wi-Fi "+s.signal+" dBm";font.pixelSize:11}
                        Label {text:s.vpnActive?"VPN ON":(s.vpn||[]).length?"TUNNEL "+s.vpn[0]:"";color:lilac;Layout.maximumWidth:128}
                        Label {visible:prefs.latency;text:s.rtt==null?"— ms":s.rtt.toFixed(1)+" ms";color:gold}
                    }
                }
            }
            RowLayout {
                spacing:3
                Repeater {
                    model:["TOP CPU","TOP RAM","NETWORK"]
                    Key {text:modelData;lit:prefs.detail===index;onClicked:{prefs.detail=index;deck.poll()}}
                }
                Key {text:"TASKS ↗";onClicked:reader.openProcesses();Accessible.name:"Open Plasma System Monitor"}
            }
            Panel {
                Layout.preferredHeight:110
                ColumnLayout {
                    visible:prefs.detail!==2;anchors.fill:parent;anchors.margins:8;spacing:3
                    RowLayout {
                        Label {text:"PROCESS";color:lilac;Layout.fillWidth:true}
                        Label {text:"PID";color:lilac;Layout.preferredWidth:68;horizontalAlignment:Text.AlignRight}
                        Label {text:"CPU";color:mint;Layout.preferredWidth:60;horizontalAlignment:Text.AlignRight}
                        Label {text:"RSS";color:lilac;Layout.preferredWidth:87;horizontalAlignment:Text.AlignRight}
                    }
                    Repeater {
                        model:s.jobs||[]
                        RowLayout {
                            Label {text:modelData.name;Layout.fillWidth:true;Layout.minimumWidth:0}
                            Label {text:modelData.pid;Layout.preferredWidth:68;horizontalAlignment:Text.AlignRight;color:"#c0b7da"}
                            Label {text:pct(modelData.cpu);color:mint;Layout.preferredWidth:60;horizontalAlignment:Text.AlignRight}
                            Label {text:quantity(modelData.rss);color:lilac;Layout.preferredWidth:87;horizontalAlignment:Text.AlignRight}
                        }
                    }
                }
                ColumnLayout {
                    visible:prefs.detail===2;anchors.fill:parent;anchors.margins:8
                    RowLayout {
                        Label {text:"RX  "+quantity(s.downloaded);color:blue;Layout.fillWidth:true}
                        Label {text:"TX  "+quantity(s.uploaded);color:gold}
                    }
                    Label {text:"Gateway   "+(s.gateway||"—");Layout.fillWidth:true}
                    Label {text:"VPN       "+(s.vpnActive?"Active":s.vpnActive===false?"None in NetworkManager":"Unknown")+((s.vpn||[]).length?"  ·  "+s.vpn.join(", "):"");Layout.fillWidth:true}
                    Label {text:"Known IPs "+((s.peers||[]).join(", ")||"—");Layout.fillWidth:true}
                }
            }
        }
    }
}
