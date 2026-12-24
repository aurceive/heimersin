const $=i=>document.getElementById(i),css=v=>getComputedStyle(document.body).getPropertyValue(v).trim();
const probe=document.createElement('i');document.body.append(probe);const col=v=>{probe.style.color=`var(${v})`;return getComputedStyle(probe).color};
const i16=s=>{const b=atob(s),a=new Int16Array(b.length/2);for(let i=0;i<a.length;i++)a[i]=b.charCodeAt(2*i)|b.charCodeAt(2*i+1)<<8;return Array.from(a,x=>x<0?null:x*10)};
const nf=x=>x==null?'—':Math.round(x).toLocaleString('ru-RU'),k1=x=>x==null?'—':(x/1000).toFixed(1).replace('.',','),k0=x=>x==null?'—':Math.round(x/1000);
const ramp=['#cce3fd','#b6d5f8','#9dc8f7','#84b9f3','#6aabf1','#519ced','#338ced','#257de0','#2370cd','#1b64be','#1757ac','#0f4a96','#0e3d7e'].map(h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)));
const shade=t=>{t=Math.max(0,Math.min(1,t))*12;const i=Math.min(11,t|0),f=t-i;return ramp[i].map((c,j)=>Math.round(c+(ramp[i+1][j]-c)*f))};
const tip=$('tip'),show=(e,t)=>{tip.textContent=t;tip.style.display='block';tip.style.left=Math.min(innerWidth-tip.offsetWidth-8,e.clientX+14)+'px';tip.style.top=Math.max(4,e.clientY-tip.offsetHeight-10)+'px'},hide=()=>tip.style.display='none';
// трёхмерный вид: поверхность по сетке или точки на стеблях
function view(id,get,yaw=.75,pitch=.55){
 const c=$(id),g=c.getContext('2d'),H=+c.getAttribute('height');let W,sp=[],drag;
 function draw(){
  const d=devicePixelRatio||1;W=c.clientWidth;c.style.height=H+'px';c.width=W*d;c.height=H*d;g.setTransform(d,0,0,d,0,0);g.clearRect(0,0,W,H);g.font='13px system-ui';
  const m=get(),S=Math.min(W*.32,H*.4),cy=Math.cos(yaw),sy=Math.sin(yaw),cp=Math.cos(pitch),spn=Math.sin(pitch);
  const P=(x,y,z)=>{const a=x*cy-y*sy,b=x*sy+y*cy;return[W/2+a*S,H*.5+b*S*spn-(z-.45)*S*1.25*cp,b]};
  const hz=v=>(v-m.lo)/(m.hi-m.lo),line=(a,b,s,w=1)=>{g.strokeStyle=s;g.lineWidth=w;g.beginPath();g.moveTo(a[0],a[1]);g.lineTo(b[0],b[1]);g.stroke()};
  const L=col('--line'),D=col('--dim'),B=col('--bg');sp=[];
  const q=[[-1,-1],[1,-1],[1,1],[-1,1]];q.forEach((p,i)=>line(P(...p,0),P(...q[(i+1)%4],0),L));
  const back=q.map(p=>[P(...p,0)[0],p]).sort((a,b)=>a[0]-b[0])[0][1];line(P(...back,0),P(...back,1),L);
  g.fillStyle=D;[0,.5,1].forEach(t=>{const p=P(...back,t);g.textAlign='right';g.fillText(k0(m.lo+t*(m.hi-m.lo)),p[0]-6,p[1]+4)});
  const near=(ax)=>{const s=[-1,1].sort((a,b)=>P(...(ax?[b,0]:[0,b]),0)[2]-P(...(ax?[a,0]:[0,a]),0)[2])[0];return s};
  if(m.x){const s=near(0),r=near(1);g.textAlign='center';
   m.x.forEach((t,i)=>{if(t==='')return;const p=P(-1+2*i/(m.x.length-1),s*1.12,0);g.fillText(t,p[0],p[1]+4)});m.y.forEach((t,i)=>{if(t==='')return;const p=P(r*1.12,-1+2*i/(m.y.length-1),0);g.fillText(t,p[0],p[1]+4)});
   g.fillStyle=col('--ink');const n=[[P(0,s,0)[0],m.xn],[P(r,0,0)[0],m.yn]].sort((a,b)=>a[0]-b[0]);g.textAlign='left';g.fillText(n[0][1],2,H-8);g.textAlign='right';g.fillText(n[1][1],W-2,H-8)}
  if(m.z){const n=m.x.length,k=m.y.length,V=(i,j)=>P(-1+2*i/(n-1),-1+2*j/(k-1),Math.max(0,hz(m.z[i][j]??m.lo))),Q=[];
   for(let i=0;i<n-1;i++)for(let j=0;j<k-1;j++){const v=[[i,j],[i+1,j],[i+1,j+1],[i,j+1]],p=v.map(a=>V(...a));Q.push([p.reduce((s,a)=>s+a[2],0),p,v.reduce((s,a)=>s+(m.z[a[0]][a[1]]??m.lo),0)/4])}
   Q.sort((a,b)=>a[0]-b[0]);const fine=n>30;for(const[,p,v]of Q){const f=`rgb(${shade(hz(v))})`;g.beginPath();p.forEach((a,i)=>i?g.lineTo(a[0],a[1]):g.moveTo(a[0],a[1]));g.closePath();g.fillStyle=f;g.fill();g.strokeStyle=fine?f:B;g.lineWidth=fine?.6:1;g.stroke()}
   let b;for(let i=0;i<n;i++)for(let j=0;j<k;j++)if(m.z[i][j]!=null){const p=V(i,j);sp.push([p[0],p[1],m.tip(i,j)]);if(!b||m.z[i][j]>b[1])b=[p,m.z[i][j]]}
   if(m.mark){const p=V(...m.mark);b=[p,m.z[m.mark[0]][m.mark[1]]]}
   if(b)dot(b[0],7,col('--hot'),B,k1(b[1])+' т.')}
  if(m.pts){m.pts.map(p=>[P(p[0],p[1],0),P(p[0],p[1],hz(p[2])),p]).sort((a,b)=>a[0][2]-b[0][2]).forEach(([a,b,p])=>{line(a,b,`rgba(${shade(hz(p[2]))},.55)`,1.5);dot(b,p[4]?8:5,p[4]?col('--hot'):`rgb(${shade(hz(p[2]))})`,B,p[4]?'рекорд':'');sp.push([b[0],b[1],p[3]])})}
 }
 function dot(p,r,f,ring,t){g.beginPath();g.arc(p[0],p[1],r,0,7);g.fillStyle=f;g.fill();g.strokeStyle=ring;g.lineWidth=2;g.stroke();if(t){g.textAlign='center';g.font='600 14px system-ui';g.lineWidth=4;g.strokeStyle=ring;g.strokeText(t,p[0],p[1]-13);g.fillStyle=col('--ink');g.fillText(t,p[0],p[1]-13);g.font='13px system-ui'}}
 c.onpointerdown=e=>{drag=[e.clientX,e.clientY,yaw,pitch];c.setPointerCapture(e.pointerId);hide()};
 c.onpointermove=e=>{if(drag){yaw=drag[2]-(e.clientX-drag[0])*.01;pitch=Math.max(.12,Math.min(1.45,drag[3]+(e.clientY-drag[1])*.006));draw();return}
  const r=c.getBoundingClientRect(),x=e.clientX-r.left,y=e.clientY-r.top;let b=[400];for(const s of sp){const d=(s[0]-x)**2+(s[1]-y)**2;if(d<b[0])b=[d,s[2]]}b[1]?show(e,b[1]):hide()};
 c.onpointerup=c.onpointercancel=()=>drag=null;c.onpointerleave=hide;
 c.onkeydown=e=>{const k={ArrowLeft:[.12,0],ArrowRight:[-.12,0],ArrowUp:[0,.08],ArrowDown:[0,-.08]}[e.key];if(!k)return;e.preventDefault();yaw+=k[0];pitch=Math.max(.12,Math.min(1.45,pitch+k[1]));draw()};
 const ro=new ResizeObserver(draw);ro.observe(c.parentElement);matchMedia('(prefers-color-scheme:dark)').addEventListener('change',draw);new MutationObserver(draw).observe(document.documentElement,{attributes:true,attributeFilter:['data-theme']});return draw}
const grid=(z,x,y,lo,hi,f)=>'<table class="grid"><tr><th></th>'+y.map(t=>`<th>${t}</th>`).join('')+'</tr>'+z.map((r,i)=>`<tr><th>${x[i]}</th>`+r.map(v=>{const t=(v-lo)/(hi-lo);return v==null?'<td>—</td>':`<td style="background:rgb(${shade(t)});color:${t>.5?'#fff':'#191919'}">${f(v)}</td>`}).join('')+'</tr>').join('')+'</table>';
// плоские графики
function plot(id,o){const s=$(id),H=+s.getAttribute('height');const draw=()=>{const W=s.clientWidth,l=52,r=16,t=14,b=44,X=v=>l+(v-o.x[0])/(o.x[1]-o.x[0])*(W-l-r),Y=v=>H-b-(v-o.y[0])/(o.y[1]-o.y[0])*(H-b-t);s.setAttribute('viewBox',`0 0 ${W} ${H}`);
 let h=o.yt.map(v=>`<line x1="${l}" x2="${W-r}" y1="${Y(v)}" y2="${Y(v)}" stroke="var(--line)"/><text x="${l-8}" y="${Y(v)+4}" text-anchor="end">${o.yf(v)}</text>`).join('')+o.xt.map(v=>`<text x="${X(v)}" y="${H-b+18}" text-anchor="middle">${String(v).replace('.',',')}</text>`).join('')+`<text x="${(l+W-r)/2}" y="${H-6}" text-anchor="middle">${o.xn}</text>`;
 s.innerHTML=h+o.draw(X,Y,W)};s._ro?.disconnect();const ro=s._ro=new ResizeObserver(draw);ro.observe(s);
 s.onpointermove=e=>{const r=s.getBoundingClientRect(),W=r.width,x=o.x[0]+(e.clientX-r.left-52)/(W-68)*(o.x[1]-o.x[0]),y=o.y[0]+(H-44-(e.clientY-r.top))/(H-58)*(o.y[1]-o.y[0]);const t=o.tip&&o.tip(x,y);t?show(e,t):hide()};s.onpointerleave=hide}
const path=(p,X,Y,c)=>`<path fill="none" stroke="var(${c})" stroke-width="2" stroke-linejoin="round" d="M${p.map(a=>X(a[0]).toFixed(1)+','+Y(a[1]).toFixed(1)).join('L')}"/>`;
const near=(a,x)=>a.reduce((b,p)=>Math.abs(p[0]-x)<Math.abs(b[0]-x)?p:b);
function prof(id,a,o){const q=a.filter(p=>p[1]>=2e5),w=a.filter(p=>p[2]>=2e5),m=q.reduce((x,p)=>p[1]>x[1]?p:x);plot(id,{...o,y:[2e5,3e5],yt:[2e5,2.25e5,2.5e5,2.75e5,3e5],yf:k0,tip:x=>{const p=near(a,x);return`${o.t(p[0])}\nлучшая ${nf(p[1])}\nмедиана ${nf(p[2])}`},draw:(X,Y)=>path(w.map(p=>[p[0],p[2]]),X,Y,'--blue')+path(q,X,Y,'--hot')+`<circle cx="${X(m[0])}" cy="${Y(m[1])}" r="5" fill="var(--hot)" stroke="var(--bg)" stroke-width="2"/><text class="k" x="${X(m[0])}" y="${Y(m[1])-9}" text-anchor="middle">${o.m(m[0])}</text>`})}
const pair=(a,b,f)=>{$(a).onclick=()=>{$(a).setAttribute('aria-pressed',true);$(b).setAttribute('aria-pressed',false);f(true)};$(b).onclick=()=>{$(b).setAttribute('aria-pressed',true);$(a).setAttribute('aria-pressed',false);f(false)}};
