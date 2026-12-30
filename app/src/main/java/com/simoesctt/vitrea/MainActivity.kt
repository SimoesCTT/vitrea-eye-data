
package com.simoesctt.vitrea
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.os.Bundle
import android.widget.*
import java.nio.ByteBuffer
import java.nio.ByteOrder
class MainActivity: Activity(){
 private lateinit var info:TextView; private lateinit var img:ImageView
 private lateinit var slider:SeekBar; private lateinit var frameLabel:TextView
 private var lastData:ByteArray?=null; private var frameCount=1
 override fun onCreate(b:Bundle?){super.onCreate(b)
  val root=LinearLayout(this);root.orientation=LinearLayout.VERTICAL;root.setPadding(32,32,32,32)
  val title=TextView(this);title.text="Vitrea — eye-data viewer";title.textSize=22f;root.addView(title)
  val sub=TextView(this);sub.text="Vendor-neutral DICOM OCT/fundus. Offline. No diagnosis.";root.addView(sub)
  val btn=Button(this);btn.text="Open DICOM file";btn.setOnClickListener{
    val i=Intent(Intent.ACTION_OPEN_DOCUMENT);i.type="*/*";startActivityForResult(i,1)};root.addView(btn)
  info=TextView(this);root.addView(info)
  frameLabel=TextView(this);frameLabel.text="B-scan 1 / 1";root.addView(frameLabel)
  slider=SeekBar(this);slider.max=0;root.addView(slider)
  slider.setOnSeekBarChangeListener(object:SeekBar.OnSeekBarChangeListener{
    override fun onProgressChanged(sb:SeekBar,progress:Int,fromUser:Boolean){
      frameLabel.text="B-scan ${progress+1} / $frameCount"
      lastData?.let{try{show(it,progress)}catch(e:Exception){info.text="Error: ${e.message}"}}}
    override fun onStartTrackingTouch(sb:SeekBar){}
    override fun onStopTrackingTouch(sb:SeekBar){}})
  img=ImageView(this);img.adjustViewBounds=true;root.addView(img)
  val scroll=ScrollView(this);scroll.addView(root);setContentView(scroll)}
 override fun onActivityResult(req:Int,res:Int,data:Intent?){super.onActivityResult(req,res,data)
  val uri=data?.data?:return
  val bytes=contentResolver.openInputStream(uri)?.readBytes()?:return
  lastData=bytes;try{show(bytes,0)}catch(e:Exception){info.text="Error: ${e.message}"}}
 private fun show(data:ByteArray,frame:Int){
  require(data.size>132 && String(data,128,4)=="DICM"){"not DICOM"}
  val bb=ByteBuffer.wrap(data).order(ByteOrder.LITTLE_ENDIAN)
  var pos=132; var rows=0;var cols=0;var bits=8;var samples=1;var modality="";var px:ByteArray?=null;var frames=1
  val longVrs=setOf("OB","OW","OF","SQ","UC","UR","UT","UN")
  while(pos+8<=data.size){
   val g=bb.getShort(pos).toInt() and 0xFFFF; val e=bb.getShort(pos+2).toInt() and 0xFFFF
   if(g==0xFFFE){pos+=8;continue}
   val vr=String(data,pos+4,2); var hdr=8; var len:Int
   if(vr in longVrs){len=bb.getInt(pos+8);hdr=12}else{len=bb.getShort(pos+6).toInt() and 0xFFFF}
   if(len<0||pos+hdr+len>data.size)break
   val v=pos+hdr
   when(g to e){
     0x0028 to 0x0010->rows=bb.getShort(v).toInt() and 0xFFFF
     0x0028 to 0x0011->cols=bb.getShort(v).toInt() and 0xFFFF
     0x0028 to 0x0100->bits=bb.getShort(v).toInt() and 0xFFFF
     0x0028 to 0x0002->samples=bb.getShort(v).toInt() and 0xFFFF
     0x0008 to 0x0060->modality=String(data,v,len).trim()
     0x0028 to 0x0008->frames=String(data,v,len).trim().toIntOrNull()?:1
     0x7FE0 to 0x0010->px=data.copyOfRange(v,v+len)
   }
   pos=v+len
  }
  frameCount=maxOf(1,frames)
  if(slider.max!=frameCount-1){slider.max=frameCount-1}
  frameLabel.text="B-scan ${frame+1} / $frameCount"
  info.text="Modality $modality  ${cols}x$rows  $bits-bit samples=$samples frames=$frameCount (uncompressed on Android; JPEG/RLE on desktop)"
  val all=px?:return; if(rows==0||cols==0)return
  val frameBytes=rows*cols*samples*(if(bits>8)2 else 1)
  val off=frame*frameBytes
  if(off+frameBytes>all.size){info.text="PixelData too short for B-scan ${frame+1} (compressed PixelData is desktop-only)";return}
  val p=all.copyOfRange(off,off+frameBytes)
  val bmp=Bitmap.createBitmap(cols,rows,Bitmap.Config.ARGB_8888)
  var lo=65535;var hi=0
  if(bits==16){for(i in 0 until rows*cols){val v=(p[2*i].toInt() and 0xFF) or ((p[2*i+1].toInt() and 0xFF) shl 8);if(v<lo)lo=v;if(v>hi)hi=v}}
  for(y in 0 until rows)for(x in 0 until cols){val i=y*cols+x
    val g=when{bits==16->{val v=(p[2*i].toInt() and 0xFF) or ((p[2*i+1].toInt() and 0xFF) shl 8);if(hi>lo)(v-lo)*255/(hi-lo)else 0}
      samples>=3->0; else->p[i].toInt() and 0xFF}
    val c=if(samples>=3 && bits==8){val r=p[3*i].toInt() and 0xFF;val gg=p[3*i+1].toInt() and 0xFF;val bb2=p[3*i+2].toInt() and 0xFF;
      (0xFF shl 24) or (r shl 16) or (gg shl 8) or bb2}else{(0xFF shl 24) or (g shl 16) or (g shl 8) or g}
    bmp.setPixel(x,y,c)}
  img.setImageBitmap(bmp)}
}
