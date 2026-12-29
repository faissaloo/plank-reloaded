import QtQuick 2.15
import QtQuick.Controls 2.15 as C

C.Button {
    id:key
    property bool lit:false
    implicitHeight:27
    implicitWidth:Math.max(30,contentItem.implicitWidth+20)
    contentItem:Text {
        text:key.text
        font.family:"Hack";font.bold:true;font.pixelSize:key.text.length===1?16:11
        horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter
        color:!key.enabled?"#93909f":key.lit?"#ffe3a7":"#f4f2fd"
        elide:Text.ElideRight
    }
    background:Rectangle {
        color:key.down?"#221e2d":key.lit?"#6932ba":key.hovered?"#605c72":"#474754"
        border.color:"#151424"
        Rectangle {x:1;y:1;width:parent.width-2;height:1;color:key.down?"#191822":"#aca9bd"}
        Rectangle {x:1;y:2;width:1;height:parent.height-3;color:"#777589"}
    }
}
