import QtQuick 2.15
import "land.js" as Land

Item {
    id: dial
    property real latitude: 0
    property real longitude: 0
    property real hour: 12
    property var markers: []
    property string city
    property string timeText
    property string offsetText
    property bool located: true
    property real unit: width/360
    onHourChanged: pointer.requestPaint()
    onMarkersChanged: pointer.requestPaint()
    onLatitudeChanged: earth.requestPaint()
    onLongitudeChanged: earth.requestPaint()
    onLocatedChanged: earth.requestPaint()
    Canvas {
        id: bezel
        anchors.fill: parent
        onPaint: {
            var c=getContext("2d")
            c.reset()
            c.translate(width/2,height/2)
            c.scale(dial.unit,dial.unit)
            var tau=Math.PI*2
            function disk(r,col) {
                c.fillStyle=col
                c.beginPath(); c.arc(0,0,r,0,tau); c.fill()
            }
            function line(r0,r1,stroke,w) {
                c.strokeStyle=stroke; c.lineWidth=w
                c.beginPath(); c.moveTo(0,-r0); c.lineTo(0,-r1); c.stroke()
            }
            function metal(r,colors) {
                var m=c.createLinearGradient(-.66*r,-.76*r,.66*r,.76*r)
                colors.forEach(function(v,i){m.addColorStop(i/(colors.length-1),v)})
                disk(r,m)
            }
            disk(179,"#090910")
            metal(177,["#e5e7fd","#787c92","#323443","#a1a2b5","#373a4b","#161622"])
            metal(175,["#64677a","#151622","#4f5267","#222331","#707286"])
            c.save()
            for(var i=0;i<240;++i) {
                line(167,174,i%2?"#181a25":"#8e90a0",1.35)
                c.rotate(tau/240)
            }
            c.restore()
            metal(168,["#20212d","#ebebfb","#62667c","#1e202f","#aeb1c2"])
            disk(165,"#10111b")
            disk(162,"#1d1e2e")
            disk(159,"#10101c")
            c.lineWidth=3
            c.beginPath(); c.strokeStyle="#ffcd71"; c.arc(0,0,154,Math.PI,2*Math.PI); c.stroke()
            c.beginPath(); c.strokeStyle="#95f2c8"; c.arc(0,0,154,0,Math.PI); c.stroke()
            c.save()
            for(i=0;i<96;++i){
                line(i%4===0?141:146,151,i%4===0?"#fff2d7":"#77809a",i%4===0?1.6:.85)
                c.rotate(tau/96)
            }
            c.restore()
            c.textAlign="center"; c.textBaseline="middle"
            for(i=0;i<24;i++){
                var a=(i-12)*tau/24
                c.font=(i%6===0?"bold 16px":"13px")+" Hack"
                c.fillStyle=i%6===0?"#ffffff":(i<6||i>18?"#a6d7ca":"#e7d7bd")
                c.fillText(("0"+i).slice(-2),Math.sin(a)*130,-Math.cos(a)*130)
            }
            metal(116,["#0a0a12","#64637d","#131426","#b0abc3"])
            disk(114,"#070814")
        }
    }
    Canvas {
        id: earth
        anchors.centerIn: parent
        width: 224*dial.unit; height: width
        onPaint: {
            var c=getContext("2d")
            c.reset()
            c.translate(width/2,height/2)
            c.scale(dial.unit,dial.unit)
            var rad=Math.PI/180
            var cp=Math.cos((latitude-20)*rad),sp=Math.sin((latitude-20)*rad)
            var base=c.createRadialGradient(-40,-64,0,0,0,111)
            base.addColorStop(0,"#494082"); base.addColorStop(.65,"#262449")
            base.addColorStop(.94,"#101128"); base.addColorStop(1,"#423c72")
            c.fillStyle=base
            c.beginPath(); c.arc(0,0,111,0,2*Math.PI); c.fill()
            c.save(); c.clip()
            function project(lat,lon) {
                var a=(lon-longitude)*rad,b=lat*rad
                var z=Math.cos(b)*Math.cos(a)
                return [110*Math.cos(b)*Math.sin(a),110*(sp*z-cp*Math.sin(b)),sp*Math.sin(b)+cp*z]
            }
            c.lineWidth=.65; c.strokeStyle="#645d96"
            function grid(parallel,v) {
                var down=false
                c.beginPath()
                for(var i=-180;i<=180;i+=3){
                    if(!parallel && Math.abs(i)>90)continue
                    var pt=parallel?project(v,i):project(i,v)
                    if(pt[2]<0){down=false; continue}
                    if(down)c.lineTo(pt[0],pt[1]); else c.moveTo(pt[0],pt[1])
                    down=true
                }
                c.stroke()
            }
            for(var k=-180;k<180;k+=30)grid(false,k)
            for(k=-60;k<=60;k+=30)grid(true,k)
            var lat=-88
            c.fillStyle="#ccbeff"
            for(k=0;k<Land.dots.length;k++){
                var lon=Land.dots[k]
                if(lon===181){lat+=2;continue}
                var p=project(lat,lon)
                if(p[2]<=0)continue
                c.globalAlpha=.22+.70*p[2]
                c.fillRect(p[0]-1,p[1]-1,2.05,2.05)
            }
            c.globalAlpha=1
            if(located){
                c.fillStyle="#171324"; c.strokeStyle="#ffe198"; c.lineWidth=1.4
                c.beginPath(); c.arc(0,-37.62,7,0,Math.PI*2); c.fill(); c.stroke()
                c.fillStyle="#ffcd79"; c.beginPath(); c.arc(0,-37.62,3,0,Math.PI*2); c.fill()
            }
            var shadow=c.createLinearGradient(0,0,0,96)
            shadow.addColorStop(0,"rgba(10,10,20,0)")
            shadow.addColorStop(.31,"rgba(10,10,20,0.94)")
            shadow.addColorStop(1,"#0d0d1b")
            c.fillStyle=shadow; c.fillRect(-112,0,224,112)
            c.restore()
        }
    }
    Canvas {
        id: pointer
        anchors.fill: parent
        onPaint: {
            var c=getContext("2d")
            c.reset(); c.translate(width/2,height/2)
            c.scale(dial.unit,dial.unit)
            var step=Math.PI/12
            for(var i=0;i<markers.length;i++){
                var a=(markers[i]-12)*step
                if(!isFinite(a))continue
                c.fillStyle="#efebff"
                c.beginPath(); c.arc(Math.sin(a)*159,-Math.cos(a)*159,2.3,0,Math.PI*2); c.fill()
            }
            if(!isFinite(hour))return
            c.rotate((hour-12)*step)
            c.beginPath(); c.moveTo(0,-138); c.lineTo(-7,-157); c.lineTo(0,-164); c.lineTo(7,-157); c.closePath()
            c.fillStyle="#ffc462"; c.fill(); c.strokeStyle="#271d27"; c.lineWidth=1; c.stroke()
        }
    }
    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        y: heightOfDial*.54
        readonly property real heightOfDial: dial.height
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text: dial.city.toUpperCase(); font.family:"Hack"; font.bold:true
            font.letterSpacing:1.8*dial.unit; font.pixelSize:14*dial.unit
            width:170*dial.unit; horizontalAlignment:Text.AlignHCenter
            fontSizeMode:Text.Fit; minimumPixelSize:9; elide:Text.ElideRight; color:"#ffcd71"
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text:dial.timeText; color:"#95f2c8"; font.family:"Hack"; font.pixelSize:34*dial.unit
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            text:dial.offsetText; color:"#d0cae7"; font.family:"Hack"; font.pixelSize:11*dial.unit
        }
    }
}
