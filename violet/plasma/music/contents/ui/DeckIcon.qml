import QtQuick 2.15

Canvas {
    property string symbol
    property color ink
    width:24;height:18
    onSymbolChanged:requestPaint()
    onInkChanged:requestPaint()
    onPaint:{
        var c=getContext("2d")
        c.clearRect(0,0,width,height)
        c.lineWidth=1.7
        c.lineCap="round"
        c.lineJoin="round"
        c.strokeStyle=ink
        c.fillStyle=ink
        function stroke(points) {
            c.beginPath()
            c.moveTo(points[0],points[1])
            for(var i=2;i<points.length;i+=2)c.lineTo(points[i],points[i+1])
            c.stroke()
        }
        if(symbol==="volume" || symbol==="muted") {
            stroke([3,7,6,7,11,3,11,15,6,11,3,11,3,7])
            if(symbol==="muted") {
                stroke([15,6,21,12])
                stroke([15,12,21,6])
            } else {
                stroke([15,6,17,9,15,12])
                stroke([18,3,21,9,18,15])
            }
        } else if(symbol==="balance") {
            stroke([2,9,22,9])
            stroke([3,6,3,12])
            stroke([21,6,21,12])
            c.fillRect(10,3,4,12)
        } else if(symbol==="shuffle") {
            stroke([3,14,7,14,16,4,21,4])
            stroke([3,4,7,4,10,7])
            stroke([14,11,17,14,21,14])
            stroke([18,1,21,4,18,7])
            stroke([18,11,21,14,18,17])
        } else if(symbol==="repeat" || symbol==="one") {
            stroke([3,10,3,6,5,4,20,4,17,1])
            stroke([21,8,21,12,19,14,4,14,7,17])
            if(symbol==="one") stroke([10,8,12,7,12,11])
        } else {
            // The bracket marks the next endpoint. A closed loop shows both.
            stroke([5,9,5,5,7,3,19,3,16,1])
            stroke([19,9,19,13,17,15,5,15,8,17])
            if(symbol!=="end") stroke([11,6,9,6,9,12,11,12])
            if(symbol!=="start") stroke([13,6,15,6,15,12,13,12])
        }
    }
}
