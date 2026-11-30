"""Interactive HTML report from results/<run>/rows.jsonl (single self-contained file, no CDN).
Usage: uv run scripts/report.py results/<run>   -> results/<run>/report.html
Hover a point for encoder/speed/quality/numbers, click a legend entry to hide/show it,
pick dataset / profile / one image (or the mean) at the top."""

from __future__ import annotations

import json
import pathlib
import sys

run = pathlib.Path(sys.argv[1])
rows = [json.loads(r) for r in (run / "rows.jsonl").read_text().splitlines() if r]
rows = [r for r in rows if not r["error"]]
meta = run / "meta.json"
meta = json.loads(meta.read_text()) if meta.exists() else {}
keep = "dataset image profile encoder speed depth quality w h bytes bpp enc_ms_med dec_ms ssim2 butteraugli_max butteraugli_3n psnr_y dispatch".split()  # ruff: ignore[line-too-long]
data = [{k: r.get(k) for k in keep} for r in rows]

HTML = r"""<!doctype html><meta charset=utf-8><title>__TITLE__</title>
<style>
:root{--fg:#1d2433;--mut:#6b7385;--line:#e6e8ee;--bg:#f6f7fa}
*{box-sizing:border-box}
body{font:14px/1.45 system-ui,sans-serif;margin:0;color:var(--fg);background:var(--bg)}
header{padding:14px 24px;background:#fff;border-bottom:1px solid var(--line)}
h1{font-size:18px;margin:0 0 2px}#meta{color:var(--mut);font-size:12px}
main{display:grid;grid-template-columns:260px 1fr;gap:20px;padding:20px 24px;max-width:1500px;margin:auto}
aside{background:#fff;border:1px solid var(--line);border-radius:10px;padding:14px;align-self:start;position:sticky;top:12px}
aside label{display:block;font-size:11px;text-transform:uppercase;letter-spacing:.04em;color:var(--mut);margin:10px 0 3px}
aside select{width:100%;font:inherit;padding:4px}
.chk{display:block!important;text-transform:none!important;letter-spacing:0!important;font-size:13px!important;color:var(--fg)!important;margin:8px 0 0!important}
#legend div{display:flex;align-items:center;gap:7px;padding:3px 4px;border-radius:5px;cursor:pointer;font-size:13px;user-select:none}
#legend div:hover{background:var(--bg)}#legend .fam{font-weight:600;margin-top:6px}#legend .sp{padding-left:16px}#legend i{width:12px;height:12px;border-radius:3px;flex:none}
.off{opacity:.3}.card{background:#fff;border:1px solid var(--line);border-radius:10px;padding:14px;margin-bottom:16px}
.tabs{display:flex;gap:6px;flex-wrap:wrap;margin-bottom:8px}
.tabs button{font:inherit;border:1px solid var(--line);background:#fff;border-radius:16px;padding:4px 12px;cursor:pointer}
.tabs button.on{background:var(--fg);color:#fff;border-color:var(--fg)}
.hint{color:var(--mut);font-size:12px;margin:2px 0 6px}
svg text{font-size:11px;fill:var(--mut)}.grid{stroke:var(--line)}
table{border-collapse:collapse;width:100%;font-variant-numeric:tabular-nums}
th,td{padding:5px 10px;border-bottom:1px solid var(--line);text-align:right}th:first-child,td:first-child{text-align:left}
th{font-size:11px;text-transform:uppercase;letter-spacing:.04em;color:var(--mut)}
.good{color:#0a7a3c;font-weight:600}.bad{color:#b3261e}
#tip{position:fixed;pointer-events:none;background:#1d2433;color:#fff;padding:8px 10px;border-radius:6px;font-size:12px;display:none;white-space:pre;line-height:1.5;z-index:9}
</style>
<header><h1>__TITLE__</h1><div id=meta></div></header>
<main><aside>
<label>Dataset</label><select id=ds></select><label>Profile</label><select id=pr></select><label>Image</label><select id=im></select>
<label class=chk><input type=checkbox id=lines> connect points</label>
<label class=chk><input type=checkbox id=pareto checked> pareto line (dotted, frontier points haloed)</label>
<label>Equal-quality guide (value on y-axis, RD tabs)</label><input id=iso placeholder="e.g. 80 (ssim2)" style="width:100%;font:inherit;padding:4px">
<label>Anchor (BD-rate tab and size tables)</label><select id=bdb></select>
<label>Series (click a speed, or an encoder for all its speeds)</label><div id=legend></div></aside>
<section>
<div class=card><div class=tabs id=tabs></div><div class=hint id=hint></div><div id=chart></div></div>
<div class=card><b>Size at equal quality (BD-rate)</b>
<div class=hint>Average file size vs the baseline over the quality range both series cover, interpolated on log bpp. Negative = smaller files than the baseline. Not shown when ranges do not overlap.</div>
<label>Quality metric <select id=bdm></select></label>
<div class=hint id=bdnote></div><table id=bd></table></div>
<div class=card><b>File size at fixed quality</b><div class=hint>Interpolated bpp each series needs to reach the target (blank = not reached). Lower is better.</div>
<label>Metric <select id=tm></select></label> <label style="margin-left:12px">Targets <input id=tt size=22></label><table id=tgt></table></div>
</section></main><div id=tip></div>
<script>
const D=__DATA__, M=__META__;
const COL=["#2f6fed","#e4572e","#17a398","#f2a900","#8e5ec9","#7a5c3e","#d6458f","#4fb0c6","#9aa31a","#6b7385"];
const CH=[
 ["bpp","ssim2",1,"SSIMULACRA2","top-left is best"],
 ["bpp","butteraugli_max",0,"Butteraugli max","bottom-left is best"],
 ["bpp","butteraugli_3n",0,"Butteraugli 3-norm","bottom-left is best"],
 ["bpp","psnr_y",1,"PSNR-Y","top-left is best (manga only)"],
 ["bpp","ssim2",1,"RD curves (equal-quality)","smooth curves; dashed line = equal-quality comparison; ringed markers show the bpp each series needs there. Up-left is best.",1],
 ["bd","",0,"BD-rate vs anchor","size saved/added at equal quality, relative to the anchor series (pick the anchor in the sidebar and the metric in the BD-rate card below; default libaom (avifenc))"],
 ["ssim2","enc_s",0,"Encode time vs quality","bottom-right is best"],
 ["bpp","enc_s",0,"Encode time vs size","bottom-left is best"],
 ["ssim2","dec_s",0,"Decode time vs quality","bottom-right is best"],
 ["enc_s","bpp",0,"Speed: size vs time","one line per encoder and quality (dashed for the higher qualities), one point per speed, labelled with the speed and its quality; each label also gives the ssim2 reached, because tiers can land at different quality for the same setting. Left is faster, down is smaller files.",0,1],
 ["bpp","ssim2",1,"Speed: quality vs size","one line per encoder and quality (dashed for the higher qualities), one point per speed, labelled with the speed and its quality; each label also gives that speed's encode time. Same axes as the RD tabs: up-left is best. A horizontal run means those speeds reach the same quality at different sizes.",0,1]];
const QM={ssim2:[1,"SSIMULACRA2"],butteraugli_max:[0,"Butteraugli max"],butteraugli_3n:[0,"Butteraugli 3-norm"],psnr_y:[1,"PSNR-Y"]};
const LOGY=new Set(["enc_s","dec_s"]),LABEL={bpp:"bits per pixel (log)",ssim2:"SSIMULACRA2",enc_s:"encode time, seconds (log)",dec_s:"decode time, seconds (log)",butteraugli_max:"butteraugli max",butteraugli_3n:"butteraugli 3-norm",psnr_y:"PSNR-Y dB"};
for(const r of D){const mp=r.w*r.h/1e6;r.enc_spmp=r.enc_ms_med/1e3/mp;r.dec_spmp=r.dec_ms==null?null:r.dec_ms/1e3/mp;r.enc_s=r.enc_ms_med/1e3;r.dec_s=r.dec_ms==null?null:r.dec_ms/1e3}
const $=id=>document.getElementById(id),uniq=a=>[...new Set(a)].sort(),mean=a=>a.reduce((s,x)=>s+x,0)/a.length;
const spd=r=>(isFinite(+r.speed)?"s":"")+r.speed;
const sk=r=>`${r.encoder} ${spd(r)}`+(r.depth&&r.depth!=8?` ${r.depth}bit`:"");
const hidden=new Set(),colors={},famCol={};let cur=0,auto=0;
const famOf=r=>r.encoder+(r.depth&&r.depth!=8?` ${r.depth}bit`:""); // one colour per encoder, one shade per speed
const isSweep=S=>S.length>0&&S.every(s=>s.pts.length<2); // one quality per series: a speed sweep, no quality range to average over
const ratio=(s,base,m)=>{const p=s.pts[0],q=base.pts[0],a=val(p,"bpp"),b=val(q,"bpp"),x=val(p,m),y=val(q,m);return a>0&&b>0?{pct:(a/b-1)*100,dq:x!=null&&y!=null?x-y:null}:null}; // size vs the anchor at the same quality setting
const shade=(c,k,n)=>n<2?c:`color-mix(in srgb,${c} ${100-Math.round(55*k/(n-1))}%,white)`;
const rank=new Map();D.forEach((r,i)=>{const n=sk(r);if(!rank.has(n))rank.set(n,i)}); // speed names keep the order they were run in
const fill=(sel,vals,first)=>{const v=sel.value;sel.innerHTML=(first?`<option value="">${first}</option>`:"")+vals.map(x=>`<option>${x}</option>`).join("");if(vals.map(String).includes(v))sel.value=v};
fill($("ds"),uniq(D.map(r=>r.dataset)));
fill($("bdm"),Object.keys(QM));fill($("tm"),Object.keys(QM));$("tt").value="60, 70, 80, 85, 90";
$("tabs").innerHTML=CH.map((c,i)=>`<button data-i=${i}>${c[3]}</button>`).join("");
$("tabs").onclick=e=>{if(e.target.dataset.i!=null){cur=+e.target.dataset.i;draw()}};
function onDs(){fill($("pr"),uniq(D.filter(r=>r.dataset==$("ds").value).map(r=>r.profile)));onPr()}
function onPr(){fill($("im"),uniq(D.filter(r=>r.dataset==$("ds").value&&r.profile==$("pr").value).map(r=>r.image)),"mean of all images");draw()}
$("ds").onchange=onDs;$("pr").onchange=onPr;
for(const id of ["im","lines","pareto","bdm","tm","tt","iso"])$(id).onchange=draw;$("bdb").onchange=()=>{$("bdb").dataset.u=1;draw()};
const dsp=uniq(D.map(r=>r.dispatch).filter(x=>x!=null)),thr=M.threads_total??M.threads;
$("meta").textContent=[M.cpu,thr!=null&&"threads "+thr,dsp.length&&"dispatch "+dsp.join("/"),dsp.some(x=>x>1)&&"timings NOT clean",M.avifdec].filter(Boolean).join(" · ");
function series(){
 const rs=D.filter(r=>r.dataset==$("ds").value&&r.profile==$("pr").value&&(!$("im").value||r.image==$("im").value));
 const S={},info={};for(const r of rs){const n=sk(r);info[n]??={fam:famOf(r),sp:spd(r),num:+r.speed};((S[n]??={})[r.quality]??=[]).push(r)}
 const bySpeed=(a,b)=>a.fam!=b.fam?(a.fam<b.fam?-1:1):(isFinite(a.num)&&isFinite(b.num)?a.num-b.num:rank.get(a.name)-rank.get(b.name));
 return Object.entries(S).map(([name,byq])=>({name,...info[name],pts:Object.entries(byq).map(([q,it])=>({q:+q,n:it.length,it})).sort((a,b)=>a.q-b.q)})).sort(bySpeed);
}
const val=(p,k)=>{const v=p.it.map(r=>r[k]).filter(x=>x!=null);return v.length?mean(v):null};
function interp(pts,x){ // pts sorted by x asc, piecewise linear
 for(let i=1;i<pts.length;i++)if(x>=pts[i-1][0]&&x<=pts[i][0]){const t=(x-pts[i-1][0])/((pts[i][0]-pts[i-1][0])||1);return pts[i-1][1]+t*(pts[i][1]-pts[i-1][1])}return null}
function curve(s,m){ // [metric, ln bpp] sorted by metric
 const c=s.pts.map(p=>[val(p,m),val(p,"bpp")]).filter(a=>a[0]!=null&&a[1]>0).map(a=>[a[0],Math.log(a[1])]).sort((a,b)=>a[0]-b[0]);return c}
function bdrate(s,base,m){const c=curve(s,m),cb=curve(base,m);if(c.length<2||cb.length<2)return null;
 const lo=Math.max(c[0][0],cb[0][0]),hi=Math.min(c.at(-1)[0],cb.at(-1)[0]);if(!(hi>lo))return null;
 let d=0;for(let i=0;i<64;i++){const x=lo+(hi-lo)*i/63;d+=interp(c,x)-interp(cb,x)}return{pct:(Math.exp(d/64)-1)*100,lo,hi}}
function draw(){
 const S=series(),F=[...new Set(S.map(s=>s.fam))],mem=f=>S.filter(s=>s.fam==f);
 for(const s of S){const m=mem(s.fam);famCol[s.fam]=COL[F.indexOf(s.fam)%COL.length];colors[s.name]=shade(famCol[s.fam],m.indexOf(s),m.length)}
 if(!auto){auto=1;if(S.length&&S.every(s=>s.pts.length<2))cur=CH.length-1} // a speed sweep has one quality, so a quality curve would be dots
 $("legend").innerHTML=F.map((f,i)=>`<div class="fam ${mem(f).every(s=>hidden.has(s.name))?"off":""}" data-f=${i}><i style="background:${COL[i%COL.length]}"></i>${f}</div>`+mem(f).map(s=>`<div class="sp ${hidden.has(s.name)?"off":""}" data-n="${s.name}"><i style="background:${colors[s.name]}"></i>${s.sp}</div>`).join("")).join("");
 $("legend").querySelectorAll(".sp").forEach(e=>e.onclick=()=>{hidden.has(e.dataset.n)?hidden.delete(e.dataset.n):hidden.add(e.dataset.n);draw()});
 $("legend").querySelectorAll(".fam").forEach(e=>e.onclick=()=>{const m=mem(F[+e.dataset.f]),off=m.every(s=>hidden.has(s.name));m.forEach(s=>off?hidden.delete(s.name):hidden.add(s.name));draw()}); // click a family to hide or show all its speeds
 [...$("tabs").children].forEach((b,i)=>b.classList.toggle("on",i==cur));
 tables(S);chart(S.filter(s=>!hidden.has(s.name)));
}
function chart(S){
 const [xk,yk,hib,title,hint,clean,speed]=CH[cur];
 if(xk=="bd"){$("hint").textContent=hint;
  const m=$("bdm").value||"ssim2",base=S.find(s=>s.name==$("bdb").value),sw=isSweep(S);
  if(sw)$("hint").textContent=hint+" · this run has one quality per series, so each bar is the size relative to the anchor at the same quality setting and the label gives the quality difference: read the two together, it is not an equal-quality comparison";
  const rows=base?S.filter(s=>s!==base).map(s=>({s,b:sw?ratio(s,base,m):bdrate(s,base,m)})).filter(r=>r.b).sort((a,b)=>a.b.pct-b.b.pct):[];
  if(!rows.length){$("chart").innerHTML="<div class=hint>nothing to compare: pick a visible anchor in the sidebar (series need an overlapping quality range unless the run has one quality per series)</div>";return}
  const mx=Math.max(10,...rows.map(r=>Math.abs(r.b.pct))),W=980,L=190,rh=32,H=rows.length*rh+50,cx=L+(W-L-40)/2,sc=(W-L-120)/2/mx;
  let g=`<line x1=${cx} x2=${cx} y1=0 y2=${H-30} stroke="#1d2433"></line><text x=${cx} y=${H-14} text-anchor=middle style="font-size:12px">0% = same size as ${base.name}${sw?"":" at equal "+QM[m][1]}  ·  ← smaller files   |   bigger files →</text>`;
  rows.forEach((r,i)=>{const y=i*rh+6,w=Math.abs(r.b.pct)*sc,neg=r.b.pct<0;
   g+=`<text x=${L-8} y=${y+18} text-anchor=end style="fill:#1d2433;font-size:12px">${r.s.name}</text><rect x=${neg?cx-w:cx} y=${y+3} width=${w} height=22 rx=3 fill="${colors[r.s.name]}"></rect><text x=${neg?cx-w-6:cx+w+6} y=${y+18} text-anchor=${neg?"end":"start"} style="fill:#1d2433;font-size:12px">${r.b.pct>0?"+":""}${r.b.pct.toFixed(1)}%${r.b.dq!=null?`  ·  ${QM[m][1]} ${r.b.dq>0?"+":""}${r.b.dq.toFixed(2)}`:""}</text>`});
  $("chart").innerHTML=`<svg width=100% viewBox="0 0 ${W} ${H}">${g}</svg>`;return}
 $("hint").textContent=hint+" · hover a point for details";
 const ok=a=>a&&a.x!=null&&a.y!=null&&a.x>0&&(!LOGY.has(yk)||a.y>0);
 // A speed sweep has one quality, so every series is a single point and the line that means something joins an encoder's
 // speeds. The speed tabs always work that way (at the quality picked on the left); the other tabs do it when the run is a sweep.
 const sweep=speed||(S.length>0&&S.every(s=>s.pts.length<2));
 const fams=[...new Set(S.map(s=>s.fam))];
 const byQuality=f=>{const m=S.filter(s=>s.fam==f);return [...new Set(m.flatMap(s=>s.pts.map(p=>p.q)))].sort((a,b)=>a-b).map((q,k)=>m.map(s=>{const p=s.pts.find(p=>p.q==q);return p&&{s:s.name,f,sp:s.sp,p,q,k,x:val(p,xk),y:val(p,yk)}}).filter(ok))}; // speed order within a line
 const pts=speed?fams.flatMap(byQuality):sweep?fams.map(f=>S.filter(s=>s.fam==f).map(s=>({s:s.name,f,sp:s.sp,p:s.pts[0],x:val(s.pts[0],xk),y:val(s.pts[0],yk)})).filter(ok)):S.map(s=>s.pts.map(p=>({s:s.name,p,x:val(p,xk),y:val(p,yk)})).filter(ok));
 const all=pts.flat();if(!all.length){$("chart").innerHTML="<div class=hint>no data</div>";return}
 const PO=$("pareto").checked&&!clean&&!speed&&!(xk=="bpp"&&yk.endsWith("_s")); // size-vs-time ignores quality, so a frontier there rewards worse encodes
 const sx=xk=="ssim2"?1:-1,sy=hib?1:-1;
 for(const a of all)a.front=!all.some(b=>b!==a&&sx*b.x>=sx*a.x&&sy*b.y>=sy*a.y&&(sx*b.x>sx*a.x||sy*b.y>sy*a.y));
 const W=980,H=520,L=64,R=16,T=10,B=54,ly=LOGY.has(yk);
 const xs=all.map(a=>a.x),ys=all.map(a=>a.y);
 let xlo=Math.min(...xs),xhi=Math.max(...xs),ylo=Math.min(...ys),yhi=Math.max(...ys);
 const pad=(lo,hi,lg)=>lg?[lo/1.08,hi*1.08]:[lo-(hi-lo)*.05||lo-1,hi+(hi-lo)*.05||hi+1];
 [xlo,xhi]=pad(xlo,xhi,true);const y0=ylo;[ylo,yhi]=pad(ylo,yhi,ly);if(!ly&&y0>=0)ylo=Math.max(ylo,0);
 const f=(v,lo,hi,a,b,lg)=>lg?a+(Math.log(v)-Math.log(lo))/(Math.log(hi)-Math.log(lo))*(b-a):a+(v-lo)/(hi-lo)*(b-a);
 const X=v=>f(v,xlo,xhi,L,W-R,true),Y=v=>f(v,ylo,yhi,H-B,T,ly);
 const tk=(lo,hi,lg)=>{if(lg){const o=[];for(let e=Math.floor(Math.log10(lo));e<=Math.ceil(Math.log10(hi));e++)for(const m of [1,1.5,2,3,5,7])o.push(+(m*10**e).toPrecision(2));return o.filter(v=>v>=lo&&v<=hi)}return Array.from({length:7},(_,i)=>lo+(hi-lo)*i/6)};
 const fm=v=>+v.toPrecision(3);let g="";
 for(const v of tk(xlo,xhi,true))g+=`<line class=grid x1=${X(v)} x2=${X(v)} y1=${T} y2=${H-B}></line><text x=${X(v)} y=${H-B+15} text-anchor=middle>${fm(v)}</text>`;
 for(const v of tk(ylo,yhi,ly))g+=`<line class=grid y1=${Y(v)} y2=${Y(v)} x1=${L} x2=${W-R}></line><text x=${L-6} y=${Y(v)+4} text-anchor=end>${fm(v)}</text>`;
 g+=`<text x=${(L+W-R)/2} y=${H-12} text-anchor=middle style="font-size:12px">${LABEL[xk]} ${xk=="bpp"?"← smaller files":xk=="ssim2"?"→ higher = better":"← faster"}</text><text transform="translate(14 ${H/2}) rotate(-90)" text-anchor=middle style="font-size:12px">${LABEL[yk]} ${hib?"↑ higher = better":"↓ lower = better"}</text>`;
 if(PO){const fr=all.filter(a=>a.front).sort((a,b)=>a.x-b.x);if(fr.length>1)g+=`<polyline fill=none stroke="#222" stroke-width=2.5 stroke-dasharray="1 6" stroke-linecap=round pointer-events=none points="${fr.map(a=>X(a.x)+","+Y(a.y)).join(" ")}"></polyline>`;for(const a of fr)g+=`<circle cx=${X(a.x)} cy=${Y(a.y)} r=11 fill="#8a93a6" opacity=.4 pointer-events=none></circle>`}
 let gv=parseFloat($("iso").value);
 if(clean&&isNaN(gv)&&pts.every(l=>l.length)){const lo=Math.max(...pts.map(l=>Math.min(...l.map(a=>a.y)))),hi=Math.min(...pts.map(l=>Math.max(...l.map(a=>a.y))));if(hi>lo)gv=Math.round((lo+hi)/2/5)*5||(lo+hi)/2}
 const smooth=l=>{if(l.length<3)return"M"+l.map(a=>X(a.x)+","+Y(a.y)).join("L");let d=`M${X(l[0].x)},${Y(l[0].y)}`;for(let i=0;i<l.length-1;i++){const p0=l[i-1]||l[i],p1=l[i],p2=l[i+1],p3=l[i+2]||p2,t=.18;d+=`C${X(p1.x)+(X(p2.x)-X(p0.x))*t},${Y(p1.y)+(Y(p2.y)-Y(p0.y))*t} ${X(p2.x)-(X(p3.x)-X(p1.x))*t},${Y(p2.y)-(Y(p3.y)-Y(p1.y))*t} ${X(p2.x)},${Y(p2.y)}`}return d};
 if(QM[yk]&&xk=="bpp"&&!isNaN(gv)&&gv>=ylo&&gv<=yhi){g+=`<line x1=${L} x2=${W-R} y1=${Y(gv)} y2=${Y(gv)} stroke="#1d2433" stroke-dasharray="6 4" opacity=.6></line><text x=${W-R-4} y=${Y(gv)-5} text-anchor=end style="fill:#1d2433;font-size:11px">${clean?"Equal quality comparison":"equal quality"}: ${yk} = ${gv}</text>`;
  S.forEach(s=>{const c=curve(s,yk),v=interp(c,gv);if(v==null)return;const bx=Math.exp(v);if(bx<xlo||bx>xhi)return;
   g+=`<line x1=${X(bx)} x2=${X(bx)} y1=${Y(gv)} y2=${H-B} stroke="${colors[s.name]}" stroke-dasharray="3 3"></line><circle cx=${X(bx)} cy=${Y(gv)} r=6 fill="none" stroke="${colors[s.name]}" stroke-width=2.5></circle><text x=${X(bx)} y=${H-B-6} text-anchor=middle style="fill:${colors[s.name]};font-size:11px;font-weight:600;paint-order:stroke;stroke:#fff;stroke-width:3px">${bx.toFixed(2)}</text>`})}
const lab=[];
 for(const l of pts){if(!l.length)continue;const col=sweep?famCol[l[0].f]:colors[l[0].s];
  if(speed||(sweep&&!clean&&$("lines").checked))g+=`<polyline fill=none stroke="${col}" stroke-width=2.5 opacity=.85 ${speed&&l[0].k?`stroke-dasharray="${["","7 4","2 4","9 4 2 4"][l[0].k%4]}"`:""} points="${l.map(a=>X(a.x)+","+Y(a.y)).join(" ")}"></polyline>`;
  if(clean)g+=`<path fill=none stroke="${col}" stroke-width=3.5 stroke-linecap=round d="${smooth(l)}"></path>`;else if($("lines").checked&&!sweep)g+=`<polyline fill=none stroke="${col}" stroke-width=2 opacity=.85 points="${l.map(a=>X(a.x)+","+Y(a.y)).join(" ")}"></polyline>`;
  for(const a of l){g+=`<circle class=pt cx=${X(a.x)} cy=${Y(a.y)} r=${clean?3:sweep?5.5:4.5} fill="${sweep?colors[a.s]:col}" stroke="${sweep?col:"#fff"}" stroke-width=${sweep?2:1.5}></circle>`;
   if(speed){ // the axis the chart does not show rides in the label: ssim2 on the size-vs-time tab, encode time on the quality-vs-size tab
    const o=yk=="bpp"?`ssim2 ${+val(a.p,"ssim2").toPrecision(3)}`:`${+val(a.p,"enc_s").toPrecision(2)} s`,t=`${a.sp} q${a.q} · ${o}`,w=t.length*5.6,x=X(a.x)+8,y=Y(a.y)-7,bx=[x,y-11,x+w,y+3];
    if(x+w<W&&!lab.some(q=>bx[0]<q[2]+3&&bx[2]>q[0]-3&&bx[1]<q[3]+2&&bx[3]>q[1]-2)){lab.push(bx);g+=`<text x=${x} y=${y} style="fill:#1d2433;font-size:11px;paint-order:stroke;stroke:#fff;stroke-width:3px" pointer-events=none>${t}</text>`}}}}
 if(PO){const placed=[];for(const a of all.filter(a=>a.front).sort((a,b)=>a.x-b.x)){
  const t=`${a.s} q${a.p.q}`,w=t.length*6,x=X(a.x)+9,y=Y(a.y)-10,bx=[x,y-11,x+w,y+3];
  if(x+w>W||placed.some(o=>bx[0]<o[2]+4&&bx[2]>o[0]-4&&bx[1]<o[3]+2&&bx[3]>o[1]-2))continue;
  placed.push(bx);g+=`<text x=${x} y=${y} style="fill:#1d2433;font-size:11px;paint-order:stroke;stroke:#fff;stroke-width:3px;stroke-linejoin:round" pointer-events=none>${t}</text>`}}
 $("chart").innerHTML=`<svg width=100% viewBox="0 0 ${W} ${H}">${g}</svg>`;
 const flat=pts.flat();
 $("chart").querySelectorAll(".pt").forEach((d,i)=>{const a=flat[i],p=a.p;
  d.onmousemove=e=>{const t=$("tip"),v=k=>{const x=val(p,k);return x==null?"-":+x.toPrecision(4)};
   t.style.display="block";t.style.left=Math.min(e.clientX+14,innerWidth-300)+"px";t.style.top=e.clientY+14+"px";
   t.textContent=`${a.s}  ·  q${p.q}${a.front&&PO?"   ★ pareto":""}\n${p.n>1?p.n+" images (mean)":p.it[0].image}\nsize  ${v("bpp")} bpp  (${Math.round(val(p,"bytes"))} B)\nssim2 ${v("ssim2")}   psnr-y ${v("psnr_y")}\nbutteraugli  max ${v("butteraugli_max")}  3n ${v("butteraugli_3n")}\nencode ${v("enc_s")} s   decode ${v("dec_s")} s  (${v("enc_spmp")} / ${v("dec_spmp")} s/MP)`;d.setAttribute("r",7.5)};
  d.onmouseleave=()=>{$("tip").style.display="none";d.setAttribute("r",clean?3:4.5)}});
}
function tables(S){
 fill($("bdb"),S.map(s=>s.name));if(!$("bdb").dataset.u){const a=S.find(s=>s.name.startsWith("libaom (avifenc) s6"))||S.find(s=>s.name.startsWith("libaom (avifenc)"));if(a)$("bdb").value=a.name}
 const m=$("bdm").value||"ssim2",hib=QM[m][0],base=S.find(s=>s.name==$("bdb").value)||S[0];
 if(!base){$("bd").innerHTML="";$("tgt").innerHTML="";return}
 const sw=isSweep(S);
 $("bdnote").textContent=sw?"This run has one quality per series, so each row is the size relative to the anchor at the same quality setting, with the quality difference next to it. It is not an equal-quality BD-rate: add more qualities to the sweep for that.":"";
 let h=`<tr><th>series<th>size vs baseline<th>${sw?QM[m][1]+" vs baseline":"quality range compared"}<th>encode s/MP<th>decode s/MP</tr>`;
 for(const s of S){
  let cell="n/a",rng="";
  if(s===base)cell="baseline";
  else{const b=sw?ratio(s,base,m):bdrate(s,base,m);if(b){cell=`<span class="${b.pct<0?"good":"bad"}">${b.pct>0?"+":""}${b.pct.toFixed(1)}%</span>`;rng=sw?(b.dq==null?"":`${b.dq>0?"+":""}${b.dq.toFixed(2)}`):`${fm(b.lo)} – ${fm(b.hi)}`}}
  const t=k=>{const v=s.pts.map(p=>val(p,k)).filter(x=>x!=null);return v.length?+mean(v).toPrecision(3):"-"};
  h+=`<tr><td><i style="display:inline-block;width:10px;height:10px;border-radius:2px;background:${colors[s.name]};margin-right:6px"></i>${s.name}<td>${cell}<td>${rng}<td>${t("enc_spmp")}<td>${t("dec_spmp")}</tr>`}
 $("bd").innerHTML=h;
 const tm=$("tm").value||"ssim2",ts=$("tt").value.split(/[ ,]+/).map(Number).filter(x=>!isNaN(x)&&x!=0);
 let g="<tr><th>series"+ts.map(t=>`<th>${QM[tm][1]} ${t}`).join("")+"</tr>";
 for(const s of S){const c=curve(s,tm);g+=`<tr><td>${s.name}`+ts.map(t=>{const v=interp(c,t);return `<td>${v==null?"":(Math.exp(v)).toFixed(3)}`}).join("")+"</tr>"}
 $("tgt").innerHTML=g;
}
const fm=v=>+v.toPrecision(3);
onDs();
</script>"""  # ruff: ignore[ambiguous-unicode-character-string, line-too-long]
# bytes is not in `keep` mean path above; it is, via val(p,"bytes")
out = (
    HTML
    .replace("__TITLE__", f"AVIF bench: {run.name}")
    .replace("__DATA__", json.dumps(data, separators=(",", ":")))
    .replace("__META__", json.dumps(meta))
)
(run / "report.html").write_text(out)
print("wrote", run / "report.html", f"({len(data)} rows)")
