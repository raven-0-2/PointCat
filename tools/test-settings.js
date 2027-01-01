// Runs only in the opt-in isolated Tauri settings harness.
(async()=>{
  const invoke=window.__TAURI__.core.invoke;
  const probe=id=>invoke("settings_action",{action:'test-'+id});
  const wait=ms=>new Promise(done=>setTimeout(done,ms));
  const click=selector=>document.querySelector(selector).click();
  const set=(k,v)=>{
    const el=document.querySelector('[data-key="'+k+'"]');
    el.value=v;
    for(const name of ["input","change"])el.dispatchEvent(new Event(name,{bubbles:true}));
  };
  const page=name=>click('[data-page="'+name+'"]');
  async function shot(name){await wait(440);await probe(name)}
  function assert(value,reason){if(!value)throw Error(reason)}
  try{
    for(let i=0;i<20&&!document.querySelector('.pc-options .pc-row');i++)await wait(150);
    click('[data-val="Light"]');
    await shot('dashboard');
    click('.pc-pause');
    assert((await invoke('preferences')).enabled,'preview pause changed the desktop');
    click('.pc-pause');
    click('[data-key="enabled"]');
    await wait(120);
    assert(!(await invoke('preferences')).enabled,'dashboard pause');
    click('.pc-status');
    await wait(120);
    assert((await invoke('preferences')).enabled,'dashboard resume');
    page('Pointer & balls');
    click('[data-pick="ball"][data-val="#ed7651"]');click('[data-pick="style"][data-val="Yarn"]');
    page('Appearance');
    click('[data-key="tabby"]');
    set('mark','#5a5478');set('width',2.8);
    await shot('appearance');
    click('[data-val="Dark"]');click('[data-val="#e87828"]');set('mark','#9a3520');set('width',1.3);
    click('[data-val="Sit"]');
    await shot('dark');
    page('Pointer & balls');
    click('[data-val="Light"]');
    click('[data-pick="ball"][data-val="#ed7651"]');click('[data-pick="style"][data-val="Yarn"]');
    click('[data-pick="toyColour"][data-val="#a28ae7"]');click('[data-pick="toyStyle"][data-val="Stripes"]');
    click('[data-key="toy"]');click('[data-key="toy"]');
    await shot('balls');
    page('Movement');set('turning',65);
    page('Position & typing');click('[data-pick="out"][data-val="Run"]');
    click('[data-pick="back"][data-val="Walk"]');set('corner','Bottom left');
    set('margin',19);
    await shot('position');
    page('Animations');set('sitTime',12);click('[data-key="fx12"]');
    for(let i=0;i<17;i++){click('[data-test="'+i+'"]');await wait(60);}
    await shot('gallery');
    page('Sound');click('[data-key="notify"]');set('volume',35);
    page('General');click('[data-val="Dark"]');
    await shot('about');
    const {prefs:p}=await invoke('preferences');
    const s=p.studio;
    assert(s.width===13&&s.mark===0x9a3520&&p.stripes,'coat');
    assert(p.pointer.design===4&&p.toy.design===3&&s.toy,'toy');
    assert(s.margin===19&&s.out==='Run'&&s.back==='Walk'&&s.corner==='Bottom left','corner');
    assert(s.sitTime===12&&s.lieTime===13&&!s.effects[12],'timers');
    assert(s.notify&&s.volume===35&&s.theme==='Dark'&&s.turning===65,'preferences');
    assert(document.querySelectorAll('.pc-links a').length===3,'profiles');
    assert(document.getElementById('message').hidden,'error notice');
    await probe('done');
  }catch(e){await probe('error '+String(e).slice(0,170))}
})();
