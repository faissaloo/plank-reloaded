import QtQuick 2.15
import QtQuick.Controls 2.15 as C

ClockKey {
    text: "⚙"
    implicitWidth: 34
    implicitHeight: 21
    Accessible.name: "Clock settings"
    C.ToolTip.delay: 460
    C.ToolTip.visible: hovered
    C.ToolTip.text: Accessible.name
    contentItem: Text {
        text: parent.text
        font.family: "DejaVu Sans"
        font.pixelSize: 15
        color: "#efecff"
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
