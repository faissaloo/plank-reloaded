import QtQuick 2.15
import QtQuick.Window 2.15
import QtQml 2.15 as Q
import QtQuick.Layouts 1.15
import QtQuick.Controls 2.15 as C
import QtQuick.Dialogs 1.3 as D
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "search.js" as Search
import "Bridge" 1.0 as Native

Item {
    id: root
    Plasmoid.backgroundHints: Core.Types.NoBackground
    Plasmoid.preferredRepresentation: Plasmoid.fullRepresentation
    property var library: []
    property var state: ({queue:[], gains:[], presets:[], status:"Stopped", volume:0, balance:0, a:-1, b:-1})
    property var bands: []
    property int position: 0
    property string warning: ""
    readonly property var track: library[state.index] || {}
    readonly property bool playing: state.status==="Playing"
    readonly property color amber: "#ffcd71"
    readonly property color ink: "#10101a"
    readonly property color lcd: "#95f2c8"
    function send(action, value) { backend.send(action,value===undefined?"":String(value)) }
    function time(ms) {
        var s=Math.max(0,Math.floor((ms||0)/1000))
        return ("0"+Math.floor(s/60)).slice(s>=6000?1:-2)+":"+("0"+s%60).slice(-2)
    }
    Native.Stereo {
        id:backend
        onError:root.warning=message
        onUpdate:{
            var data=JSON.parse(json)
            if(kind==="position") root.position=data
            if(kind==="bands") root.bands=data
            if(kind==="library") root.library=data
            if(kind==="state") {
                root.warning=data.notice
                root.position=data.pos
                root.state=data
            }
        }
        Component.onCompleted:root.send("sync")
    }
    component Readout: Text {
        font.family:"Hack";font.pixelSize:11;color:"#f5f2ff"
        verticalAlignment:Text.AlignVCenter
        elide:Text.ElideRight
        textFormat:Text.PlainText
    }
    component Key: Rectangle {
        id:key
        property string symbol
        property string label
        property string hint:label
        property bool lit:false
        property int size:11
        property bool bold:true
        signal clicked()
        Layout.fillWidth:true;Layout.preferredWidth:40;implicitHeight:25
        color:hit.pressed?"#272334":lit?"#6932ba":hit.containsMouse?"#626073":"#464654"
        border.color:"#191822"
        Rectangle {x:1;y:1;width:parent.width-2;height:1;color:hit.pressed?"#191822":"#9996ae"}
        Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
        Readout {
            anchors.centerIn:parent;text:key.label;font.family:"DejaVu Sans";font.bold:key.bold
            font.pixelSize:key.size;color:key.lit?"#fff0ad":"#f3f0ff"
        }
        DeckIcon {
            anchors.centerIn:parent
            visible:key.symbol!==""
            symbol:key.symbol
            ink:key.lit?"#fff0ad":"#f3f0ff"
        }
        MouseArea {
            id:hit;anchors.fill:parent;hoverEnabled:true;cursorShape:Qt.PointingHandCursor
            onClicked:key.clicked()
        }
        Accessible.role:Accessible.Button;Accessible.name:hint;Accessible.onPressAction:clicked()
        C.ToolTip.visible:hit.containsMouse && !hit.pressed
        C.ToolTip.delay:460;C.ToolTip.text:hint
    }
    component Fader: C.Slider {
        id:bar
        property color tint:root.amber
        Layout.fillWidth:true;implicitHeight:18;implicitWidth:60
        padding:0;stepSize:1;to:100
        background:Rectangle {
            x:0;y:(bar.height-height)/2;width:bar.width;height:7
            color:root.ink;border.color:"#686679"
            Rectangle {x:1;y:2;height:3;width:bar.position*(parent.width-2);color:bar.tint}
        }
        handle:Rectangle {
            x:bar.visualPosition*(bar.width-width);y:(bar.height-height)/2
            width:11;height:14;color:bar.pressed?"white":"#ccc8d9";border.color:"#211c31"
            Rectangle {anchors.centerIn:parent;width:3;height:8;color:"#655577"}
        }
    }
    Plasmoid.fullRepresentation: Rectangle {
        id:deck
        implicitWidth:416;implicitHeight:384
        Layout.minimumWidth:390;Layout.minimumHeight:358
        color:"#343341";border.color:"#858297"
        property int tab:0
        readonly property bool remaining:!!root.state.remaining
        readonly property bool compact:root.state.layout==="Compact"
        readonly property bool albumView:root.state.layout==="Album"
        component Counter:Readout {
            color:root.lcd;font.pixelSize:deck.compact?21:deck.albumView?23:29
            text:(deck.remaining?"−":"")+root.time(deck.remaining?root.state.duration-root.position:root.position)
            MouseArea {anchors.fill:parent;cursorShape:Qt.PointingHandCursor;onClicked:root.send("remaining")}
        }
        component Meter:Row {
            id:meter
            property bool compact:false
            spacing:1
            Repeater {
                model:32
                Item {
                    width:meter.compact?1.5:3;height:meter.compact?12:23
                    Rectangle {
                        anchors.bottom:parent.bottom;width:parent.width
                        height:root.playing?Math.max(2,Math.min(parent.height,(root.bands[index]||0)*parent.height/62)):2
                        color:height>parent.height*.84?root.amber:index%4===0?"#bc96ff":"#8663cb"
                        Behavior on height {NumberAnimation {duration:75}}
                    }
                }
            }
        }

        readonly property var rows:{
            if(tab===1) return root.state.queue
            var needle=search.text.trim().toLowerCase(), ids=[]
            for(var i=0;i<root.library.length;i++){
                var t=root.library[i]
                if(!needle || [t.title,t.artist,t.album,t.path].join(" ").toLowerCase().includes(needle)) ids.push(i)
            }
            return ids
        }
        function locate() {
            tab=0
            search.clear()
            Qt.callLater(function(){ list.positionViewAtIndex(root.state.index,ListView.Center) })
        }
        Window {
            id:preferences
            title:"Violet Stereo · Settings"
            color:"#343341";width:448;height:426;minimumWidth:410;minimumHeight:420
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;spacing:7
                Readout {text:"PLAYER LAYOUT";font.bold:true;color:root.amber}
                RowLayout {
                    spacing:3
                    Repeater {
                        model:["Classic","Compact","Album"]
                        Key {label:modelData;lit:root.state.layout===modelData;onClicked:root.send("layout",modelData)}
                    }
                }
                Readout {
                    Layout.fillWidth:true;color:"#d9cfe9"
                    text:deck.compact?"Smaller display with more space for tracks":deck.albumView?
                        "Large sleeve with track details and time":"Digital clock, analyser and track details"
                }
                RowLayout {
                    Key {label:"Album art";lit:!!root.state.art;onClicked:root.send("art")}
                    Key {label:"Spectrum";lit:!!root.state.spectrum;onClicked:root.send("spectrum")}
                }
                RowLayout {
                    Key {label:"Single-line tracks";lit:!!root.state.dense;onClicked:root.send("dense")}
                    Key {label:"Remaining time";lit:deck.remaining;onClicked:root.send("remaining")}
                }
                Rectangle {Layout.fillWidth:true;height:1;color:"#8e7baa"}
                Readout {text:"MUSIC FOLDER";font.bold:true;color:root.amber}
                Rectangle {
                    Layout.fillWidth:true;implicitHeight:30;color:root.ink;border.color:"#777488"
                    Readout {
                        anchors.fill:parent;anchors.margins:6;elide:Text.ElideMiddle;color:root.lcd
                        text:root.state.folder||""
                    }
                    MouseArea {
                        anchors.fill:parent;hoverEnabled:true
                        C.ToolTip.visible:containsMouse;C.ToolTip.text:root.state.folder||""
                    }
                }
                RowLayout {
                    Key {label:"Choose folder…";onClicked:chooser.open()}
                    Key {label:"Use default";hint:root.state.defaultFolder||"";onClicked:root.send("defaultFolder")}
                }
                Readout {
                    Layout.fillWidth:true
                    text:root.state.scanning?"Scanning…":root.warning || (root.state.showCopies?"Showing all copies":
                         (root.state.hiddenCopies||0)+" copies hidden  ·  FLAC preferred")
                    color:root.amber
                }
                RowLayout {
                    Key {label:root.state.showCopies?"Hide duplicates":"Show all copies";onClicked:root.send("showCopies")}
                    Key {label:"Check duplicates";hint:"Compare matching audio without deleting files";onClicked:root.send("compare")}
                }
                Readout {
                    text:"Scans subfolders. Duplicate checks keep every file."
                    color:"#c8bce1";Layout.fillWidth:true
                }
                Item {Layout.fillHeight:true}
                Key {label:"Done";onClicked:preferences.close()}
            }
        }
        D.FileDialog {
            id:chooser;title:"Choose a music folder";selectFolder:true
            onAccepted:root.send("folder",fileUrl)
        }
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:4
            RowLayout {
                spacing:7
                Repeater {
                    model:3
                    delegate:Item {
                        Layout.fillWidth:true;Layout.preferredWidth:index===1?158:110;implicitHeight:14
                        Column {
                            anchors.verticalCenter:parent.verticalCenter;width:parent.width
                            visible:index!==1;spacing:2
                            Repeater {model:3;Rectangle {width:parent.width;height:1;color:"#ac92db"}}
                        }
                        Readout {
                            visible:index===1;anchors.centerIn:parent;text:"V I O L E T   /   S T E R E O"
                            font.bold:true;font.pixelSize:9;color:"#e1d4ff"
                        }
                    }
                }
                Key {
                    label:"⚙";size:15;bold:false;hint:"Stereo settings";lit:preferences.visible
                    Layout.fillWidth:false;Layout.preferredWidth:34;implicitHeight:21
                    onClicked:{preferences.show();preferences.raise();preferences.requestActivate()}
                }
            }
            Rectangle {
                id:display
                Layout.fillWidth:true
                implicitHeight:deck.compact?51:deck.albumView && deck.tab!==2?Math.min(146,Math.max(106,deck.height-260)):76
                color:root.ink;border.color:"#757185"
                readonly property bool large:deck.albumView && deck.tab!==2
                RowLayout {
                    anchors.fill:parent;anchors.margins:6;spacing:9
                    Rectangle {
                        visible:!!root.state.art && (!!root.track.cover || display.large)
                        Layout.preferredWidth:parent.height;Layout.preferredHeight:parent.height
                        color:"#252039";border.color:"#73628c"
                        Readout {
                            anchors.centerIn:parent;color:"#c4ace9";font.pixelSize:parent.height*.29
                            visible:cover.status!==Image.Ready
                            text:(root.track.artist||"♪").slice(0,2).toUpperCase()
                        }
                        Image {
                            id:cover;anchors.fill:parent;anchors.margins:1
                            source:parent.visible && root.track.cover?root.track.cover:""
                            // Decode to the displayed size so fine details survive minification.
                            sourceSize:Qt.size(Math.max(1,Math.round(width)),Math.max(1,Math.round(height)))
                            asynchronous:true;autoTransform:true
                            smooth:true;mipmap:true
                            fillMode:Image.PreserveAspectFit
                        }
                    }
                    ColumnLayout {
                        visible:!display.large
                        Layout.preferredWidth:deck.compact?90:126;Layout.maximumWidth:deck.compact?90:126;spacing:0
                        Counter {}
                        Meter {visible:!!root.state.spectrum;compact:deck.compact}
                    }
                    ColumnLayout {
                        Layout.fillWidth:true;Layout.minimumWidth:0;spacing:display.large?4:2
                        Readout {
                            Layout.fillWidth:true;Layout.minimumWidth:0;color:root.amber;font.bold:true
                            font.pixelSize:display.large?16:13
                            text:root.warning || root.track.title || (root.state.scanning?"Scanning…":"Choose a music folder")
                        }
                        Readout {
                            Layout.fillWidth:true;Layout.minimumWidth:0;color:"#c8bce1"
                            text:display.large?root.track.artist||"":([root.track.artist,root.track.album].filter(Boolean).join("  /  ") || root.state.folder || "")
                        }
                        Readout {
                            visible:display.large;Layout.fillWidth:true;Layout.minimumWidth:0
                            color:"#c8bce1";text:root.track.album||""
                        }
                        RowLayout {
                            visible:display.large;spacing:4
                            Counter {}
                            Meter {visible:!!root.state.spectrum;compact:true}
                        }
                        Readout {
                            visible:!deck.compact;Layout.fillWidth:true;Layout.minimumWidth:0;color:root.lcd
                            text:root.state.status.toUpperCase()+"  "+(root.track.format||"")+"  "+root.time(root.state.duration)+
                                 (root.state.a>=0?"   ↻ "+root.time(root.state.a)+(root.state.b>=0?"–"+root.time(root.state.b):""):"")
                        }
                        MouseArea {
                            parent:display;anchors.fill:parent;anchors.leftMargin:display.width-metadata.width-6
                            anchors.bottomMargin:display.large?58:0
                            cursorShape:Qt.PointingHandCursor;hoverEnabled:true
                            C.ToolTip.visible:containsMouse;C.ToolTip.delay:500
                            C.ToolTip.text:root.warning || [root.track.title, root.track.artist, root.track.album].filter(Boolean).join("\n")
                            onClicked:if(root.warning)root.send("sync");else deck.locate()
                        }
                        id:metadata
                    }
                }
            }
            Fader {
                id:seek;Layout.fillWidth:true;to:Math.max(1,root.state.duration||0);enabled:root.state.status!=="Stopped"
                tint:root.lcd
                Q.Binding {target:seek;property:"value";value:root.position;when:!seek.pressed;restoreMode:Q.Binding.RestoreNone}
                onPressedChanged:if(!pressed)root.send("seek",Math.round(value))
                C.ToolTip.visible:pressed;C.ToolTip.text:root.time(value)
                Accessible.name:"Seek"
            }
            RowLayout {
                spacing:2
                Key {label:"|◀";hint:"Previous";onClicked:root.send("previous")}
                Key {label:"▶";size:15;lit:root.playing;hint:"Play";onClicked:root.send("play")}
                Key {label:"Ⅱ";size:16;lit:root.state.status==="Paused";hint:"Pause";onClicked:root.send("pause")}
                Key {label:"■";size:15;hint:"Stop";onClicked:root.send("stop")}
                Key {label:"▶|";hint:"Next";onClicked:root.send("next")}
                Key {
                    symbol:root.state.a<0?"start":root.state.b<0?"end":"loop"
                    lit:root.state.a>=0
                    hint:root.state.a<0?"Set loop start":root.state.b<0?"Set loop end":"Clear loop"
                    onClicked:root.send("loop")
                }
            }
            RowLayout {
                spacing:4
                Key {symbol:root.state.mute?"muted":"volume";lit:!!root.state.mute;hint:"Mute or restore";onClicked:root.send("mute")}
                Fader {
                    Layout.preferredWidth:84;value:root.state.volume
                    onMoved:root.send("volume",Math.round(value));Accessible.name:"Volume"
                }
                Readout {text:root.state.volume+"%";Layout.preferredWidth:32}
                Key {symbol:"balance";hint:"Centre balance";onClicked:root.send("balance",0)}
                Fader {
                    Layout.preferredWidth:65;from:-100;value:root.state.balance;tint:"#c6a1ff"
                    onMoved:root.send("balance",Math.round(value));Accessible.name:"Balance"
                    C.ToolTip.visible:pressed;C.ToolTip.text:String(Math.round(value))
                }
                Key {symbol:"shuffle";lit:!!root.state.shuffle;hint:"Shuffle";onClicked:root.send("shuffle")}
                Key {
                    symbol:root.state.repeat==="Track"?"one":"repeat"
                    lit:root.state.repeat==="Track"||root.state.repeat==="Playlist"
                    hint:"Repeat off / all / one";onClicked:root.send("repeat")
                }
            }
            RowLayout {
                spacing:2
                Key {Layout.preferredWidth:100;label:"LIBRARY  "+root.library.length;lit:deck.tab===0;onClicked:deck.tab=0}
                Key {Layout.preferredWidth:76;label:"QUEUE  "+root.state.queue.length;lit:deck.tab===1;onClicked:deck.tab=1}
                Key {label:"EQ";lit:deck.tab===2;hint:"10-band equalizer";onClicked:deck.tab=2}
                Key {label:"↻";size:16;hint:"Rescan folder";onClicked:root.send("refresh")}
            }
            ColumnLayout {
                visible:deck.tab<2;Layout.fillWidth:true;Layout.fillHeight:true;spacing:3
                RowLayout {
                    visible:deck.tab===0
                    C.TextField {
                        id:search;Layout.fillWidth:true;implicitHeight:25;verticalAlignment:Text.AlignVCenter
                        color:"white";placeholderText:"Track, artist or album  ·  Tab to complete";placeholderTextColor:"#aaa3bb"
                        font.pixelSize:12;selectByMouse:true;padding:4
                        background:Rectangle {color:root.ink;border.color:search.activeFocus?"#ca95ff":"#646177"}
                        property var choices:[]
                        property int choice:-1
                        readonly property var candidates:choices.length ? choices : Search.matches(root.library,text)
                        readonly property string suggestion:candidates.length ? candidates[(choice+1)%candidates.length] : ""
                        Text {
                            x:search.cursorRectangle.x+1
                            anchors.verticalCenter:parent.verticalCenter
                            width:Math.max(0,search.width-x-search.rightPadding)
                            visible:search.activeFocus && !search.inputMethodComposing &&
                                !search.selectedText && search.cursorPosition===search.text.length
                            text:Search.preview(search.text,search.suggestion)
                            textFormat:Text.PlainText
                            font:search.font;color:"#b29acd";elide:Text.ElideRight
                            C.ToolTip.visible:visible && truncated && !!text
                            C.ToolTip.text:search.suggestion
                        }
                        function resetCycle() { choices=[]; choice=-1 }
                        function complete(direction) {
                            if (!choices.length) choices=candidates
                            if (!choices.length) return false
                            choice=choice<0 ? (direction>0?0:choices.length-1) :
                                (choice+direction+choices.length)%choices.length
                            text=choices[choice]
                            cursorPosition=text.length
                            return true
                        }
                        onTextEdited:resetCycle()
                        onActiveFocusChanged:if(!activeFocus)resetCycle()
                        onAccepted:{
                            var exact=deck.rows.find(function(i){return root.library[i].title.toLowerCase()===search.text.trim().toLowerCase()})
                            if(deck.rows.length)root.send("track",exact===undefined?deck.rows[0]:exact)
                        }
                        Keys.onTabPressed:event.accepted=complete(1)
                        Keys.onBacktabPressed:event.accepted=complete(-1)
                        Keys.onEscapePressed:{resetCycle();clear()}
                    }
                    Key {label:"FIND";hint:"Locate current track";onClicked:deck.locate();Layout.fillWidth:false;implicitWidth:50}
                }
                RowLayout {
                    visible:deck.tab===1
                    Readout {Layout.fillWidth:true;text:"Up next · plays before shuffle"}
                    Key {label:"CLEAR";Layout.fillWidth:false;Layout.preferredWidth:60;onClicked:root.send("clear")}
                }
                Rectangle {
                    Layout.fillHeight:true;Layout.fillWidth:true;color:root.ink
                    Readout {visible:!deck.rows.length;anchors.centerIn:parent;color:"#bcb4cf";text:deck.tab===1?"Use + in Library to queue a track":"No tracks found"}
                    ListView {
                        id:list;anchors.fill:parent;clip:true;model:deck.rows
                        C.ScrollBar.vertical:C.ScrollBar {}
                        delegate:Rectangle {
                            width:list.width-16;height:root.state.dense?24:34
                            property var song:root.library[modelData]||{}
                            color:modelData===root.state.index?"#443064":rowHit.containsMouse?"#34334b":index%2?"#1b1a29":root.ink
                            readonly property string details:root.state.dense?"":[song.artist,song.album].filter(Boolean).join("  /  ")
                            Readout {
                                anchors {left:parent.left;leftMargin:6;right:parent.right;rightMargin:70;verticalCenter:parent.verticalCenter;verticalCenterOffset:details?-7:0}
                                color:modelData===root.state.index?root.amber:root.lcd
                                font.family:"Noto Sans";font.pixelSize:13;font.bold:true
                                text:song.title||""
                            }
                            Readout {
                                anchors {left:parent.left;leftMargin:6;right:parent.right;rightMargin:70;bottom:parent.bottom;bottomMargin:2}
                                color:"#b9b4ca";font.family:"Noto Sans";font.pixelSize:11
                                text:details
                            }
                            Readout {anchors {right:parent.right;rightMargin:28;verticalCenter:parent.verticalCenter} text:root.time(song.duration)}
                            MouseArea {
                                id:rowHit;anchors.fill:parent;anchors.rightMargin:26;hoverEnabled:true;cursorShape:Qt.PointingHandCursor
                                C.ToolTip.visible:containsMouse
                                C.ToolTip.delay:400
                                C.ToolTip.text:[song.title,song.artist,song.album].filter(Boolean).join("\n")
                                onClicked:{root.send("track",modelData);if(deck.tab===1)root.send("dequeue",index)}
                            }
                            Key {
                                anchors.right:parent.right;anchors.verticalCenter:parent.verticalCenter;width:24;height:26
                                label:deck.tab===1?"−":"+";hint:deck.tab===1?"Remove from queue":"Add to queue"
                                onClicked:if(deck.tab===1)root.send("dequeue",index);else root.send("queue",modelData)
                            }
                        }
                    }
                }
            }
            ColumnLayout {
                visible:deck.tab===2;Layout.fillWidth:true;Layout.fillHeight:true;spacing:3
                RowLayout {
                    spacing:2
                    Key {label:root.state.eq?"ON":"OFF";lit:!!root.state.eq;hint:"Bypass EQ";onClicked:root.send("eq")}
                    Repeater {
                        model:root.state.presets
                        Key {label:modelData;lit:root.state.preset===modelData;onClicked:root.send("preset",modelData)}
                    }
                }
                RowLayout {
                    spacing:1;Layout.fillHeight:true;Layout.fillWidth:true
                    Repeater {
                        model:["29","59","119","237","474","947","1.9k","3.8k","7.5k","15k"]
                        ColumnLayout {
                            Layout.fillWidth:true;Layout.preferredWidth:35;spacing:0
                            Readout {Layout.alignment:Qt.AlignHCenter;text:(root.state.gains[index]||0)+" dB";color:root.amber}
                            C.Slider {
                                id:gain;orientation:Qt.Vertical;from:-12;to:12;stepSize:1;padding:0
                                Layout.fillHeight:true;Layout.alignment:Qt.AlignHCenter;implicitHeight:54;implicitWidth:28
                                value:root.state.gains[index]||0
                                onMoved:root.send("gain",index+","+Math.round(value))
                                Accessible.name:modelData+" Hz"
                                background:Rectangle {
                                    anchors.horizontalCenter:parent.horizontalCenter;width:6;height:parent.height;color:root.ink
                                    Rectangle {anchors.centerIn:parent;width:25;height:1;color:"#9690ad"}
                                }
                                handle:Rectangle {
                                    y:gain.visualPosition*(gain.height-height);x:3;width:22;height:10
                                    color:"#b9b2ce";border.color:"#151424"
                                    Rectangle {anchors.centerIn:parent;width:15;height:2;color:"#6e2cca"}
                                }
                            }
                            Readout {Layout.alignment:Qt.AlignHCenter;text:modelData}
                        }
                    }
                }
            }
        }
    }
}
