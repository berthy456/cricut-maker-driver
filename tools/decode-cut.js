const fs=require("fs"),crypto=require("crypto");
const SK=Buffer.from(process.argv[3]||"3fb0516029e7c5a864512092b14ab69d2a4b8cdd5502d3f06e04a6c5d9651254","hex");
const rows=fs.readFileSync(process.argv[2],"utf8").split("\n").filter(x=>x.trim()).map(l=>l.split("\t"));
function dec(ct){const d=crypto.createDecipheriv("aes-256-ecb",SK,null);d.setAutoPadding(false);return Buffer.concat([d.update(ct),d.final()]);}
const out=[];
for(const r of rows){
  const h=r[2]; if(!h) continue;
  const b=Buffer.from(h,"hex");
  if(b.length<3) continue;
  const hdr=b.readUInt16BE(0);
  if(!(hdr&0x8000)) continue;
  const len=hdr&0x7fff;
  const ct=b.subarray(2,2+len);
  if(ct.length!==len||len===0||len%16) continue;
  const p=dec(ct);
  out.push({t:Number(r[1]),fn:r[0],p});
}
console.log("encrypted blocks:",out.length);
const reqs=[],reps=[];
for(const o of out){
  const p=o.p, len=p.readUInt16BE(0);
  if(len>=1&&len<=p.length-3){
    const body=p.subarray(2,2+len), pad=p.subarray(2+len);
    if(pad.subarray(0,Math.max(0,pad.length-1)).every(x=>x===0)){
      const cs=pad[pad.length-1]??0;
      const sum=(p[0]+p[1]+body.reduce((a,b)=>a+b,0))&0xff;
      if(cs===sum){reqs.push({...o,body});continue;}
    }
  }
  reps.push(o);
}
console.log("requests:",reqs.length,"replies:",reps.length);
const seq=[]; let prev="";
for(const q of reqs){const k=q.body.toString("hex"); if(k!==prev)seq.push(q); prev=k;}
console.log("--- request sequence (deduped runs):");
for(const q of seq) console.log(q.fn.padStart(5),q.t.toFixed(2).padStart(8),q.body.toString("hex").match(/../g).join(" "));
