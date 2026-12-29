import QtQuick 2.15

Rectangle {
    id:page
    property string arabic
    property string translation
    property string family
    property int maximum:25
    property int englishSize:13
    readonly property real used:ar.contentHeight+(en.text?en.contentHeight+7:0)
    color:"#10101a";border.color:"#757185";clip:true

    // Measure both complete, shaped strings together. Protect diacritics by
    // scaling the whole text block only below the smallest reliable font size.
    function fit() {
        if (width<100 || height<40 || !arabic) return
        var available=height-10
        lines.scale=1
        lines.width=width-18
        for (var a=maximum;a>=10;--a) {
            ar.font.pixelSize=a
            en.font.pixelSize=Math.min(englishSize,Math.max(8,Math.round(0.45*a+4)))
            if (used<=available) return
        }
        // Extra long verses benefit from the additional line width at this scale.
        var low=0.1, high=1
        for (var i=0;i<9;i++) {
            var factor=(low+high)/2
            lines.width=Math.floor((width-18)/factor)
            if (used*factor<=available) low=factor
            else high=factor
        }
        lines.width=Math.floor((width-18)/low)
        lines.scale=Math.min(low,available/used)
    }
    onWidthChanged:Qt.callLater(fit)
    onHeightChanged:Qt.callLater(fit)
    onArabicChanged:Qt.callLater(fit)
    onTranslationChanged:Qt.callLater(fit)
    onFamilyChanged:Qt.callLater(fit)
    onMaximumChanged:Qt.callLater(fit)
    onEnglishSizeChanged:Qt.callLater(fit)
    Component.onCompleted:Qt.callLater(fit)
    Item {
        id:lines;x:9;y:5
        transformOrigin:Item.TopLeft
        Text {
            id:ar;width:parent.width;text:page.arabic
            textFormat:Text.PlainText;wrapMode:Text.Wrap
            font.family:page.family;color:"#ffcd71";horizontalAlignment:Text.AlignRight
        }
        Rectangle {
            visible:!!en.text;y:ar.contentHeight+3
            width:parent.width;height:1;color:"#423953"
        }
        Text {
            id:en;width:parent.width;text:page.translation
            y:ar.contentHeight+7
            textFormat:Text.PlainText;wrapMode:Text.Wrap
            color:"#efeafa";font.family:"DejaVu Sans"
        }
    }
}
