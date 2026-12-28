// Dependency-free probe of DW-303's custom wiring; RAVET widgets are stubbed.
// Run: node crates/dw303-clap/tests/panel.js
const fs=require('fs'),vm=require('vm'),assert=require('assert');
const html=fs.readFileSync('editor/index.html','utf8'),nodes=new Map(),messages=[];
class Node {
  constructor(id){this.id=id;this.listeners={};this.dataset={};this.attrs={};this.style={setProperty:(k,v)=>this.attrs[k]=v};}
  addEventListener(k,f){(this.listeners[k]??=[]).push(f);}
  setAttribute(k,v){this.attrs[k]=v;} getAttribute(k){return this.attrs[k];} querySelector(){return null;}
  focus(){} setPointerCapture(){}
  emit(type,extra={}){for(const f of this.listeners[type]||[])f({button:0,pointerId:1,detail:0,preventDefault(){},...extra});}
}
for(const match of html.matchAll(/id="([^"]+)"/g))nodes.set(match[1],new Node(match[1]));
for(const match of html.matchAll(/<input id="([^"]+)" type="([^"]+)"/g))nodes.get(match[1]).type=match[2];
const hits=[...html.matchAll(/<button id="([^"]+)" class="hit"/g)].map(m=>nodes.get(m[1]));
const links=[...html.matchAll(/data-link="([^"]+)"/g)].map(m=>{const node=new Node();node.dataset.link=m[1];return node;});
const lamps=[...nodes.values()].filter(n=>n.id.startsWith('led-'));
class Knob {constructor(node,number,spec,post){this.node=node;this.current=this.defaultValue=spec.value;this.spec=spec;this.post=post;}paint(v){this.current=v;}update(v){this.paint(v);}commit(v){this.post({type:'edit',value:v});this.paint(v);}change(v){this.post({type:'value',value:v});this.paint(v);}}
class Simple {constructor(){}update(){}}
const windowListeners={},frames=[],clock={now:0};
const context=vm.createContext({document:{getElementById:id=>nodes.get(id),querySelectorAll:q=>q==='.hit'?hits:q==='[data-link]'?links:lamps},innerWidth:1227,innerHeight:589,addEventListener(k,f){(windowListeners[k]??=[]).push(f);},setInterval(){},setTimeout:f=>f(),requestAnimationFrame:f=>frames.push(f),performance:{now:()=>clock.now},RavetControls:{Knob,Toggle:Simple,Choice:Simple},webkit:{messageHandlers:{ravet:{postMessage:m=>messages.push(m)}}}});
context.window=context;
vm.runInContext(html.slice(html.lastIndexOf('<script>')+8,html.lastIndexOf('</script>')),context);
function evaluate(code){return vm.runInContext(code,context);}
function edge(id){nodes.get(id).emit('pointerdown');nodes.get(id).emit('pointerup');}
function actions(){return messages.splice(0).map(m=>[m.action,m.key,m.edge,m.value]);}
edge('run-stop');assert.deepStrictEqual(actions(),[['button','run-stop','press',undefined],['button','run-stop','release',undefined]]);
nodes.get('key-c').emit('keydown',{key:'Enter'});nodes.get('key-c').emit('keyup',{key:'Enter'});assert.deepStrictEqual(actions().map(a=>a.slice(0,3)),[['button','key-c','press'],['button','key-c','release']]);
edge('clear');assert.equal(actions()[0][1],'clear');edge('time-mode');assert.equal(actions()[0][1],'time-mode');edge('key-back');assert.equal(actions()[0][1],'key-back');
evaluate('editMode=0');edge('key-accent');assert.deepStrictEqual(actions()[0],['section',undefined,undefined,0]);edge('key-slide');assert.deepStrictEqual(actions()[0],['section',undefined,undefined,1]);
nodes.get('function').emit('pointerdown');edge('key-down');edge('key-up');nodes.get('function').emit('pointerup');assert.deepStrictEqual(actions().map(a=>a[1]),['function','key-step','key-step','key-triplet','key-triplet','function']);
// Shift-click latches: pattern key held across a CLEAR click, released by clicking it again.
nodes.get('key-c').emit('pointerdown',{shiftKey:true});nodes.get('key-c').emit('pointerup');nodes.get('key-c').emit('blur');edge('clear');edge('key-c');assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['key-c','press'],['clear','press'],['clear','release'],['key-c','release']]);
evaluate('selection={pattern:3};editMode=0');nodes.get('clear').emit('pointerdown',{shiftKey:true});nodes.get('clear').emit('pointerup');assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['key-e','press'],['clear','press'],['clear','release'],['key-e','release']]);evaluate('selection=null');
nodes.get('function').emit('pointerdown',{shiftKey:true});edge('key-down');edge('key-down');edge('function');assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['function','press'],['key-step','press'],['key-step','release'],['key-step','press'],['key-step','release'],['function','release']]);
nodes.get('key-c').emit('pointerdown');nodes.get('key-c').emit('pointercancel');nodes.get('key-c').emit('lostpointercapture');assert.equal(actions().length,2);
for(const [name,count] of [['mode',4],['pattern-group',7]]){evaluate(`selectors.get('${name}').paint(${count-1})`);for(let value=0;value<count;value++){evaluate(`selectors.get('${name}').commit(${value})`);assert.deepStrictEqual(actions()[0],[name,undefined,undefined,value]);}}
// Dragging within one detent must not resend the position: each post is a switch turn that stops and resets.
for(const name of ['mode','pattern-group']){const k=`selectors.get('${name}')`;evaluate(`${k}.change(1)`);actions();for(let i=0;i<5;i++)evaluate(`${k}.change(1)`);assert.equal(actions().length,0);evaluate(`${k}.change(2)`);assert.deepStrictEqual(actions()[0],[name,undefined,undefined,2]);}
evaluate('window.ravetUpdate({params:{12:1},leds:{run:1,"step-1":2},selection:{mode:3,editMode:1,group:0,track:0,section:"A",pattern:1,step:4}})');assert.equal(nodes.get('led-run').dataset.on,'1');assert.equal(nodes.get('led-step-1').dataset.on,'1');assert(nodes.get('status').textContent.includes('Pattern Write'));evaluate('window.ravetUpdate({leds:{}})');assert(lamps.every(l=>l.dataset.on==='0'));
// Real host snapshots use one-based pattern numbers; every white key must form the CLEAR chord.
for(const [i,key] of ['key-c','key-d','key-e','key-f','key-g','key-a','key-b','key-c-up'].entries()){
  evaluate(`window.ravetUpdate({selection:{mode:3,editMode:0,group:3,track:6,section:"A",pattern:${i+1},step:1}})`);
  assert(nodes.get('status').textContent.includes(`Pattern Write · IVA pattern ${i+1} · step 1`));
  const clear=nodes.get('clear');clear.emit('pointerdown',{shiftKey:true});clear.emit('pointerup',{shiftKey:true});clear.emit('lostpointercapture');clear.emit('click',{detail:1,shiftKey:true});
  assert.deepStrictEqual(messages.splice(0).map(m=>JSON.parse(JSON.stringify(m))),[['press',key],['press','clear'],['release','clear'],['release',key]].map(([edge,key])=>({action:'button',key,edge,type:'panel'})));
  assert.equal(evaluate('held.size'),0);assert.equal(evaluate('latched.size'),0);
}
// Pattern Write submode buttons lock during RUN; local routing must agree with the editor.
for(const editMode of [0,1,2]){
  evaluate(`window.ravetUpdate({params:{12:1},selection:{mode:3,editMode:${editMode},group:3,track:6,section:"A",pattern:1,step:1}})`);
  for(const id of ['pitch-mode','time-mode','function','run-stop']){edge(id);assert.equal(evaluate('editMode'),editMode);}
  actions();
}
evaluate('window.ravetUpdate({params:{12:0},selection:{mode:3,editMode:2,group:3,track:6,section:"A",pattern:1,step:1}})');
edge('function');assert.equal(evaluate('editMode'),0);actions();
// Computer-keyboard shortcuts: physical codes, real holds for chords, repeats and Cmd ignored.
function key(type,code,extra={}){for(const f of windowListeners[type]||[])f({code,repeat:false,shiftKey:false,metaKey:false,ctrlKey:false,altKey:false,target:null,preventDefault(){},stopPropagation(){},...extra});}
evaluate('editMode=0;selection={pattern:2}');actions();
key('keydown','KeyA');key('keydown','KeyA',{repeat:true});key('keyup','KeyA');key('keydown','KeyK');key('keyup','KeyK');key('keydown','KeyW');key('keyup','KeyW');
assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['key-c','press'],['key-c','release'],['key-c-up','press'],['key-c-up','release'],['key-c-sharp','press'],['key-c-sharp','release']]);
key('keydown','Digit2');key('keydown','KeyZ');key('keyup','KeyZ');key('keyup','Digit2');
assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['function','press'],['key-step','press'],['key-step','release'],['function','release']]);
key('keydown','Digit1',{shiftKey:true});key('keyup','Digit1');
assert.deepStrictEqual(actions().map(a=>a.slice(1,3)),[['key-d','press'],['clear','press'],['clear','release'],['key-d','release']]);
key('keydown','KeyA',{metaKey:true});key('keydown','Space',{target:{classList:{contains:c=>c==='hit'}}});assert.equal(actions().length,0);
key('keydown','Space');key('keyup','Space');key('keydown','Period');key('keyup','Period');key('keydown','Comma');key('keyup','Comma');key('keydown','Enter');key('keydown','Backspace');
assert.deepStrictEqual(actions().filter(a=>a[0]==='button').map(a=>a[1]),['run-stop','run-stop','tap','tap','key-back','key-back']);
// Pattern tools: seeded randomize, undo, their shortcuts, and no use in the track modes.
const seeded=m=>m.type==='panel'&&m.action==='randomize'&&Number.isInteger(m.value)&&m.value>=0&&m.value<65536;
nodes.get('randomize').emit('click');key('keydown','KeyR');key('keydown','KeyR',{repeat:true});key('keydown','KeyR',{metaKey:true});
{const sent=messages.splice(0);assert.equal(sent.length,2);assert(sent.every(seeded));}
nodes.get('undo-randomize').emit('click');key('keydown','KeyR',{shiftKey:true});
assert.deepStrictEqual(messages.splice(0).map(m=>JSON.parse(JSON.stringify(m))),[{action:'undo-randomize',type:'panel'},{action:'undo-randomize',type:'panel'}]);
for(const mode of [0,1,2,3]){evaluate(`window.ravetUpdate({selection:{mode:${mode},editMode:0,group:0,track:0,section:"A",pattern:1,step:1}})`);for(const id of ['randomize','undo-randomize'])assert.equal(nodes.get(id).disabled,mode<2);}
// Length: relative clicks, snapshot readout, limits, no use in the track modes, no equal rewrites.
{const at=(mode,length)=>evaluate(`window.ravetUpdate({selection:{mode:${mode},editMode:0,group:0,track:0,section:"A",pattern:1,step:1,length:${length}}})`),off=()=>['shorten','lengthen'].map(id=>nodes.get(id).disabled),label=nodes.get('pattern-length');
at(2,12);assert.equal(label.textContent,'12');assert.deepStrictEqual(off(),[false,false]);at(3,1);assert.deepStrictEqual(off(),[true,false]);at(3,16);assert.deepStrictEqual(off(),[false,true]);at(1,12);assert.deepStrictEqual(off(),[true,true]);
let writes=0,text=label.textContent;Object.defineProperty(label,'textContent',{configurable:true,get:()=>text,set:v=>{text=v;writes++;}});at(2,12);assert.equal(writes,0);at(2,11);assert.equal(writes,1);
nodes.get('shorten').emit('click');nodes.get('shorten').emit('click');nodes.get('lengthen').emit('click');assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.action,Object.keys(m).length]),[['panel','shorten',2],['panel','shorten',2],['panel','lengthen',2]]);}
// Shift: buttons and keys O and P, and no use in the track modes.
{const at=mode=>evaluate(`window.ravetUpdate({selection:{mode:${mode},editMode:0,group:0,track:0,section:"A",pattern:1,step:1,length:16}})`);
for(const [id,code] of [['shift-earlier','KeyO'],['shift-later','KeyP']]){nodes.get(id).emit('click');key('keydown',code);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.action,Object.keys(m).length]),[['panel',id,2],['panel',id,2]]);for(const mode of [0,1,2,3]){at(mode);assert.equal(nodes.get(id).disabled,mode<2);}}}
// LFOs: knobs post like the others; each lamp follows its own phase and amount, and stops with the snapshots.
{const glow=n=>Number(nodes.get('lfo-glow-'+n).style.opacity),frame=t=>{clock.now=t;for(const f of frames.splice(0))f(t);},near=(a,b)=>assert(Math.abs(a-b)<0.02,`${a} ~ ${b}`);
for(const id of [14,16,18,20]){evaluate(`controls.get(${id}).commit(0.25)`);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',0.25]]);}
const send=(params,lfo)=>evaluate(`window.ravetUpdate({params:${JSON.stringify(params)},lfo:${JSON.stringify(lfo)}})`);
send({13:0.5,14:1,15:0,16:1},[null,null,null,null]);assert.equal(frames.length,0);assert.equal(nodes.get('param-13').attrs['aria-valuetext'],'1.00 Hz');assert.equal(nodes.get('param-15').attrs['aria-valuetext'],'0.05 Hz');
send({},[0,0.25,null,null]);assert.equal(frames.length,1);frame(0);near(glow(0),0.5);near(glow(1),1);frame(250);near(glow(0),1);near(glow(1),0.975);assert.equal(glow(2),0);assert.equal(glow(3),0);
send({14:0.25,20:1},[0.25,null,null,0.75]);assert.equal(frames.length,1);frame(250);near(glow(0),0.5);assert.equal(glow(1),0);near(glow(3),0);frame(500);near(glow(0),0.25);
frame(700);for(const n of [0,1,2,3])assert.equal(glow(n),0);assert.equal(frames.length,0);}
// Saturator and distortion knobs start off, fully wet and at centre tone, and post like the others.
assert.deepStrictEqual([21,22,23,24].map(id=>nodes.get('param-'+id).attrs['aria-valuetext']),['0.0','10.0','0.0','5.0']);
for(const id of [21,22,23,24]){evaluate(`controls.get(${id}).commit(0.25)`);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',0.25]]);}
// Phaser, chorus and delay start off, and post like the others. The delay time reads as a note value.
{const text=()=>[31,32,33,34,35,36,37,38,39,40].map(id=>nodes.get('param-'+id).attrs['aria-valuetext']);assert.deepStrictEqual(text(),['0.50 Hz','4.0','0.0','0.50 Hz','0.0','1/8D','4.0','5.0','5.0','0.0']);assert.equal(nodes.get('readout-36').textContent,'1/8D');
for(let id=31;id<=40;id++){evaluate(`controls.get(${id}).commit(1)`);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',1]]);}
assert.equal(text()[0],'5.00 Hz');assert.equal(text()[5],'1/2');}
// Mutate: ordinary edits within the amount, limits and range; Shift-click returns; zero does nothing.
{const press=(id,shiftKey=false)=>{nodes.get(id).emit('click',{shiftKey});return messages.splice(0);},value=id=>evaluate(`controls.get(${id}).current`),set=(id,v)=>{evaluate(`controls.get(${id}).commit(${v})`);messages.splice(0);};
const synth=[2,3,4,5,6,13,14,15,16,17,18,19,20,25,26,27,28,29],fx=[21,22,23,24,31,32,33,34,35,36,37,38,39,40],before=new Map([...synth,...fx,1,7,8].map(id=>[id,value(id)]));
assert.equal(nodes.get('readout-41').textContent,'20%');assert.equal(nodes.get('readout-43').textContent,'100%');
evaluate('controls.get(43).commit(0.25)');assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',0.25]]);
for(const [code,ids] of [['KeyM',synth],['KeyN',fx]]){const was=ids.map(value);key('keydown',code,{metaKey:true});key('keydown',code,{repeat:true});assert.equal(messages.length,0);key('keydown',code);assert(messages.splice(0).length>=10);assert(ids.some((id,n)=>value(id)!==was[n]));key('keydown',code,{shiftKey:true});assert.deepStrictEqual(ids.map(value),was);messages.splice(0);}
for(const [name,amount,ids] of [['mutate-synth',41,synth],['mutate-fx',42,fx]]){
set(amount,0);assert.equal(press(name).length,0);set(amount,0.1);
for(let n=0;n<200;n++){const was=new Map(ids.map(id=>[id,value(id)])),sent=press(name);assert(sent.length>=10&&sent.every(m=>m.type==='edit'));
for(const id of ids){assert(Math.abs(value(id)-was.get(id))<=0.1+1e-9&&value(id)>=0&&value(id)<=1,`${id}`);}
press(name,true);for(const id of ids)assert.equal(value(id),was.get(id));}
set(amount,1);for(let n=0;n<40;n++)press(name);for(const [id,top] of Object.entries(evaluate('limits')))if(ids.includes(Number(id)))assert(value(id)<=Math.max(top,before.get(Number(id))),`${id}`);
for(let n=0;n<45;n++)press(name,true);for(const id of ids)assert.equal(value(id),before.get(id));assert.equal(press(name,true).length,0);}
for(const id of [1,7,8])assert.equal(value(id),before.get(id));}
// Modification knobs rest at the original circuit's values, and a double-click returns there.
{const text=()=>[25,26,27,28,29].map(id=>nodes.get('param-'+id).attrs['aria-valuetext']),original=['23 ms','68 ms','1.57 s','50 %','100 %'];assert.deepStrictEqual(text(),original);
for(const id of [25,26,27,28,29]){evaluate(`controls.get(${id}).commit(1)`);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',1]]);}
assert.deepStrictEqual(text(),['278 ms','678 ms','6.30 s','95 %','200 %']);
for(const id of [25,26,27,28,29]){evaluate(`controls.get(${id}).commit(controls.get(${id}).defaultValue)`);assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.value]),[['edit',0.5]]);}
assert.deepStrictEqual(text(),original);}
// Panel theme: a stored parameter that recolours the page; an unchanged one is not written again.
{const panel=nodes.get('panel');evaluate('window.ravetUpdate({params:{30:1}})');assert.equal(panel.dataset.theme,'night');evaluate('window.ravetUpdate({params:{2:0.5}})');assert.equal(panel.dataset.theme,'night');evaluate('window.ravetUpdate({params:{30:0}})');assert.equal(panel.dataset.theme,'acid');
nodes.get('theme').checked=true;nodes.get('theme').emit('change');assert.equal(panel.dataset.theme,'night');}
// The numbers and words around the selectors are clickable, light up, and also post only changes.
evaluate("selectors.get('mode').paint(2)");messages.length=0;nodes.get('mode-3').emit('click');nodes.get('mode-3').emit('click');nodes.get('group-4').emit('click');assert.deepStrictEqual(messages.splice(0).map(m=>[m.action,m.value]),[['mode',3],['pattern-group',4]]);assert.equal(nodes.get('mode-3').dataset.on,'1');assert.equal(nodes.get('mode-2').dataset.on,'0');
// Shift or Alt pressed or released during a drag re-anchors it at the last position, so nothing jumps.
{const knob=evaluate('controls.get(2)'),node=nodes.get('param-2'),value=y=>knob.origin+(knob.originY-y)/(knob.fine?1500:150),move=(clientY,fine)=>{node.emit('pointermove',{clientY,altKey:fine});knob.fine=fine;return Math.round(value(clientY)*10000)/10000;};
knob.pointer=null;node.emit('pointerdown',{clientY:100});Object.assign(knob,{pointer:1,origin:0.5,originY:100});
assert.equal(move(70,false),0.7);assert.equal(move(70,true),0.7);assert.equal(move(55,true),0.71);assert.equal(move(55,false),0.71);assert.equal(move(40,false),0.81);knob.pointer=null;}
// Randomize settings: toggle, snapshot, one message per finished change, no snap-back while dragging.
const settings=nodes.get('random-settings'),density=nodes.get('random-density'),plain=()=>messages.splice(0).map(m=>JSON.parse(JSON.stringify(m)));
settings.hidden=true;nodes.get('random-open').emit('click');assert.equal(settings.hidden,false);assert.equal(nodes.get('random-open').attrs['aria-expanded'],'true');
evaluate('window.ravetUpdate({random:{scale:4,key:9,density:78,root:45,accents:28,slides:22,octaves:40,ties:15}})');
assert.equal(nodes.get('random-scale').value,'4');assert.equal(nodes.get('random-key').value,'9');assert.equal(density.value,'78');assert.equal(nodes.get('random-density-value').textContent,'78%');
{const label=nodes.get('random-density-value');let writes=0,text=label.textContent;Object.defineProperty(label,'textContent',{configurable:true,get:()=>text,set:v=>{text=v;writes++;}});
evaluate('window.ravetUpdate({random:{density:78}})');assert.equal(writes,0);evaluate('window.ravetUpdate({random:{density:79}})');assert.equal(writes,1);}
density.value='30';density.emit('input');evaluate('window.ravetUpdate({random:{density:78}})');assert.equal(density.value,'30');assert.equal(nodes.get('random-density-value').textContent,'30%');assert.equal(messages.length,0);
density.emit('change');assert.deepStrictEqual(plain(),[{action:'random-setting',key:'density',value:30,type:'panel'}]);
evaluate('window.ravetUpdate({random:{density:55}})');assert.equal(density.value,'55');
// Sliders follow the wheel and Shift like the knobs; macOS reports Shift and a mouse wheel as sideways.
{const slider=nodes.get('random-slides');slider.value='22';const wheel=e=>slider.emit('wheel',{deltaY:0,deltaX:0,...e}),sent=()=>plain().map(m=>[m.key,m.value]);
wheel({deltaY:-1});wheel({deltaY:-1});wheel({deltaY:1});assert.deepStrictEqual(sent(),[['slides',23],['slides',24],['slides',23]]);
for(let i=0;i<4;i++)wheel({deltaX:-1,shiftKey:true});assert.deepStrictEqual(sent(),[]);wheel({deltaX:-1,shiftKey:true});assert.deepStrictEqual(sent(),[['slides',24]]);wheel({});assert.deepStrictEqual(sent(),[]);
slider.value='100';wheel({deltaY:-1});assert.deepStrictEqual(sent(),[]);
// Dragging: taken by the thumb it does not jump, Shift is ten times finer, one message at the end; the track jumps.
slider.value='50';slider.offsetWidth=116;slider.getBoundingClientRect=()=>({left:0,width:116});
slider.emit('pointerdown',{clientX:60});slider.emit('pointermove',{clientX:70});assert.equal(slider.value,'60');slider.emit('pointermove',{clientX:90,shiftKey:true});assert.equal(slider.value,'62');
evaluate('window.ravetUpdate({random:{slides:50}})');assert.equal(slider.value,'62');assert.deepStrictEqual(sent(),[]);slider.emit('pointerup');slider.emit('lostpointercapture');assert.deepStrictEqual(sent(),[['slides',62]]);
slider.emit('pointerdown',{clientX:28});slider.emit('pointerup');assert.deepStrictEqual(sent(),[['slides',20]]);
const knob=nodes.get('param-2');evaluate('controls.get(2).current=0.5');knob.emit('wheel',{deltaY:0,deltaX:-1,shiftKey:true});assert.deepStrictEqual(messages.splice(0).map(m=>Math.round(m.value*1000)),[501]);knob.emit('wheel',{deltaY:0,deltaX:0});assert.equal(messages.length,0);}
nodes.get('random-reset').emit('click');assert.deepStrictEqual(plain(),[{action:'random-reset',type:'panel'}]);
key('keydown','Escape');assert.equal(settings.hidden,true);nodes.get('random-open').emit('click');nodes.get('random-close').emit('click');assert.equal(settings.hidden,true);
// Info: opens, closes with Escape, and links post only their name.
{const info=nodes.get('info');info.hidden=true;nodes.get('info-open').emit('click');assert.equal(info.hidden,false);key('keydown','Escape');assert.equal(info.hidden,true);messages.splice(0);
for(const link of links)link.emit('click');assert.deepStrictEqual(messages.splice(0).map(m=>[m.type,m.key,Object.keys(m).length]),links.map(l=>['link',l.dataset.link,2]));}
evaluate('selection=null');
console.log('Panel wiring checks passed: edges, pattern tools, artwork bindings, sections, secondary keys, selectors, LEDs/status.');
