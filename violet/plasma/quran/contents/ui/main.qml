import QtQuick 2.15
import QtQuick.Window 2.15
import QtQuick.Layouts 1.15
import QtQuick.Controls 2.15 as C
import org.kde.plasma.plasmoid 2.0
import org.kde.plasma.core 2.0 as Core
import "QuranBridge" 1.0 as Native

Item {
    id:root
    Plasmoid.preferredRepresentation:Plasmoid.fullRepresentation
    Plasmoid.backgroundHints:Core.Types.NoBackground
    readonly property var cfg:Plasmoid.configuration
    readonly property color mint:"#95f2c8"
    readonly property color gold:"#ffcd71"
    readonly property color lilac:"#d5beff"
    property var book:({chapters:[],reciters:[],count:0})
    property var row:[9,1,"","",""]
    property int index:cfg.verse
    property var playback:({status:"Starting",pos:0,duration:0})
    property bool failed:false
    property var results:[]
    property string query:""
    property bool searching:false
    property bool jumpPending:false
    readonly property bool active:playback.status==="Playing"||playback.status==="Loading"
    readonly property int first:book.chapters.length?book.chapters[row[0]-1][1]:0
    readonly property int count:{
        var chapter=row[0]-1
        if(!book.chapters[chapter])return 0
        return (book.chapters[chapter+1]?book.chapters[chapter+1][1]:book.count)-book.chapters[chapter][1]
    }
    readonly property string reference:row[0]+":"+row[1]
    signal acceptResult(int target)
    function send(action,value) { reader.command(action,value===undefined?"":String(value)) }
    function init() {failed=false;send("init",JSON.stringify([cfg.verse,cfg.reciter,cfg.mode,cfg.volume]))}
    function stamp(ms) {
        var n=Math.floor(ms/1000)
        return Math.floor(n/60)+":"+(n%60<10?"0":"")+n%60
    }
    function show(win) {win.show();win.raise();win.requestActivate()}
    FontLoader {id:hafs;source:"../code/Hafs_20.ttf"}
    Native.Reader {
        id:reader
        onFailed:{root.failed=true;root.playback={status:"Retry",pos:0,duration:0}}
        onSample:{
            var m=JSON.parse(data)
            if (m.chapters) root.book=m
            if (m.row) {
                root.row=m.row
                root.index=m.index
                cfg.verse=m.index
            }
            if (m.status) root.playback=m
            if (m.results && m.query===root.query) {
                root.results=m.results
                root.searching=false
                if (root.jumpPending && m.results.length) root.acceptResult(m.results[0].index)
                root.jumpPending=false
            }
        }
    }
    Component.onCompleted:init()
    component Label:Text {
        font.family:"Hack";font.pixelSize:12;color:"#efecff";textFormat:Text.PlainText
        elide:Text.ElideRight
    }
    component Key:C.Button {
        id:key
        property bool lit:false
        property string hint:text
        implicitHeight:26;implicitWidth:34
        Accessible.name:hint
        C.ToolTip.text:hint;C.ToolTip.visible:hovered;C.ToolTip.delay:450
        contentItem:Label {
            text:key.text;font.family:"DejaVu Sans";font.bold:key.text.length>2
            font.pixelSize:key.text.length>2?11:15
            horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter
            color:!key.enabled?"#89879a":key.lit?"#ffe3a7":"#f4f2fd"
        }
        background:Rectangle {
            color:key.down?"#221e2d":key.lit?"#6932ba":key.hovered?"#605c72":"#474754"
            border.color:"#151424"
            Rectangle {x:1;y:1;width:parent.width-2;height:1;color:key.down?"#191822":"#aca9bd"}
            Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
        }
    }
    component Picker:C.ComboBox {
        id:picker
        implicitHeight:27;Layout.fillWidth:true;Layout.minimumWidth:0
        contentItem:TextInput {
            text:picker.displayText;verticalAlignment:Text.AlignVCenter
            leftPadding:6;rightPadding:20;color:mint;font.family:"Hack";font.pixelSize:12
            enabled:false;readOnly:true;clip:true;autoScroll:false
        }
        indicator:Label {text:"▼";anchors.right:parent.right;anchors.rightMargin:6;anchors.verticalCenter:parent.verticalCenter}
        background:Rectangle {color:"#10101a";border.color:picker.activeFocus?"#ac92db":"#858297"}
    }
    component Reading:Rectangle {
        id:surface
        property int extra:0
        Layout.fillWidth:true;Layout.fillHeight:true;Layout.minimumHeight:0
        color:"#10101a";border.color:"#757185"
        Flickable {
            id:scroll
            anchors.fill:parent;anchors.margins:5;contentWidth:width;contentHeight:lines.height
            clip:true;boundsBehavior:Flickable.StopAtBounds
            C.ScrollBar.vertical:C.ScrollBar {}
            Connections {target:root;function onRowChanged(){scroll.contentY=0}}
            Column {
                id:lines;x:7;width:scroll.width-16;spacing:6
                Text {
                    width:parent.width;text:row[2];textFormat:Text.PlainText
                    font.family:hafs.status===FontLoader.Ready?hafs.name:"Noto Naskh Arabic"
                    font.pixelSize:cfg.arabicSize+surface.extra;renderType:Text.NativeRendering
                    color:gold;wrapMode:Text.Wrap;horizontalAlignment:Text.AlignRight
                }
                Rectangle {visible:cfg.english;width:parent.width;height:1;color:"#423953"}
                Text {
                    visible:cfg.english;width:parent.width;text:row[3];textFormat:Text.PlainText
                    color:"#efeafa";font.family:"DejaVu Sans";font.pixelSize:13+surface.extra/2;wrapMode:Text.Wrap
                }
                Text {
                    visible:cfg.english&&cfg.notes&&text.length>0;width:parent.width;text:row[4];textFormat:Text.PlainText
                    color:lilac;font.pixelSize:12+surface.extra/2;wrapMode:Text.Wrap
                }
            }
        }
    }
    component Transport:RowLayout {
        spacing:3
        Key {text:"│◀";hint:"Previous verse";enabled:root.index>0;onClicked:send("step",-1)}
        Key {text:root.active?"Ⅱ":"▶";hint:root.active?"Pause":"Play";lit:root.active
            onClicked:root.failed?root.init():send("toggle")}
        Key {text:"■";hint:"Stop";onClicked:send("stop")}
        Key {text:"▶│";hint:"Next verse";enabled:root.index+1<book.count;onClicked:send("step",1)}
        C.Slider {
            id:seek;Layout.fillWidth:true;Layout.minimumWidth:30;implicitHeight:22
            from:0;to:Math.max(1,playback.duration);enabled:playback.duration>0
            value:playback.pos
            onPressedChanged:if(!pressed) send("seek",Math.round(value))
            background:Rectangle {
                x:seek.leftPadding;y:(seek.height-6)/2;width:seek.availableWidth;height:6
                color:"#10101a";border.color:"#817892"
                Rectangle {x:1;y:1;height:4;width:(parent.width-2)*seek.visualPosition;color:mint}
            }
            handle:Rectangle {
                x:seek.leftPadding+(seek.availableWidth-width)*seek.visualPosition;y:(seek.height-height)/2
                width:9;height:13;color:"#bfb5d5";border.color:"#171528"
            }
        }
        Label {
            color:mint;font.pixelSize:11
            text:playback.duration?stamp(playback.pos)+" / "+stamp(playback.duration):playback.status
        }
    }
    Plasmoid.fullRepresentation:Rectangle {
        id:deck
        implicitWidth:416;implicitHeight:272
        Layout.minimumWidth:384;Layout.minimumHeight:256
        color:"#343341";border.color:"#858297"
        ColumnLayout {
            anchors.fill:parent;anchors.margins:7;spacing:5
            RowLayout {
                Label {text:"V I O L E T   /   Q U R ’ A N";font.bold:true;font.pixelSize:10;color:lilac}
                Rectangle {Layout.fillWidth:true;height:1;color:"#9683c1"}
                Label {text:reference;color:mint;font.bold:true}
                Key {text:"↗";implicitHeight:21;hint:"Open reading window";onClicked:root.show(expanded)}
                Key {text:"⚙";implicitHeight:21;hint:"Qur’an settings";lit:settings.visible;onClicked:root.show(settings)}
            }
            RowLayout {
                spacing:3
                Key {text:"‹";hint:"Previous chapter";enabled:row[0]>1;onClicked:send("select",book.chapters[row[0]-2][1])}
                Picker {
                    model:book.chapters.map(function(c,i){return (i+1)+"  "+c[0]})
                    currentIndex:row[0]-1;Accessible.name:"Chapter"
                    onActivated:send("select",book.chapters[index][1])
                }
                Key {text:"›";hint:"Next chapter";enabled:row[0]<book.chapters.length;onClicked:send("select",book.chapters[row[0]][1])}
                Picker {
                    Layout.fillWidth:false;Layout.preferredWidth:94;model:root.count
                    currentIndex:row[1]-1;displayText:row[1]+" / "+root.count
                    delegate:C.ItemDelegate {width:parent?parent.width:94;text:index+1}
                    Accessible.name:"Verse";onActivated:send("select",root.first+index)
                }
                Key {text:"Search";implicitWidth:60;hint:"Search Arabic, English or a reference"
                    onClicked:{root.show(finder);field.forceActiveFocus();field.selectAll()}}
            }
            Reading {}
            Transport {}
        }
        Window {
            id:expanded
            title:"Violet Qur’an  ·  "+(book.chapters.length?book.chapters[row[0]-1][0]:"")+"  "+reference
            width:640;height:520;minimumWidth:384;minimumHeight:260;color:"#343341"
            ColumnLayout {
                anchors.fill:parent;anchors.margins:10;spacing:8
                Reading {extra:8}
                Transport {}
            }
        }
        Window {
            id:finder;title:"Violet Qur’an · Find a passage";color:"#343341"
            width:590;height:450;minimumWidth:390;minimumHeight:260
            onVisibleChanged:if(!visible)root.jumpPending=false
            Connections {
                target:root
                function onAcceptResult(target) { if(finder.visible){root.send("select",target);finder.close()} }
            }
            function choose(i) {
                if (i>=0 && i<results.length) {send("select",results[i].index);finder.close()}
            }
            Timer {id:delay;interval:160;onTriggered:send("search",root.query)}
            ColumnLayout {
                anchors.fill:parent;anchors.margins:10
                C.TextField {
                    id:field;Layout.fillWidth:true;color:mint;font.pixelSize:17;selectByMouse:true;maximumLength:200
                    placeholderText:"Search Arabic, English or 2:255";placeholderTextColor:"#bbb0d2"
                    background:Rectangle {color:"#10101a";border.color:"#b598fe"}
                    onTextChanged:{
                        root.jumpPending=false
                        root.query=text.trim()
                        root.results=[]
                        root.searching=!!root.query
                        if(root.query)delay.restart();else delay.stop()
                    }
                    onAccepted:{
                        if(root.searching)root.jumpPending=true
                        else finder.choose(Math.max(0,hits.currentIndex))
                    }
                    Keys.onDownPressed:hits.incrementCurrentIndex()
                    Keys.onUpPressed:hits.decrementCurrentIndex()
                    Keys.onEscapePressed:finder.close()
                }
                Label {
                    Layout.fillWidth:true;color:lilac
                    text:!query?"Type part of a passage. Diacritics are optional.":results.length?
                         "Best matches  ·  Enter to open":root.searching?"Searching…":"No matches"
                }
                ListView {
                    id:hits;model:results;clip:true;Layout.fillHeight:true;Layout.fillWidth:true;spacing:3
                    C.ScrollBar.vertical:C.ScrollBar {}
                    delegate:Rectangle {
                        width:hits.width-12;height:55
                        color:ListView.isCurrentItem?"#554077":mouse.containsMouse?"#484454":"#141421"
                        Label {x:7;y:5;text:modelData.ref+"  "+book.chapters[Number(modelData.ref.split(":")[0])-1][0];color:mint}
                        Label {
                            x:7;y:20;width:parent.width-14;height:32;text:modelData.excerpt
                            font.family:modelData.arabic?hafs.name:"DejaVu Sans"
                            font.pixelSize:modelData.arabic?20:13;verticalAlignment:Text.AlignVCenter
                            horizontalAlignment:modelData.arabic?Text.AlignRight:Text.AlignLeft
                            elide:modelData.arabic?Text.ElideLeft:Text.ElideRight
                        }
                        MouseArea {id:mouse;anchors.fill:parent;hoverEnabled:true;cursorShape:Qt.PointingHandCursor;onClicked:finder.choose(index)}
                    }
                }
            }
        }
        Window {
            id:settings;title:"Violet Qur’an · Settings";color:"#343341"
            width:410;height:378;minimumWidth:390;minimumHeight:378
            ColumnLayout {
                anchors.fill:parent;anchors.margins:14;spacing:8
                Label {text:"RECITATION   /   EVERYAYAH";color:gold;font.bold:true}
                Picker {model:book.reciters;currentIndex:cfg.reciter;onActivated:{cfg.reciter=index;send("reciter",index)}}
                RowLayout {
                    Repeater {
                        model:["Continue","Repeat verse","One verse"]
                        Key {Layout.fillWidth:true;text:modelData;lit:cfg.mode===index;onClicked:{cfg.mode=index;send("mode",index)}}
                    }
                }
                RowLayout {
                    Label {text:"Volume";Layout.preferredWidth:100}
                    C.Slider {Layout.fillWidth:true;from:0;to:100;stepSize:1;value:cfg.volume;onMoved:{cfg.volume=value;send("volume",value)}}
                    Label {text:cfg.volume+"%";Layout.preferredWidth:36}
                }
                RowLayout {
                    Label {text:"Arabic size";Layout.preferredWidth:100}
                    C.Slider {Layout.fillWidth:true;from:18;to:40;stepSize:1;value:cfg.arabicSize;onMoved:cfg.arabicSize=value}
                    Label {text:cfg.arabicSize;Layout.preferredWidth:36}
                }
                RowLayout {
                    Key {Layout.fillWidth:true;text:"English translation";lit:cfg.english;onClicked:cfg.english=!cfg.english}
                    Key {Layout.fillWidth:true;text:"Footnotes";enabled:cfg.english;lit:cfg.notes;onClicked:cfg.notes=!cfg.notes}
                }
                Text {
                    Layout.fillWidth:true;wrapMode:Text.Wrap;color:lilac;font.pixelSize:13;textFormat:Text.PlainText
                    text:(book.title||"")+"  ·  v"+(book.version||"")+"\nQuranEnc.com  ·  KFGQPC Hafs v20\nText is available offline. Audio streams on play."
                }
                RowLayout {
                    Key {Layout.fillWidth:true;text:"QuranEnc ↗";onClicked:Qt.openUrlExternally("https://quranenc.com/en/browse/english_saheeh/"+row[0])}
                    Key {Layout.fillWidth:true;text:"EveryAyah ↗";onClicked:Qt.openUrlExternally("https://everyayah.com/")}
                    Key {Layout.fillWidth:true;text:"Done";onClicked:settings.close()}
                }
            }
        }
    }
}
