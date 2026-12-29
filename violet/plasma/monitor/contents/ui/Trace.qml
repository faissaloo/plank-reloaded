import QtQuick 2.15

Canvas {
    id: plot
    property var history: []
    property var inks: []
    property real ceiling: 100
    property int capacity: 60
    function clear() { history=[]; requestPaint() }
    function append(values) {
        history.push(values)
        if (history.length>capacity) history.shift()
        requestPaint()
    }
    onPaint: {
        var ctx=getContext("2d")
        ctx.clearRect(0,0,width,height)
        ctx.fillStyle="#262539"
        for (var i=0;i<=12;i++) ctx.fillRect(Math.floor(width*i/12),0,1,height)
        for (i=0;i<=4;i++) ctx.fillRect(0,Math.floor((height-1)*i/4),width,1)
        var top=ceiling
        if (!top) {
            var peak=1
            for (i=0;i<history.length;i++) peak=Math.max(peak,history[i][0],history[i][1])
            top=Math.max(1024,Math.pow(2,Math.ceil(Math.log(peak)/Math.LN2)))
        }
        for (var k=0;k<inks.length;k++) {
            ctx.strokeStyle=inks[k]
            ctx.lineWidth=1.6
            ctx.beginPath()
            var gap=true
            for (i=0;i<history.length;i++) {
                var v=history[i][k]
                if (v==null) { gap=true; continue }
                var x=width-1-(history.length-i-1)*(width-2)/(capacity-1)
                var y=height-1-(height-2)*Math.min(1,v/top)
                if (gap) ctx.moveTo(x,y)
                else ctx.lineTo(x,y)
                gap=false
            }
            ctx.stroke()
        }
    }
}
