const fs=require("fs"),crypto=require("crypto");
const SK=Buffer.from(process.argv[3]||"3fb0516029e7c5a864512092b14ab69d2a4b8cdd5502d3f06e04a6c5d9651254","hex");
const rows=fs.readFileSync(process.argv[2],"utf8").split("\n").filter(x=>x.trim()).map(l=>l.split("\t"));
function dec(ct){const d=crypto.createDecipheriv("aes-256-ecb",SK,null);d.setAutoPadding(false);return Buffer.concat([d.update(ct),d.final()]);}
const hx=b=>b.toString("hex").match(/../g).join(" ");

const ev=[];
for(const r of rows){
  const h=r[2]; if(!h) continue;
  const b=Buffer.from(h,"hex");
  if(b.length<3) continue;
  const hdr=b.readUInt16BE(0);
  const t=Number(r[1]), fn=Number(r[0]);
  if(!(hdr&0x8000)){ ev.push({t,fn,dir:"?",plain:hx(b.subarray(2))}); continue; }
  const len=hdr&0x7fff, ct=b.subarray(2,2+len);
  if(ct.length!==len||len===0||len%16) continue;
  const p=dec(ct);
  const be=p.readUInt16BE(0), le=p.readUInt16LE(0);
  let dir="rep", body=p.subarray(2,2+le);
  if(be>=1&&be<=p.length-3){
    const bd=p.subarray(2,2+be), pad=p.subarray(2+be);
    const sum=(p[0]+p[1]+bd.reduce((a,c)=>a+c,0))&0xff;
    if(pad.subarray(0,Math.max(0,pad.length-1)).every(x=>x===0)&&(pad[pad.length-1]??0)===sum){
      dir="req"; body=bd;
    }
  }
  ev.push({t,fn,dir,body:hx(body)});
}

// collapse repeated identical requests (the idle poll loop)
const out=[]; let lastReq=null, run=0;
for(const e of ev){
  if(e.dir==="req"){
    if(lastReq&&lastReq.body===e.body){run++;continue;}
    if(lastReq&&run>1) lastReq.repeat=run;
    lastReq=e; out.push(e); run=1; continue;
  }
  if(lastReq&&run>1) lastReq.repeat=run;
  lastReq=null; out.push(e);
}
if(lastReq&&run>1) lastReq.repeat=run;

for(const e of out){
  const tag=e.dir==="req"?"  ->":e.dir==="rep"?"<-  ":"??  ";
  console.log(String(e.fn).padStart(5),e.t.toFixed(2).padStart(9),tag,(e.body||e.plain||"")+(e.repeat?`   (x${e.repeat})`:""));
}
