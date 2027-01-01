"use strict";
(()=>{
const root=document.getElementById("pointcat");
const $=sel=>root.querySelector(sel);
const all=sel=>Array.from(root.querySelectorAll(sel));
const icons={
  Dashboard:'M3 4h7v8H3ZM14 4h7v4h-7ZM3 16h7v4H3Zm11-4h7v8h-7Z',
  Appearance:'M3.4 11.6 4 3l5.2 3.8a11 11 0 0 1 5.6 0L20 3l.6 8.6C21.7 18.5 17 21 12 21s-9.7-2.5-8.6-9.4ZM8 12v1m8-1v1m-5 3h2',
  "Pointer & balls":'M3 3l7 18 2.5-8.5L21 10ZM16 16l4 4',
  Movement:'M2 7h14m-4-4 4 4-4 4M6 17h16m-4-4 4 4-4 4M3 12h4',
  "Position & typing":'M3 4h18v13H3ZM12 17v4M8 21h8M15 13h2v-2M6 7h5',
  Animations:'M3 5h18v15H3ZM9.8 9l5 3.5-5 3.5zM8 5l2-3m5 3 2-3',
  Sound:'M3 9h4l5-5v16l-5-5H3ZM16 9q3 3 0 6M19 6q6 6 0 12',
  General:'M3 6h6m4 0h8M3 12h12m4 0h2M3 18h3m4 0h11M9 4h4v4H9ZM15 10h4v4h-4ZM6 16h4v4H6Z',
  fold:'M3 5h18v14H3ZM9 5v14m-4-9h2m-2-2h2',
  Sun:'M12 2v2M12 20v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0',
  Moon:'M20.8 14.2A9 9 0 0 1 9.8 3.1 9 9 0 1 0 20.8 14.2Z',
  System:'M3 4h18v13H3ZM12 17v4m-4 0h8',
  reset:'M3 4v6h6M3.8 10a8.5 8.5 0 1 1 1.7 8',
  pause:'M9 5v14M15 5v14',
  play:'M7 4v16l13-8Z',
  external:'M7 17 18 6M8 6h10v10',
  arrow:'M6 12h12m-5-5 5 5-5 5'
};
const svg=id=>'<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="'+(id==='pause'?3:1.7)+'" stroke-linecap="round" stroke-linejoin="round"><path d="'+icons[id]+'"/></svg>';
const pages=Object.keys(icons).slice(0,8);
const actions=["Walk","Run","Sit","Stretch","Lie down","Sleep","Wake up","Left paw","Right paw","Both paws","Drag yarn","Forward roll","Backward roll","Gentle shake","Hard shake","Chase tail","Meow"];
const coatColours=['#101016','#e87828','#a8acbf','#916656','#f9dfb7','#f195aa'];
const ballColours=['#ed7651','#ffca32','#38cea4','#37abed','#a28ae7','#101016'];
const designs=['Solid','Bullseye','Star','Stripes','Yarn'];
const media=matchMedia('(prefers-color-scheme: dark)');
const themeNames=['Light','Dark','System'];
const invoke=(command,args={})=>window.__TAURI__.core.invoke(command,args);
let messageTimer;
function note(msg){
  const el=document.getElementById('message');
  el.textContent=String(msg);
  el.hidden=false;
  clearTimeout(messageTimer);
  messageTimer=setTimeout(()=>el.hidden=true,3800);
}
const action=action=>invoke('settings_action',{action});
let platform='Windows',win=true,shortcut='Ctrl + Alt + C',perched=false;
let defaults,ui,version,dark=false,cur=0,started=0,movingTo=null,resting=false;
let latest='',writes=Promise.resolve(),deferredSave;
const number=c=>parseInt(c.slice(1),16);
const extraKeys=['pointer','ballSize','toy','toySize','pace','rushing','gap','smooth','turning','anim',
  'corner','margin','out','back','awaySpeed','returnSpeed','sitTime','lieTime','sleepTime','sensitivity',
  'volume','notify','volumeChange','bubble','minimized','reduced','performance','theme'];
function fromRust(p) {
  const s=p.studio;
  const prefs={coat:hex(p.color),radius:p.size,sound:p.sound,trim:p.outline,tabby:p.stripes,
    park:p.park_on_edit,recording:p.recording,ball:hex(p.pointer.color),style:designs[p.pointer.design],
    toyColour:hex(p.toy.color),toyStyle:designs[p.toy.design],eye:hex(s.eye),edge:hex(s.edge),width:s.width/10,
    autoStripe:s.mark===null,mark:s.mark===null?stripeFor(p.color):hex(s.mark)};
  for(const k of extraKeys)prefs[k]=s[k];
  s.effects.forEach((v,i)=>prefs['fx'+i]=v);
  return prefs;
}
function toRust() {
  const studio={eye:number(ui.eye),edge:number(ui.edge),mark:ui.autoStripe?null:number(ui.mark),
    width:Math.round(ui.width*10),effects:actions.map((_,i)=>ui['fx'+i])};
  for(const k of extraKeys)studio[k]=ui[k];
  return {color:number(ui.coat),size:ui.radius,sound:ui.sound,outline:ui.trim,stripes:ui.tabby,
    park_on_edit:ui.park,recording:ui.recording,pointer:{color:number(ui.ball),design:designs.indexOf(ui.style)},
    toy:{color:number(ui.toyColour),design:designs.indexOf(ui.toyStyle)},studio};
}
function receive(data){
  clearTimeout(deferredSave);
  version=data.version;
  platform=data.platform;
  win=platform==='Windows';
  perched=!!data.away;
  shortcut=data.shortcut?(platform==='macOS'?'Control + Option + C':'Ctrl + Alt + C'):'Dashboard';
  $('.pc-keys').textContent=data.shortcut?shortcut:platform;
  defaults={...fromRust(data.defaults),startup:false};
  ui={section:0,slim:false,pose:'Walk',playing:!data.prefs.studio.reduced,...ui,...fromRust(data.prefs),
      startup:data.startup,enabled:data.enabled};
  latest=JSON.stringify(toRust());
  render();
}
async function recover(error){
  note('Settings could not be applied. '+String(error));
  try{receive(await invoke('preferences'))}catch(e){note(e)}
}
function remember(){
  clearTimeout(deferredSave);
  const prefs=toRust(), next=JSON.stringify(prefs);
  if(next!==latest){
    latest=next;
    writes=writes.then(()=>invoke('apply_preferences',{prefs})).catch(recover);
  }
  return writes;
}
function setLiveColour(id){
  if(id==='mark')ui.autoStripe=false;
  if(id==='coat'&&ui.autoStripe){
    ui.mark=stripeFor(number(ui.coat));
    const el=$('[data-key="mark"]');
    if(el){el.value=ui.mark;$('[data-hex="mark"]').value=ui.mark.toUpperCase()}
  }
}
function orderIdle(key){
  if(!['sitTime','lieTime','sleepTime'].includes(key))return;
  if(key==='sitTime'){
    ui.lieTime=Math.max(ui.sitTime+1,ui.lieTime);ui.sleepTime=Math.max(ui.lieTime+1,ui.sleepTime);
  }else if(key==='lieTime'){
    ui.sitTime=Math.min(ui.sitTime,ui.lieTime-1);ui.sleepTime=Math.max(ui.lieTime+1,ui.sleepTime);
  }else{
    ui.lieTime=Math.min(ui.lieTime,ui.sleepTime-1);ui.sitTime=Math.min(ui.sitTime,ui.lieTime-1);
  }
  for(const k of ['sitTime','lieTime','sleepTime']){
    const r=$('[data-key="'+k+'"]');
    r.value=ui[k];track(r);
  }
}
function track(el){
  el.style.setProperty('--pc-pct',100*(el.valueAsNumber-el.min)/(el.max-el.min)+'%');
  el.closest('.pc-stack').querySelector('.pc-value').textContent=el.value+el.dataset.unit;
}
window.pointcatSync=receive;
const checked=k=>ui[k]?' checked':'';
const toggle=(k,label)=>'<input type="checkbox" role="switch" class="pc-switch" aria-label="'+label+'" data-key="'+k+'"'+checked(k)+'>';
const textLabel=(l,h)=>'<span>'+l+(h?'<small>'+h+'</small>':'')+'</span>';
const row=(left,right='',cl='')=>'<div class="pc-row '+cl+'">'+left+right+'</div>';
const stack=(s,cl='')=>row(s,'','pc-stack '+cl);
const side=(l,r)=>'<div class="pc-horiz">'+l+r+'</div>';
const box=(s,cl='')=>'<div class="pc-box '+cl+'">'+s+'</div>';
const labelSwitch=(k,l,h='')=>'<label class="pc-row">'+textLabel(l,h)+toggle(k,l)+'</label>';
const pill=(key,val,label=val)=>'<button data-pick="'+key+'" data-val="'+val+'" aria-pressed="'+(ui[key]===val)+'">'+label+'</button>';
const choices=(k,list)=>'<div class="pc-seg">'+list.map(x=>pill(k,x)).join('')+'</div>';
const list=(label,k,items)=>row(label,'<select aria-label="'+label+'" data-key="'+k+'">'+items.map(x=>'<option '+(x===ui[k]?'selected':'')+'>'+x+'</option>').join('')+'</select>');
const button=(label,key,ic='')=>'<button class="pc-btn" data-act="'+key+'">'+(ic?svg(ic):'')+label+'</button>';
const value=(v,u)=>'<span class="pc-value">'+v+u+'</span>';
const slider=(l,k,min,max,unit='%',step=1,cl='')=>stack(side(l,value(ui[k],unit))+'<input aria-label="'+l+'" type="range" min="'+min+'" max="'+max+'" step="'+step+'" data-key="'+k+'" data-unit="'+unit+'" value="'+ui[k]+'" style="--pc-pct:'+100*(ui[k]-min)/(max-min)+'%">',cl);
const hexfield=(k,l)=>'<input type="text" class="pc-hex" data-hex="'+k+'" aria-label="'+l+' HEX" maxlength="7" spellcheck="false" value="'+ui[k].toUpperCase()+'">';
const colour=(l,k,cl='')=>row(l,'<div class="pc-paint"><input type="color" aria-label="'+l+'" value="'+ui[k]+'" data-key="'+k+'">'+hexfield(k,l)+'</div>',cl);
const palette=(l,k,colors)=>stack(side(l,hexfield(k,l))+'<div class="pc-palette">'+colors.map(c=>'<button style="--pc-col:'+c+'" data-pick="'+k+'" data-val="'+c+'" aria-label="'+l+' '+c+'" aria-pressed="'+(ui[k]===c)+'"></button>').join('')+'<label class="pc-more"><input type="color" aria-label="Custom '+l.toLowerCase()+'" value="'+ui[k]+'" data-key="'+k+'"></label></div>');
function designPicker(key,col){
  return stack('Design<div class="pc-design">'+designs.map((name,i)=>{
    const art=['','<circle r="7" fill="none" stroke="white" stroke-width="2"/><circle r="2.4" fill="white"/>','<path d="M0-9 2-3 9-3 4 1 5 7 0 4-5 7-4 1-9-3-2-3Z" fill="white"/>','<path d="M-11 1 2-11M-8 8 8-8M-2 11 11-2" stroke="white" stroke-width="2.4"/>','<path d="M-11 1Q0 7 11 0M-10-4Q0 2 10-4M-9 6Q0 11 9 6M-4-10Q0-2 10 2M-6-9Q-5-2 6 9" fill="none" stroke="white" stroke-width="1.4"/>'][i];
    return pill(key,name,'<svg viewBox="-12 -12 24 24"><circle r="11.5" fill="'+ui[col]+'" stroke="#7773" stroke-width=".6"/>'+art+'</svg>'+name);
  }).join('')+'</div>');
}
const link=(label,url)=>'<a href="'+url+'" target="_blank" rel="noreferrer noopener">'+label+svg('external')+'</a>';
const repo=link('PointCat on GitHub','https://github.com/raven-0-2/PointCat');
const profiles='<div class="pc-links">'+link('LinkedIn','https://www.linkedin.com/in/redowan-i-sarker/')+link('GitHub','https://github.com/raven-0-2')+link('Facebook','https://www.facebook.com/redowan.i.sarker/')+'</div>';
const about=()=>box(row('<div class="pc-about">'+$('.pc-brand svg').outerHTML+'<div><h2>About PointCat</h2><small>Developed by <strong>R4V3N</strong></small></div></div>')+
 row('Settings UI',value('v1.1.0',''))+row('Desktop app',value('v'+version,''))+
 row('Pause or resume',value(shortcut,''))+
 row(textLabel('Privacy','Local preferences, no telemetry or keystroke logging.'))+
 row(textLabel('Technology',(win?'Windows 10 / 11 x64':platform)+' · Tauri 2 · Rust · Canvas'))+
 stack(repo+profiles));
function cards(){
  const perch=()=>row('Desktop cat',button(perched?'Come back':'Move aside','perch'));
  const mode=platform.includes('Wayland')?'Enable the PointCat GNOME or KDE integration for desktop tracking. Your system pointer stays visible.':
    platform==='macOS'?'The cat follows your system pointer.':'The X11 overlay needs a compositing window manager.';
  const recording=win?labelSwitch('recording','OBS recording mode'):'';
  switch(ui.section){
    case 0:return box(labelSwitch('enabled','Enable PointCat','Pause or resume · '+shortcut)+
      labelSwitch('park','Move aside when typing')+labelSwitch('sound','Meow sounds')+(win?recording:row(textLabel(platform,mode))))+
      box(row('<h2>Your cat</h2>',button('Customize','appearance'))+
      colour('Coat colour','coat')+labelSwitch('tabby','Tabby stripes')+slider('Cat size','radius',65,140));
    case 1:return box(palette('Coat colour','coat',coatColours)+colour('Eye colour','eye')+slider('Cat size','radius',65,140))+
      box(labelSwitch('tabby','Tabby stripes')+(ui.tabby?colour('Stripe colour','mark','pc-flat pc-sub'):'')+
          labelSwitch('trim','Outline')+(ui.trim?colour('Outline colour','edge','pc-flat pc-sub')+slider('Thickness','width',.4,5.4,' px',.1,'pc-flat pc-sub'):''));
    case 2:return box(labelSwitch('pointer','Pointer ball',ui.pointer?'The centre marks each click.':'A small dot keeps the click point visible.')+(ui.pointer?
          palette('Colour','ball',ballColours)+designPicker('style','ball')+slider('Size','ballSize',60,140):''))+
      box(labelSwitch('toy','Drag ball','Pull a toy while dragging.')+(ui.toy?
          palette('Colour','toyColour',ballColours)+designPicker('toyStyle','toyColour')+slider('Size','toySize',60,140):''));
    case 3:return box(slider('Walking speed','pace',40,180)+slider('Running speed','rushing',40,180)+slider('Following distance','gap',29,58,' px'))+
      box(slider('Movement smoothness','smooth',0,100)+slider('Turn responsiveness','turning',0,100)+slider('Animation speed','anim',50,150));
    case 4:return box(labelSwitch('park','Move aside when typing',win?'Keep the ball at the mouse.':platform==='macOS'?'Requires Accessibility access in macOS.':'For editors that expose their focus through AT-SPI.')+(win?'':perch())+((!win||ui.park)?
       list('Resting corner','corner',['Top left','Top right','Bottom left','Bottom right'])+slider('Corner margin','margin',0,80,' px')+row(textLabel('Display',win?'The screen with the active text field.':'The screen with the pointer.')):''))+
      ((!win||ui.park)?box(row('Move aside',choices('out',['Walk','Run']))+slider('Speed','awaySpeed',40,180)+row('Come back',choices('back',['Walk','Run']))+slider('Speed','returnSpeed',40,180)):'');
    case 5:return box(actions.map((a,i)=>row('<button class="pc-play" aria-pressed="'+(ui.pose===a)+'" data-test="'+i+'">'+svg('play')+a+'</button>',toggle('fx'+i,a))).join(''),'pc-wide pc-grid')+
      box(slider('Sit after','sitTime',1,20,' s')+slider('Lie down after','lieTime',3,60,' s'))+
      box(slider('Sleep after','sleepTime',5,120,' s')+slider('Shake sensitivity','sensitivity',0,100));
    case 6:return box(labelSwitch('sound','Meow sounds')+slider('Meow volume','volume',0,100)+row('Preview',button('Test meow','meow','play')))+
      box((win?labelSwitch('notify','Mew on notifications','When a Windows notification appears.'):'')+labelSwitch('volumeChange','React to volume changes')+labelSwitch('bubble','Show the MEOW! bubble'));
    case 7:return box(row('<h2>Preferences</h2>')+list('Theme','theme',themeNames)+labelSwitch('startup',win?'Start with Windows':'Start at login')+labelSwitch('minimized','Launch minimized','Start in the notification area.')+
      recording+labelSwitch('reduced','Reduce motion')+labelSwitch('performance','Performance mode')+
      stack('Settings file<div class="pc-links">'+button('Import JSON','import')+button('Export JSON','export')+'</div>')+(win?'':row('Exit',button('Quit PointCat','quit'))))+about();
  }
}
const nav=pages.map((name,k)=>(k===1?'<small>Customize</small>':k===7?'<div class="pc-cut"></div>':'')+
  '<button data-page="'+name+'" aria-label="'+name+'">'+svg(name)+'<span>'+name+'</span></button>').join('');
$('nav').innerHTML=nav;
$('.pc-fold').innerHTML=svg('fold');
$('.pc-themes').innerHTML=themeNames.map((n,i)=>'<button data-pick="theme" data-val="'+n+'" aria-label="'+n+' theme" data-tooltip="'+n+'">'+svg(['Sun','Moon','System'][i])+'</button>').join('');
const pagekeys=[['enabled','sound','park','recording'],['coat','radius','eye','tabby','mark','autoStripe','trim','edge','width'],['pointer','ball','style','ballSize','toy','toyColour','toyStyle','toySize','fx10'],['pace','rushing','gap','smooth','turning','anim'],['park','corner','margin','out','back','awaySpeed','returnSpeed'],['sitTime','lieTime','sleepTime','sensitivity',...actions.map((_,i)=>'fx'+i)],['volume','sound','notify','volumeChange','bubble']];
function theme(){
  dark=ui.theme==='Dark'||(ui.theme==='System'&&media.matches);
  root.dataset.dark=dark;
  all('.pc-themes button').forEach(b=>b.setAttribute('aria-pressed',b.dataset.val===ui.theme));
}
function playBar(){
  const playing=ui.playing;
  $('.pc-pause').innerHTML=svg(playing?'pause':'play');
  $('.pc-pause').setAttribute('aria-label',playing?'Pause preview':'Play preview');
  $('.pc-tag').classList.toggle('still',!playing);
  $('.pc-tag').innerHTML='<i></i>'+(playing?'Live preview':'Paused');
  $('.pc-status').setAttribute('aria-pressed',ui.enabled);
  $('.pc-status').innerHTML='<i></i>PointCat '+(ui.enabled?'active':'paused');
  if(ui.section===4&&(!win||ui.park)){
    $('.pc-poses').innerHTML=button('Move aside','away')+button('Come back','return');
    all('.pc-poses button').forEach(b=>{b.className='cursor-interaction';b.setAttribute('aria-pressed',(b.dataset.act==='away')===resting)});
  }else{
    const tests=ui.section===2?['Sit','Walk','Drag yarn']:ui.section===6?['Sit','Walk','Meow']:['Sit','Walk','Run','Sleep'];
    $('.pc-poses').innerHTML=tests.map(v=>pill('pose',v)).join('');
  }
}
function render(){
  theme();
  const page=pages[ui.section];
  $('.pc-window').classList.toggle('slim',ui.slim);
  $('.pc-fold').setAttribute('aria-label',ui.slim?'Expand sidebar':'Collapse sidebar');
  all('nav button').forEach((b,i)=>{
    b.setAttribute('aria-current',i===ui.section?'page':'false');
    if(ui.slim||root.clientWidth<=785)b.dataset.tooltip=pages[i];else b.removeAttribute('data-tooltip');
  });
  $('h1').textContent=page;
  $('.pc-scene').hidden=ui.section===7;
  $('.pc-action').innerHTML=ui.section===0?'PointCat v'+version:button(ui.section===7?'Reset all':'Reset','reset','reset');
  $('.pc-options').innerHTML=cards();
  root.classList.toggle('reduce',ui.reduced);
  requestPaint();
  playBar();
  for(const item of all('[data-tooltip]'))item.title=item.dataset.tooltip;
  for(const item of all('nav button'))item.title=item.getAttribute('aria-label');
  for(const [key,hint] of Object.entries({
    recording:'Supply a ball to recorders that capture the system cursor separately.',
    performance:'Reduce frame rates and idle updates to save power.',
    reduced:'Reduce bouncing, spins and rapid motion. Play a preview manually to inspect it.',
    notify:'Play a short mew when Windows shows a supported notification banner.',
    anim:'Adjust animation timing without moving the click point.',
    smooth:'Control how quickly the cat settles behind the ball.',
    park:'Walk away from the pointer while an editable field has focus.',
    fx12:'Roll backwards when scrolling up.',fx11:'Roll forwards when scrolling down.'
  })){
    const item=$('[data-key="'+key+'"]');
    if(item)item.closest('.pc-row').title=hint;
  }
}
function titleControls(){
  const chrome=$('.pc-chrome');
  chrome.addEventListener('click',async e=>{
    const b=e.target.closest('button');
    if(!b)return;
    if(b.id==='close')await remember();
    action(b.id).catch(note);
  });
  for(const el of [$('.pc-bar'),$('.pc-brand')]){
    el.addEventListener('mousedown',e=>{
      if(e.button===0&&!e.target.closest('button,.pc-chrome'))action(e.detail===2?'max':'move').catch(note);
    });
  }
}
function showPose(v){
  started=cur;ui.pose=v;ui.playing=true;
}
async function fileAction(kind){
  await remember();
  const result=await action(kind);
  if(result){receive(result);note(kind==='import'?'Settings imported':'Settings exported')}
}
const confirmReset=document.getElementById('confirm');
confirmReset.addEventListener('close',async()=>{
  if(confirmReset.returnValue!=='reset')return;
  try{
    if(ui.startup)await action('manual');
    ui={...ui,...defaults,playing:true,pose:'Walk',slim:false};
    render();await remember();
  }catch(e){recover(e)}
});
root.addEventListener('click',event=>{
  const link=event.target.closest('a');
  if(link){
    event.preventDefault();
    const dest=link.getAttribute('href');
    action(dest.endsWith('/PointCat')?'repo':dest.includes('linkedin.com')?'linkedin':dest.includes('facebook.com')?'facebook':'github').catch(note);
    return;
  }
  const b=event.target.closest('button');
  if(!b)return;
  const d=b.dataset;
  if(d.page){
    ui.section=pages.indexOf(d.page);resting=false;movingTo=null;pointer=null;
    ui.pose=ui.section===2&&ui.toy?'Drag yarn':ui.section===6?'Sit':'Walk';
    started=cur;
    $('.pc-content').scrollTop=0;
  }else if(d.pick){
    if(d.pick==='pose')showPose(d.val);else ui[d.pick]=d.val;
    setLiveColour(d.pick);
    if(d.pick==='out'||d.pick==='back')tripDemo(d.pick==='out');
    if(d.pick==='toyStyle'||d.pick==='toyColour')showPose('Drag yarn');
  }else if(d.test!==undefined)showPose(actions[+d.test]);
  else if(b.matches('.pc-fold'))ui.slim=!ui.slim;
  else if(b.matches('.pc-pause'))ui.playing=!ui.playing;
  else if(b.matches('.pc-status')){
    ui.enabled=!ui.enabled;
    action(ui.enabled?'resume':'pause').catch(recover);
  }else if(d.act==='quit'||d.act==='perch'){
    remember().then(()=>action(d.act)).then(result=>{if(result)receive(result)}).catch(recover);return;
  }else if(d.act==='away'||d.act==='return')tripDemo(d.act==='away');
  else if(d.act==='meow'){
    showPose('Meow');
    remember().then(()=>action('meow')).catch(note);
  }else if(d.act==='import'||d.act==='export'){
    fileAction(d.act).catch(note);return;
  }else if(d.act==='appearance')ui.section=1;
  else if(d.act==='reset'){
    if(ui.section===7){confirmReset.returnValue='';confirmReset.showModal();return}
    for(const k of pagekeys[ui.section])ui[k]=defaults[k];
    if(ui.section===0&&!ui.enabled){ui.enabled=true;action('resume').catch(recover)}
    if(ui.section===5)ui.toy=ui.fx10;
    movingTo=null;resting=false;
  }else return;
  render();remember();
});
root.addEventListener('input',e=>{
  const el=e.target,k=el.dataset.key;
  if(el.dataset.hex){
    const val=el.value.trim().replace('#','');
    if(!/^[a-f0-9]{6}$/i.test(val))return;
    const id=el.dataset.hex;ui[id]='#'+val.toLowerCase();setLiveColour(id);
    const picker=$('[data-key="'+id+'"]');if(picker)picker.value=ui[id];
    all('[data-pick="'+id+'"]').forEach(b=>b.setAttribute('aria-pressed',b.dataset.val===ui[id]));
  }else if(k&&el.type==='range'){
    ui[k]=el.valueAsNumber;track(el);orderIdle(k);
  }else if(k&&el.type==='color'){
    ui[k]=el.value;setLiveColour(k);
    const field=$('[data-hex="'+k+'"]');if(field)field.value=ui[k].toUpperCase();
    all('[data-pick="'+k+'"]').forEach(b=>b.setAttribute('aria-pressed',b.dataset.val===ui[k]));
  }else return;
  requestPaint();
  clearTimeout(deferredSave);
  deferredSave=setTimeout(remember,95);
});
root.addEventListener('change',e=>{
  const el=e.target,k=el.dataset.key;
  if(el.type==='checkbox')ui[k]=el.checked;
  if(el.tagName==='SELECT')ui[k]=el.value;
  if(el.dataset.hex&&!/^#?[a-f0-9]{6}$/i.test(el.value.trim()))note('Use six hexadecimal digits, for example #EF8941.');
  if(k==='park'||k==='corner')tripDemo(ui.park);
  if(k==='fx10')ui.toy=ui.fx10;
  if(k==='toy')ui.fx10=ui.toy;
  if(k==='toy'||k==='toyColour')showPose(ui.toy?'Drag yarn':'Walk');
  if(k==='startup')action(ui.startup?'startup':'manual').catch(recover);
  if(k==='enabled')action(ui.enabled?'resume':'pause').catch(recover);
  if(k==='reduced')ui.playing=!ui.reduced;
  if(el.type!=='range')render();
  remember();
});
media.addEventListener('change',()=>{theme();requestPaint()});
function start(){
  titleControls();
  invoke('preferences').then(data=>{
    if(!ui)receive(data);
    new ResizeObserver(requestPaint).observe(canvas);
    new IntersectionObserver(entries=>{screen=entries[0].isIntersecting;requestPaint()}).observe(canvas);
    document.addEventListener('visibilitychange',requestPaint);
    requestPaint();
  }).catch(e=>note('Could not load PointCat settings. '+String(e)));
}
function landscape(w,h){
  const choose=(day,night)=>dark?night:day;
  const sky=ctx.createLinearGradient(0,0,0,h);
  sky.addColorStop(0,choose('#ffbc9a','#292959'));
  sky.addColorStop(.55,choose('#ffdfb4','#807cc8'));
  sky.addColorStop(.8,choose('#fff1bf','#b3a6e0'));
  ctx.fillStyle=sky;
  ctx.fillRect(0,0,w,h);
  const mx=w*.795,my=h*.27,r=Math.min(w*.081,h*.132);
  const halo=ctx.createRadialGradient(mx,my,r,mx,my,r*3.7);
  halo.addColorStop(0,choose('#fff7b578','#b6b0ff36'));
  halo.addColorStop(1,'#fff0ce00');ctx.fillStyle=halo;ctx.fillRect(0,0,w,h);
  if(dark){
    for(let i=0;i<39;i++){
      const x=w*(.01+((i*.617)%1)*.98),y=h*(.04+((i*.372)%1)*.43);
      if(Math.hypot(x-mx,y-my)<r*1.18)continue;
      oval(x,y,i%3*.29+.63,i%3*.29+.63,'#fff5edca');
      if(i%7===1){line([[x-3,y],[x+3,y]],1,'#fffce5');line([[x,y-4],[x,y+4]],1.25,'#fffce5')}
    }
    ctx.save();ctx.translate(mx,my);ctx.scale(r/30,r/30);
    ctx.fillStyle='#fff0be';ctx.fill(new Path2D('M10 -28A30 30 0 1 1 -29 9A25 25 0 1 0 10 -28Z'));ctx.restore();
  }else{
    oval(mx,my,r,r,'#fff9d7');
    for(const [x,y,k] of [[.205,.326,.96],[.625,.17,.72],[.964,.292,.86],[.064,.42,.49]]){
      ctx.save();ctx.translate(w*x,h*y);const v=k*Math.min(1,w/620);ctx.scale(v,v);
      ctx.fillStyle='#fff8e0b8';ctx.fill(new Path2D('M-62 0Q-53 -10 -35 -10Q-25 -11 -19 -21C-6 -40 21 -31 24 -14Q40 -18 60 0Z'));
      ctx.restore();
    }
    for(const [x,y,s] of [[.295,.183,.94],[.321,.224,.67],[.347,.147,.51]]){
      ctx.save();ctx.translate(w*x,h*y);ctx.scale(s,s);
      line([[-7,-3],[-2,-3],[0,0],[1,1]],1.55,'#a45643bd');
      line([[1,1],[3,-2],[5,-3],[9,-3]],1.55,'#a45643bd');
      ctx.restore();
    }
  }
  const layer=(path,colour)=>{
    ctx.save();ctx.scale(w/1000,h/300);
    ctx.fillStyle=colour;ctx.fill(new Path2D('M0 300 '+path+' L1000 300Z'));ctx.restore();
  };
  layer('L0 90C120 84 239 176 368 169S598 116 739 128S935 89 1000 72',choose('#ffac86','#706bb7'));
  layer('L0 126C141 107 255 181 369 178S540 139 685 158S932 90 1000 121',choose('#ef9071','#504d91'));
  layer('L0 155C195 128 294 222 534 176S848 159 1000 142',choose('#dc765c','#3d3a76'));
  function pine(x,y,s,c){
    ctx.save();ctx.translate(w*x,h*y);ctx.scale(s,s);
    ctx.fillStyle=c;ctx.fill(new Path2D('M-2 0V-12L-21 -12Q-13 -22 -10 -30L-17 -30Q-10 -39 -7 -48L-12 -48Q-3 -60 0 -78Q3 -60 12 -48H7Q10 -39 17 -30H10Q13 -21 21 -12H2V0Z'));
    ctx.restore();
  }
  if(w>440)for(const [x,y,s] of [[.025,.62,.95],[.066,.62,.61],[.091,.618,.44],[.868,.6,.37],[.889,.605,.53],[.96,.612,1],[.99,.6,.74]])pine(x,y,s,choose('#c56454','#323061'));
  layer('L0 160Q195 191 407 184T1000 159',choose('#ffc08b','#353463'));
  layer('L0 222Q214 181 438 199T1000 195',choose('#ffaf79','#2a2a52'));
  for(let i=0;i<42;i++){
    const x=(i*.3731%1)*w,y=h*(.665+(i*.1237%1)*.33);
    oval(x,y,1.5+i%6,1,choose('#fff3c888','#a6a6e54d'));
  }
  for(let side of [0,1]){
    ctx.save();
    if(side){ctx.translate(w,0);ctx.scale(-1,1)}
    ctx.scale(Math.min(1,w/655),h/255);
    for(let i=0;i<10;i++){
      ctx.save();ctx.translate(i*14,h*.04+250);ctx.rotate(-.09+(i%4)*.19);
      oval(0,-28+i*1.8,12+i%3,58-i*4+7*Math.cos(i*3),choose(i%2?'#d37355':'#c36150',i%2?'#262448':'#212045'));
      ctx.restore();
    }
    ctx.fillStyle=choose('#ac5146','#1d1d3e');ctx.fill(new Path2D('M0 194Q35 198 49 217Q78 215 88 233Q115 220 130 242Q151 237 175 255H0Z'));
    ctx.restore();
  }
}
let pointer=null,catX=null,orient=1,prev=0,screen=true;
function tripDemo(away){
  const run=(away?ui.out:ui.back)==='Run';
  const interval=(run?.74:1.57)*100/(away?ui.awaySpeed:ui.returnSpeed);
  movingTo={away,run,interval,start:cur};
  resting=away;ui.playing=true;
}
canvas.addEventListener('pointermove',e=>{
  const rect=canvas.getBoundingClientRect();
  pointer={x:e.clientX-rect.left,y:e.clientY-rect.top};requestPaint();
});
canvas.addEventListener('pointerleave',()=>{pointer=null;requestPaint()});
function paint(now){
  const w=canvas.clientWidth,h=canvas.clientHeight;
  if(!w||!h)return;
  const dt=Math.min(.2,Math.max(0,(now-prev)/1000));prev=now;
  if(ui.playing)cur+=dt*ui.anim/100;
  const ratio=Math.min(1.75,Math.max(1,devicePixelRatio||1));
  if(canvas.width!==Math.round(w*ratio)||canvas.height!==Math.round(h*ratio)){
    canvas.width=Math.round(w*ratio);canvas.height=Math.round(h*ratio);
    catX=null;
  }
  ctx.setTransform(ratio,0,0,ratio,0,0);
  ctx.lineJoin=ctx.lineCap='round';
  drawBackground(w,h,ratio);
  const trip=ui.section===4&&(!win||ui.park);
  let act=ui.pose;
  const age=cur-started;
  const clock=cur*1000;
  let s=Math.min(w/127,h/88)*ui.radius/100;
  let x=w*.5-s*7,ground=h*.708,bx=Math.min(w-24,x+s*ui.gap),by=ground-10;
  let heading=1;
  if(trip){
    const right=ui.corner.includes('right'),top=ui.corner.startsWith('Top');
    const progress=movingTo?Math.min(1,(cur-movingTo.start)/movingTo.interval):1;
    const f=resting?ease(progress):1-ease(progress);
    s*=.68;
    x=mix(x,right?w-s*30-ui.margin*.5:s*30+ui.margin*.5,f);
    ground=mix(ground,top?h*.45+ui.margin*.22:h*.87-ui.margin*.32,f);
    heading=(right?1:-1)*(resting&&progress<1?1:-1);
    act=progress<1?(movingTo.run?'Run':'Walk'):'Sit';
  }else if(pointer&&ui.playing){
    bx=Math.max(16,Math.min(w-16,pointer.x));
    by=Math.max(22,Math.min(h-18,pointer.y));
    const pos=catX??x;
    if(Math.abs(bx-pos)>s*ui.gap*.48)orient=bx>pos?1:-1;
    heading=orient;
    const to=Math.max(s*26,Math.min(w-s*26,bx-heading*s*ui.gap));
    const difference=to-pos;
    x=pos+difference*(1-Math.exp(-dt*(23-ui.smooth*.2)));
    ground=Math.max(h*.58,Math.min(h*.78,by+10));
    if(['Sit','Walk','Run','Sleep'].includes(act))act=Math.abs(difference)>80?'Run':Math.abs(difference)>2?'Walk':'Sit';
  }
  catX=x;
  const running=act==='Run',walking=running||act==='Walk'||act==='Drag yarn';
  const timeInPose={'Sit':4000,'Stretch':6550,'Lie down':13000,'Sleep':33000}[act]||50;
  active=clock-timeInPose;
  gait=walking?1:0;speed=running?720:108;
  step=cur*(running?3.18*ui.rushing/100:1.63*ui.pace/100)*tau;
  yaw=aim=tailYaw=heading*(walking?1.03:.49);
  gaze=heading*(walking?.5:.2);
  if(pointer&&!trip)gaze=heading*Math.min(1.14,.4+ui.turning*.006);
  loading=act==='Chase tail';
  busyAt=0;
  shakeAt=act==='Gentle shake'||act==='Hard shake'?clock-(age%3.1)*1000:-Infinity;
  hard=act==='Hard shake';
  paws={'Left paw':1,'Right paw':2,'Both paws':3}[act]||0;
  follower.x=-27*heading;follower.y=-21;
  swatAt=paws?clock-(age%1.22)*1000:-Infinity;
  wakeAt=act==='Wake up'?clock-(age%3.22)*1000:-Infinity;
  meowAt=act==='Meow'?clock-(age%2.5)*1000:-Infinity;
  ink=ui.coat;white=ui.edge;yellow=ui.eye;marking=ui.mark;
  outline=ui.trim;stripes=ui.tabby;strokeWidth=ui.width;
  const p=skeleton(clock);
  const roll=act==='Forward roll'||act==='Backward roll';
  const r=age%1.55;
  if(roll)x+=(act==='Forward roll'?1:-1)*s*30*(ease(r/1.2)-.5);
  ctx.save();ctx.translate(x,ground-20*s);ctx.scale(s,s);
  groundShadow(21,4,.24);
  if(act==='Drag yarn'&&(ui.toy||ui.section===5)){
    const tx=-heading*39;
    const cord=[p.hips,[-15*heading,18],[-24*heading,19],[tx,13]];
    line(cord,1.3,ui.toyColour);
    drawBall(tx,13,8*ui.toySize/100,ballStyle(parseInt(ui.toyColour.slice(1),16),designs.indexOf(ui.toyStyle)),cur*2.4);
  }
  if(roll){
    const direction=act==='Forward roll'?1:-1;
    const stage=r<.31?3*r/.31:r<.89?3:3+3*ease((r-.89)/.37);
    ctx.scale(-1,1);ctx.translate(-20,0);
    drawRollPose(direction===1?stage:6-stage,-tau*direction*clamp((r-.31)/.58));
  }else {transformPose(p,clock);drawKitten(p);}
  ctx.restore();
  if(act==='Meow'&&ui.bubble&&age%2.5<1.62){
    const lx=Math.min(w-43,x+25*s),ly=ground-38*s;
    ctx.fillStyle='#fffaf4';ctx.beginPath();bubblePath(lx-35,ly-15,70,30,15);ctx.fill();
    ctx.textAlign='center';ctx.fillStyle='#1e1d2a';ctx.font='700 14px Segoe UI';ctx.fillText('MEOW!',lx,ly+5);
  }
  if(act==='Gentle shake'&&p.purr>.1){
    ctx.fillStyle='#e34f60';ctx.font='24px Segoe UI';ctx.fillText('♥',x+20*s,ground-40*s);
  }
  if(act==='Sleep'){
    ctx.fillStyle=dark?'#fff6e7':'#74422f';ctx.textAlign='center';
    for(let i=0;i<3;i++){ctx.font='600 '+(11+3*i)+'px Segoe UI';ctx.fillText('z',x+s*16+i*9,ground-24*s-i*14+2*Math.sin(i+cur*2))}
  }
  const radius=ui.pointer?Math.min(s*4.45,14)*ui.ballSize/100:3.3;
  if(!pointer)oval(bx,by+radius,1.18*radius,2.8,'#281f3d32');
  drawBall(bx,by,radius,ballStyle(parseInt(ui.ball.slice(1),16),ui.pointer?designs.indexOf(ui.style):0),walking?cur*2.8:0);
}

// Cache the static landscape; repaint the much smaller character on each tick.
let background, sceneryKey, pendingFrame=0, due, lastInteraction=performance.now();
for(const event of ['pointermove','pointerdown','input','focusin']){
  document.addEventListener(event,()=>{lastInteraction=performance.now()},{passive:true});
}
function drawBackground(w,h,ratio){
  const key=[w,h,ratio,dark].join('-');
  if(sceneryKey!==key){
    // Older system WebKit versions only support a detached HTML canvas.
    background=typeof OffscreenCanvas==='function'
      ? new OffscreenCanvas(canvas.width,canvas.height)
      : Object.assign(document.createElement('canvas'),{width:canvas.width,height:canvas.height});
    const original=ctx;
    try{
      ctx=background.getContext('2d');
      ctx.setTransform(ratio,0,0,ratio,0,0);ctx.lineCap=ctx.lineJoin='round';
      landscape(w,h);sceneryKey=key;
    }finally{ctx=original;}
  }
  ctx.drawImage(background,0,0,w,h);
}
function requestPaint(){
  clearTimeout(due);
  if(!screen||document.hidden||!ui||ui.section===7||pendingFrame)return;
  pendingFrame=requestAnimationFrame(t=>{
    pendingFrame=0;
    if(!screen||document.hidden||ui.section===7)return;
    paint(t);
    if(ui.playing){
      // Keep the interactive preview smooth. An unattended Settings window
      // can show the same motion with fewer paints, even on a high-DPI display.
      const quiet=['Sleep','Lie down','Sit'].includes(ui.pose) && !movingTo && !pointer;
      const idle=t-lastInteraction>3000;
      let delay=ui.performance?60:26;
      if(quiet)delay=ui.performance?150:75;
      if(idle)delay=Math.max(delay,ui.performance?125:75);
      due=setTimeout(requestPaint,delay);
    }
  });
}
start();
})();
