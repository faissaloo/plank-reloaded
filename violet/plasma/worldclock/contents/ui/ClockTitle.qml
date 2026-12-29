import QtQuick 2.15
import QtQuick.Layouts 1.15

Item {
    id:title
    property string section
    Layout.fillWidth:true
    implicitHeight:18
    component Stripes:Column {
        anchors.verticalCenter:parent.verticalCenter
        width:Math.max(0,Math.floor((title.width-label.width)/2)-7)
        spacing:2
        Repeater {model:3;Rectangle {width:parent.width;height:1;color:"#ac92db"}}
    }
    Stripes {anchors.left:parent.left}
    Text {
        id:label
        anchors.centerIn:parent
        width:Math.min(implicitWidth, title.width)
        text:"VIOLET  /  "+title.section.toUpperCase()
        color:"#e1d4ff";font.family:"Hack";font.pixelSize:10;font.bold:true
        font.letterSpacing:1.8
        fontSizeMode:Text.Fit;minimumPixelSize:8;elide:Text.ElideRight
    }
    Stripes {anchors.right:parent.right}
}
