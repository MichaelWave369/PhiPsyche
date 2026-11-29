"use strict";
const $ = id => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
let busy = false, state = null, activeRun = null;
let serial = 0;
const selected = new Set();
const status = text => { $("status").textContent = text; };
const value = id => $(id).value;
const number = id => Number(value(id));
const ids = () => [...selected].join(",");
const text = (tag, value, cls) => {
  const node = document.createElement(tag);
  node.textContent = String(value ?? "");
  if (cls) node.className = cls;
  return node;
};
function card(title, content) {
  const node = document.createElement("article");
  node.className = "record";
  node.append(text("strong", title), text("pre", content));
  return node;
}
function button(label, handler) {
  const b = text("button", label);
  b.addEventListener("click", handler);
  b.disabled = busy || !invoke;
  return b;
}
function showReflection(container, r) {
  container.replaceChildren();
  if (!r) { container.append(text("p", "No completed reflection.")); return; }
  container.append(card(r.exchange.mode === "dream" ? "Dream · imaginative fiction" : r.exchange.mode,
    "Input: " + r.exchange.input + "\n\n" + r.exchange.output));
  for (const p of r.perspectives || []) container.append(card("Council draft · " + p.mode, p.text));
  for (const s of r.sources || []) container.append(card("Unverified source · " + s.journal + " · line " + s.line,
    "User: " + s.input_excerpt + "\nGenerated: " + s.output_excerpt));
}
function showSelection() { $("selection").textContent = selected.size ? "Selected lines: " + ids() : "No selected entries"; }
function showGraph(links) {
  const graph = $("graph");
  graph.replaceChildren();
  const ns = "http://www.w3.org/2000/svg";
  const nodes = [...new Set(links.flatMap(l => [l.left,l.right]))].sort((a,b)=>a-b);
  const pos = new Map(nodes.map((id,i) => {
    const t = (i / nodes.length) * Math.PI * 2 - Math.PI / 2;
    return [id,[320 + 245*Math.cos(t),180 + 135*Math.sin(t)]];
  }));
  const svg = (tag, attrs) => {
    const el = document.createElementNS(ns,tag);
    for (const [k,v] of Object.entries(attrs)) el.setAttribute(k,String(v));
    return el;
  };
  for (const l of links) {
    const [x1,y1]=pos.get(l.left),[x2,y2]=pos.get(l.right);
    graph.append(svg("line",{x1,y1,x2,y2}));
  }
  for (const id of nodes) {
    const [x,y]=pos.get(id);
    const g=svg("g",{});
    g.append(svg("circle",{cx:x,cy:y,r:19}));
    const label=svg("text",{x,y:y+5,"text-anchor":"middle"});
    label.textContent=String(id);
    g.append(label);graph.append(g);
  }
}
function render(s) {
  state=s;
  updateWorkspaceSummary();
  $("active-provider").textContent="Active inference: "+s.model;
  $("res-available").textContent="Staged non-dream line IDs: "+(s.entries.filter(e=>e.mode!=="dream").map(e=>e.line).join(", ")||"none")+". For snapshot IDs, use Continuum Search / refresh.";
  const valid = new Set(s.entries.filter(e=>e.mode!=="dream").map(e=>e.line));
  for(const id of selected) if(!valid.has(id)) selected.delete(id);
  $("history").replaceChildren(...s.history.map(e=>card(e.mode,"You: "+e.input+"\n\nPhiPsyche: "+e.output)));
  showReflection($("last"),s.last);
  $("entries").replaceChildren();
  for(const e of s.entries) {
    const node=card("Line "+e.line+" · "+e.mode,e.preview);
    const label=document.createElement("label"),check=document.createElement("input");
    check.type="checkbox";check.checked=selected.has(e.line);
    check.disabled=busy||e.mode==="dream";
    check.addEventListener("change",()=>{
      if(check.checked&&selected.size>=3){check.checked=false;status("Choose at most three records.");return;}
      if(check.checked)selected.add(e.line);else selected.delete(e.line);
      showSelection();
    });
    label.append(check,text("span",e.mode==="dream"?"Fiction: inspection only":"Select for explicit use"));
    node.append(label,button("Inspect",()=>run({kind:"inspect",line:e.line},"Inspected line.",d=>showReflection($("inspection"),d))));
    if(e.mode!=="dream") node.append(button("Related",()=>run({kind:"related",line:e.line},"Related entries.",showHits)));
    $("entries").append(node);
  }
  showSelection();showGraph(s.links);
  $("links").replaceChildren(...s.links.map(l=>card(l.left+" ↔ "+l.right+" · score "+l.score,l.terms.join(", "))));
  $("themes").textContent=s.themes.map(([t,n])=>t+" ("+n+")").join(" · ")||"No recurring terms.";
  $("tree").replaceChildren();$("pending").replaceChildren();
  if(s.lineage) {
    const r=s.lineage.root;
    $("tree").append(card("Root 0 · unverified excerpt · "+r.journal+" line "+r.line,r.input_excerpt+"\n\n"+r.output_excerpt));
    for(const r of s.lineage.revisions) $("tree").append(card("Revision "+r.id+" ← "+r.parent+" · "+JSON.stringify(r.origin),r.text));
    if(s.lineage.pending) $("pending").append(card("Pending · NOT accepted",s.lineage.pending.text));
  }
}
function showHits(hits) {
  $("hits").replaceChildren();
  if(!hits?.length) $("hits").append(text("p","No lexical matches."));
  for(const h of hits||[]) $("hits").append(card("Line "+h.line+" · score "+h.score,h.terms.join(", ")));
}
function setBusy(v) {
  busy=v;
  for(const el of document.querySelectorAll("button,input,select,textarea")) el.disabled=el.matches("[data-tab]")?false:v||!invoke;
  updateWorkspaceSummary();
  $("cancel").disabled=true;
  $("log-save").disabled=v||!invoke||!logPacket;
  $("tri-save").disabled=v||!invoke||!triPacket;
  $("tri-plan").disabled=v||!invoke||!triPacket;
  $("tri-plan-save").disabled=v||!invoke||!triPlan;
  if(!v&&state) {
    for(const [i,e] of state.entries.entries()) {
      const check=$("entries").querySelectorAll("input")[i];
      if(check&&e.mode==="dream")check.disabled=true;
    }
    $("accept").disabled=!state.lineage?.pending;
    $("reject").disabled=!state.lineage?.pending;
    $("save").disabled=!state.last;
    $("archive-save-session").disabled=!state.history.length;
    $("archive-save-dream").disabled=state.last?.exchange?.mode!=="dream";
  }
}
async function streamRun(action,success) {
  if(busy||!invoke)return;
  const Channel=window.__TAURI__?.core?.Channel;
  if(!Channel){status("Streaming channel unavailable.");return;}
  const runId=String(Date.now())+"-"+String(++serial);
  const channel=new Channel();
  let stage=null, body=null;
  activeRun=runId;
  $("stream-preview").replaceChildren();
  $("stream-panel").hidden=false;
  setBusy(true);
  status("Starting local generation…");
  channel.onmessage=notice=>{
    if(activeRun!==runId)return;
    if(notice.kind==="started"){$("cancel").disabled=false;status("Generating locally…");return;}
    const event=notice.event;
    if(!event)return;
    if(event.kind==="stage"){
      stage=event.mode;
      const node=card("In progress · "+stage,"");
      body=node.querySelector("pre");$("stream-preview").append(node);
      status("Generating · "+stage+(state?.model?.startsWith("Ollama")?" (waiting for validated answer)":""));
    }else if(event.kind==="delta"&&stage===event.mode&&body){
      body.textContent+=event.text;
    }
  };
  try{
    const reply=await invoke("stream",{runId,action,onEvent:channel});
    render(reply.state);
    $("stream-preview").replaceChildren();
    $("stream-panel").hidden=true;
    status(success);
  }catch(e){
    $("stream-preview").replaceChildren();
    $("stream-panel").hidden=true;
    try{const fresh=await invoke("dispatch",{action:{kind:"view"}});render(fresh.state||fresh);}catch{}
    status("Generation not saved: "+String(e));
  }finally{
    activeRun=null;setBusy(false);$("cancel").disabled=true;
  }
}
async function archiveRun(action,success,detail) {
  if(busy||!invoke)return;
  setBusy(true);status("Working with local archive…");
  try {
    const reply=await invoke("archive_command",{action});
    render(reply.state);
    if(detail)detail(reply.detail);
    status(success);
  }catch(e){status("Archive error: "+String(e));}
  finally{setBusy(false);}
}
function showArchive(data) {
  $("archive-sessions").replaceChildren();
  $("archive-dreams").replaceChildren();
  for(const entry of data.sessions){
    const node=card("Session "+entry.id+" · "+entry.title,
      "Model at save: "+entry.model+" · "+entry.created+" UTC"+(entry.parent?" · Parent "+entry.parent:""));
    node.append(button("Open",()=>{
      if(confirm("Replace active chat with this saved context? The current model stays selected.")){
        archiveRun({kind:"open_session",id:entry.id},"Saved context restored.",()=>{
          $("archive-parent").value=String(entry.id);
        });
      }
    }),button("Delete",()=>{
      if(confirm("Delete this saved snapshot? Child snapshots remain; active chat and backups are unchanged.")){
        archiveRun({kind:"delete_session",id:entry.id},"Snapshot deleted. Refresh to list.",()=>{
          clearResonance();
          $("archive-sessions").replaceChildren();$("archive-dreams").replaceChildren();
          if(value("archive-parent")===String(entry.id))$("archive-parent").value="";
        });
      }
    }));
    $("archive-sessions").append(node);
  }
  for(const entry of data.dreams){
    const node=card("Dream "+entry.id+" · "+entry.title,"Model at save: "+entry.model+" · "+entry.created+" UTC");
    node.append(button("Inspect fiction",()=>archiveRun({kind:"inspect_dream",id:entry.id},"Archived dream inspected.",d=>showReflection($("archive-inspect"),d))),
      button("Delete",()=>{
        if(confirm("Delete this archived dream? Other copies are unchanged.")){
          archiveRun({kind:"delete_dream",id:entry.id},"Dream deleted. Refresh to list.",()=>{
            $("archive-dreams").replaceChildren();$("archive-sessions").replaceChildren();$("archive-inspect").replaceChildren();
          });
        }
      }));
    $("archive-dreams").append(node);
  }
  if(!data.sessions.length)$("archive-sessions").append(text("p","No matching sessions."));
  if(!data.dreams.length)$("archive-dreams").append(text("p","No matching dreams."));
}
async function run(action,success,detail) {
  if(busy||!invoke)return;
  setBusy(true);status("Working locally…");
  try {
    const reply=await invoke("dispatch",{action});
    render(reply.state||reply);
    if(detail)detail(reply.detail);
    status(success||"Ready.");
  } catch(e) {
    try {const fresh=await invoke("dispatch",{action:{kind:"view"}});render(fresh.state||fresh);}catch{}
    status("Error: "+String(e));
  } finally {setBusy(false);}
}
function clearResonance(){
  for(const id of ["res-summary","res-map","res-semantic","res-lexical","res-inspect"])$(id).replaceChildren();
}
function sourceLabel(source){
  return source.kind==="session"?"Snapshot "+source.session_id+" · exchange "+source.exchange:"Journal line "+source.line;
}
function renderResonance(data){
  const c=data.comparison, sources=new Map(data.sources.map(s=>[s.line,s]));
  $("res-summary").append(card("Compared "+c.scope.length+" inputs","Threshold "+c.threshold+" · rankings are not evidence; no automatic selection."));
  function inspect(line){
    const source=sources.get(line);
    $("res-inspect").replaceChildren(card(sourceLabel(source)+" · unverified user input",source.input));
  }
  for(const hit of c.semantic){
    const source=sources.get(hit.line);
    const node=card(sourceLabel(source),"Cosine "+hit.cosine.toFixed(4));
    node.append(button("Inspect input",()=>inspect(hit.line)));
    $("res-semantic").append(node);
  }
  for(const [rank,line] of c.lexical.entries()){
    const node=card(sourceLabel(sources.get(line)),"Rank "+(rank+1)+" · shared words");
    node.append(button("Inspect input",()=>inspect(line)));
    $("res-lexical").append(node);
  }
  if(!c.semantic.length)$("res-semantic").append(text("p","No result met the threshold."));
  if(!c.lexical.length)$("res-lexical").append(text("p","No shared-word matches."));
  const graph=$("res-map"), ns="http://www.w3.org/2000/svg";
  const svg=(tag,attrs)=>{
    const el=document.createElementNS(ns,tag);
    for(const [k,v] of Object.entries(attrs))el.setAttribute(k,String(v));
    return el;
  };
  const center=svg("circle",{cx:320,cy:180,r:32,class:"res-center"});
  graph.append(center);
  const label=svg("text",{x:320,y:185,"text-anchor":"middle"});label.textContent="Query";graph.append(label);
  c.semantic.forEach((h,i)=>{
    const angle=i*2*Math.PI/c.semantic.length-Math.PI/2;
    const x=320+240*Math.cos(angle),y=180+130*Math.sin(angle);
    const edge=svg("line",{x1:320,y1:180,x2:x,y2:y,class:"res-edge"});
    graph.insertBefore(edge,center);
    const g=svg("g",{role:"button",tabindex:0,"aria-label":"Inspect "+sourceLabel(sources.get(h.line))});
    const title=svg("title",{});title.textContent=sourceLabel(sources.get(h.line))+" · cosine "+h.cosine.toFixed(4);
    const circle=svg("circle",{cx:x,cy:y,r:25,class:"res-node"});
    const t=svg("text",{x,y:y+5,"text-anchor":"middle"});t.textContent=String(i+1);
    g.append(title,circle,t);
    g.addEventListener("click",()=>{if(!busy)inspect(h.line);});
    g.addEventListener("keydown",event=>{if(!busy&&(event.key==="Enter"||event.key===" ")){event.preventDefault();inspect(h.line);}});
    graph.append(g);
  });
}
async function discoverRun(){
  if(busy||!invoke)return;
  const kind=value("res-scope"), ids=value("res-ids").trim();
  const threshold=Number(value("res-threshold"));
  if(!ids||!value("res-query").trim()||!value("res-threshold").trim()||!Number.isFinite(threshold)||threshold < -1||threshold > 1){
    status("Enter scope IDs, a query and a threshold from -1 to 1.");return;
  }
  if(!confirm("Send the query and user-input text from "+kind+" IDs "+ids+" to your installed local Ollama embedding model?"))return;
  clearResonance();setBusy(true);status("Comparing selected sources locally…");
  try{
    const data=await invoke("discover",{request:{scope:{kind,ids},model:value("res-model"),query:value("res-query"),threshold}});
    renderResonance(data);status("Comparison complete; no chat or archive changes.");
  }catch(e){clearResonance();status("Discovery failed: "+String(e));}
  finally{setBusy(false);}
}
let inventoryProvider=null;
function resetDiagnostics(){
  inventoryProvider=null;
  $("diag-inventory").replaceChildren();
  $("diag-result").replaceChildren();
  const option=text("option","Check inventory first");
  option.value="";
  $("diag-model").replaceChildren(option);
}
async function diagnosticsRun(smoke){
  if(busy||!invoke)return;
  const provider=value("diag-provider"),model=value("diag-model");
  if(smoke&&(!model||inventoryProvider!==provider)){status("Check inventory and select a model first.");return;}
  if(smoke&&!confirm("Send a fixed synthetic prompt to the selected local provider? No conversation or memory is included."))return;
  if(!smoke)resetDiagnostics();
  $("diag-result").replaceChildren();
  setBusy(true);status(smoke?"Testing local generation…":"Checking local model inventory…");
  try{
    const result=await invoke("provider_diagnostics",{provider,model:smoke?model:null});
    if(smoke){
      $("diag-result").append(card("Synthetic stream completed",
        "Total: "+result.elapsed_ms+" ms\nFirst nonempty delta: "+result.first_delta_ms+" ms\nOutput: "+result.response_chars+" characters, "+result.delta_count+" deltas\nEnd-to-end: "+result.chars_per_second.toFixed(2)+" characters/s"));
    }else{
      inventoryProvider=provider;
      $("diag-inventory").append(card(result.provider+" responded",result.endpoint+"\n"+result.model_ids.length+" advertised models · "+result.elapsed_ms+" ms"));
      for(const id of result.model_ids){const o=text("option",id);o.value=id;$("diag-model").append(o);}
    }
    status("Diagnostic complete; no workspace changes.");
  }catch(e){status("Diagnostic failed: "+String(e));}
  finally{setBusy(false);}
}
let triPacket=null,triPlan=null;
function clearTriPlan(){
  triPlan=null;$("tri-plan-preview").replaceChildren();$("tri-plan-save").disabled=true;
}
function clearTriPacket(){
  triPacket=null;clearTriPlan();$("tri-preview").replaceChildren();$("tri-buddy").replaceChildren();
  $("tri-save").disabled=true;$("tri-plan").disabled=true;updateWorkspaceSummary();
}
function clearTrinity(){
  clearTriPacket();for(const id of ["tri-note","tri-source","tri-file","tri-packet-path","tri-blob","tri-reason","tri-plan-path"])$(id).value="";
}
function triRender(result){
  triPacket=result.packet;clearTriPlan();
  $("tri-preview").replaceChildren(card("Exact reviewed packet · authority none",result.packet));
  $("tri-buddy").replaceChildren(card("Manual note",result.buddy.text),card("Unverified source label",result.buddy.source_ref));
}
async function triRun(action,success,renderResult){
  if(busy||!invoke)return;
  setBusy(true);status("Validating offline handoff…");
  try{const result=await invoke("trinity_handoff",{action});if(renderResult)renderResult(result);status(success);}
  catch(e){status("Handoff failed: "+String(e));}
  finally{setBusy(false);}
}
function triBindings(){
  for(const id of ["tri-note","tri-source"])$(id).addEventListener("input",clearTriPacket);
  for(const id of ["tri-blob","tri-reason"])$(id).addEventListener("input",clearTriPlan);
  wire("tri-clear",()=>{clearTrinity();status("Handoff cleared from RAM; exported files unchanged.");});
  wire("tri-prepare",()=>{
    clearTriPacket();$("tri-file").value="";
    triRun({kind:"prepare",content:value("tri-note"),source_ref:value("tri-source")},"Packet prepared; review exact content.",triRender);
  });
  $("tri-file").addEventListener("change",async()=>{
    if(busy||!invoke)return;
    clearTriPacket();$("tri-note").value="";$("tri-source").value="";
    const f=$("tri-file").files[0];if(!f)return;
    if(f.size>32768){status("Packet exceeds 32 KiB.");return;}
    setBusy(true);
    try{
      const packet=new TextDecoder("utf-8",{fatal:true}).decode(await f.arrayBuffer());
      const result=await invoke("trinity_handoff",{action:{kind:"inspect",packet}});
      triRender(result);status("Imported packet inspected; no authority granted.");
    }catch(e){status("Packet inspection failed: "+String(e));}
    finally{setBusy(false);}
  });
  wire("tri-save",()=>{
    if(!triPacket||!confirm("Export the exact reviewed plaintext packet to a new local file?"))return;
    triRun({kind:"save_packet",packet:triPacket,path:value("tri-packet-path")},"Packet exported; no memory writes.");
  });
  wire("tri-plan",()=>{
    if(!triPacket)return;clearTriPlan();
    const blob=value("tri-blob"),reason=value("tri-reason");
    triRun({kind:"preview_plan",packet:triPacket,blob,reason},"Unapproved plan prepared; review exact fields.",result=>{
      triPlan={packet:triPacket,blob,reason};
      $("tri-plan-preview").replaceChildren(card("Unapproved ENTER plan",JSON.stringify(result.plan,null,2)));
    });
  });
  wire("tri-plan-save",()=>{
    if(!triPlan||!confirm("Export the exact reviewed unapproved plan? Native approval is still required."))return;
    triRun({kind:"save_plan",...triPlan,path:value("tri-plan-path")},"Unapproved plan exported; no memory writes.");
  });
}

let logPacket=null;
const logFields=["hypothesis","alternative","prediction","falsifier","method","rationale"];
function clearLogos(){
  logPacket=null;$("log-history").replaceChildren();$("log-save").disabled=true;
  const o=text("option","No dossier");o.value="";$("log-parent").replaceChildren(o);
  for(const k of logFields)$("log-"+k).value="";
  for(const id of ["log-description","log-source","log-path","log-file","log-relation"])$(id).value="";
  $("log-confidence").value="undecided";updateWorkspaceSummary();
}
function logosRender(result){
  logPacket=result.packet;$("log-history").replaceChildren();$("log-parent").replaceChildren();
  for(const r of result.revisions){
    const opt=text("option","Revision "+r.id);opt.value=String(r.id);$("log-parent").append(opt);
    const node=card("Revision "+r.id+" · "+(r.parent===null?"root":"parent "+r.parent)+" · unverified",JSON.stringify(r.draft,null,2));
    node.append(button("Use as new draft",()=>{
      for(const k of logFields)$("log-"+k).value=r.draft[k];
      $("log-confidence").value=r.draft.confidence;
      $("log-parent").value=String(r.id);
      // An old observation must not silently become a new observation.
      $("log-relation").value="";$("log-description").value="";$("log-source").value="";
    }));$("log-history").append(node);
  }
  $("log-parent").value=String(result.revisions.at(-1).id);
}
async function logosRun(action,message,cb){
  if(busy||!invoke)return;
  setBusy(true);
  try{const result=await invoke("logos_research",{action});if(cb)cb(result);status(message);}
  catch(e){status("Research action failed: "+String(e));}
  finally{setBusy(false);}
}
function logosBindings(){
  wire("log-commit",()=>{
    const draft=Object.fromEntries(logFields.map(k=>[k,value("log-"+k)]));
    const relation=value("log-relation");
    if(!relation&&(value("log-description").trim()||value("log-source").trim())){status("Select an observation relation or clear observation fields.");return;}
    draft.confidence=value("log-confidence");
    draft.observation=relation?{relation,description:value("log-description"),source_ref:value("log-source")}:null;
    if(!confirm("Commit this operator-declared research revision? It is not verified evidence."))return;
    logosRun(logPacket?{kind:"append",packet:logPacket,parent:Number(value("log-parent")),draft}:{kind:"start",draft},"Revision committed locally in RAM.",r=>{
      logosRender(r);$("log-relation").value="";$("log-description").value="";$("log-source").value="";
    });
  });
  wire("log-save",()=>{
    if(!logPacket||!confirm("Export committed revisions only to a new plaintext file? Uncommitted drafts are excluded."))return;
    logosRun({kind:"save",packet:logPacket,path:value("log-path")},"Research dossier exported; no experiment executed.");
  });
  wire("log-clear",()=>{if(confirm("Discard staged research and draft? Exported files remain.")){clearLogos();status("Research cleared.");}});
  $("log-file").addEventListener("change",async()=>{
    if(busy||!invoke)return;
    const f=$("log-file").files[0];if(!f)return;
    if(f.size>524288){status("Dossier exceeds 512 KiB.");$("log-file").value="";return;}
    if(!confirm("Replace current staged research with this unverified dossier?")){$("log-file").value="";return;}
    setBusy(true);
    try{
      const packet=new TextDecoder("utf-8",{fatal:true}).decode(await f.arrayBuffer());
      const r=await invoke("logos_research",{action:{kind:"inspect",packet}});
      clearLogos();logosRender(r);status("Dossier inspected; no authority granted.");
    }catch(e){$("log-file").value="";status("Research import failed: "+String(e));}
    finally{setBusy(false);}
  });
}

function clearViews() {clearLogos();clearTrinity();resetDiagnostics();clearResonance();$("res-ids").value="";$("res-query").value="";$("archive-sessions").replaceChildren();$("archive-dreams").replaceChildren();$("archive-inspect").replaceChildren();$("archive-parent").value="";$("archive-title").value="";$("archive-query").value="";selected.clear();$("hits").replaceChildren();$("inspection").replaceChildren();$("message").value="";$("seed").value="";$("revision").value="";$("query").value="";$("journal-file").value="";$("lineage-file").value="";}
function wire(id,fn){$(id).addEventListener("click",fn);}
const workspaceTabs=[...document.querySelectorAll("[data-tab]")];
function updateWorkspaceSummary(){
  const active=workspaceTabs.find(t=>t.getAttribute("aria-selected")==="true");
  $("workspace-name").textContent=active?.textContent||"Workspace";
  const s=state;
  const parts=[busy?"Working locally":"Idle",s?s.history.length+" completed context exchanges":"Context not loaded",
    s?s.entries.length+" staged journal entries":"Journal not loaded",
    s?.lineage?.pending?"Interpretation awaiting review":"No pending interpretation",
    triPacket?"Handoff staged":"No staged handoff",logPacket?"Research dossier staged":"No staged research"];
  $("workspace-summary").textContent=parts.join(" · ");
}
function selectWorkspace(tab,focus=false){
  for(const t of workspaceTabs){
    const active=t===tab;
    t.setAttribute("aria-selected",String(active));t.tabIndex=active?0:-1;
    $(t.dataset.tab).hidden=!active;
  }
  if(focus)tab.focus();
  updateWorkspaceSummary();
}
for(const b of workspaceTabs){
  b.addEventListener("click",()=>selectWorkspace(b));
  b.addEventListener("keydown",event=>{
    const i=workspaceTabs.indexOf(b),n=workspaceTabs.length;
    let next;
    if(event.key==="ArrowRight")next=(i+1)%n;
    else if(event.key==="ArrowLeft")next=(i+n-1)%n;
    else if(event.key==="Home")next=0;
    else if(event.key==="End")next=n-1;
    else return;
    event.preventDefault();selectWorkspace(workspaceTabs[next],true);
  });
}
$("provider").addEventListener("change",()=>{$("model").value=value("provider")==="llama_cpp"?"phipsyche-local":"qwen3:4b";});
wire("reset",()=>{if(confirm("Change provider/model and discard all current in-memory work?")){clearViews();run({kind:"reset",provider:value("provider"),model:value("model")},"Provider selected; workspace reset.");}});
wire("clear",()=>{if(confirm("Discard all in-memory work? Saved files are unchanged.")){clearViews();run({kind:"clear"},"Workspace cleared.");}});
wire("send",()=>streamRun({kind:"reflect",mode:value("mode"),input:value("message")},"Reflection complete."));
wire("dream-only",()=>streamRun({kind:"reflect",mode:"dream",input:value("seed")},"Dream complete; fictional output."));
wire("dream-selected",()=>streamRun({kind:"dream_memory",ids:ids(),seed:value("seed")},"Selected-memory dream complete."));
wire("cancel",async()=>{
  if(!activeRun)return;
  const id=activeRun;
  $("cancel").disabled=true;
  try{
    const accepted=await invoke("cancel",{runId:id});
    if(activeRun===id)status(accepted?"Cancellation requested; waiting for local stream to return…":"Generation already finished or unavailable.");
  }catch(e){if(activeRun===id){status("Cancel failed: "+String(e));$("cancel").disabled=false;}}
});
wire("archive-list",()=>archiveRun({kind:"list",query:value("archive-query")},"Archive list refreshed.",showArchive));
wire("archive-save-session",()=>{
  const raw=value("archive-parent");
  const parent=raw?Number(raw):null;
  if(raw&&(!Number.isSafeInteger(parent)||parent<1)){status("Invalid parent ID.");return;}
  if(confirm("Save a plaintext local snapshot of the completed chat context?")){
    archiveRun({kind:"save_session",title:value("archive-title"),parent},"Snapshot saved. Refresh to list.",d=>{$("archive-parent").value=String(d.id);});
  }
});
wire("archive-save-dream",()=>{
  if(confirm("Archive the latest completed fictional dream and its sources locally?")){
    archiveRun({kind:"save_dream",title:value("archive-title")},"Dream saved. Refresh to list.");
  }
});
wire("save",()=>{if(value("save-path")&&confirm("Export the latest reflection as a new plaintext file?"))run({kind:"save_reflection",path:value("save-path")},"Reflection exported.");});
$("diag-provider").addEventListener("change",resetDiagnostics);
wire("diag-list",()=>diagnosticsRun(false));
wire("diag-smoke",()=>diagnosticsRun(true));
wire("diag-select",()=>{
  if(inventoryProvider!==value("diag-provider")||!value("diag-model")){status("Select an advertised model first.");return;}
  $("provider").value=inventoryProvider;
  $("model").value=value("diag-model");
  status("Copied to provider settings; Apply & reset to activate.");
});
wire("res-run",discoverRun);
wire("find",()=>run({kind:"find",query:value("query")},"Discovery complete; no entries selected automatically.",showHits));
wire("restore",()=>{if(selected.size&&confirm("Replace active chat with the selected journal lines?"))run({kind:"restore",ids:ids()},"Selected conversation restored.");});
wire("reframe",()=>run({kind:"reframe",line:number("line-root")},"Lineage opened."));
wire("close-lineage",()=>{if(confirm("Discard unsaved lineage and pending proposal?"))run({kind:"close_lineage"},"Lineage closed.");});
wire("revise",()=>run({kind:"revise",parent:number("parent"),text:value("revision")},"Operator revision added."));
wire("propose",()=>run({kind:"propose",parent:number("parent"),lens:value("lens"),question:value("revision")},"Proposal ready for review."));
wire("accept",()=>run({kind:"accept"},"Proposal accepted as an interpretation, not fact."));
wire("reject",()=>run({kind:"reject"},"Proposal discarded."));
wire("save-lineage",()=>{if(value("lineage-path")&&confirm("Export accepted lineage as a new plaintext file?"))run({kind:"save_lineage",path:value("lineage-path")},"Lineage exported.");});
async function importFile(input,limit,kind) {
  const file=input.files?.[0];if(!file||busy||!invoke)return;
  setBusy(true);
  try {
    if(file.size>limit)throw new Error("File exceeds import limit.");
    const body=new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
    if(kind==="load_journal"){clearResonance();selected.clear();$("inspection").replaceChildren();$("hits").replaceChildren();}
    setBusy(false);await run({kind,...(kind==="load_journal"?{name:file.name}:{}),text:body},"File staged; no inference performed.");
  }catch(e){status("Import failed: "+String(e));}finally{setBusy(false);input.value="";}
}
$("journal-file").addEventListener("change",()=>importFile($("journal-file"),8*1024*1024,"load_journal"));
$("lineage-file").addEventListener("change",()=>importFile($("lineage-file"),2*1024*1024,"load_lineage"));
// Exercise the actual WebView Channel transport and rendered DOM, not a mock
// backend. Fixed public fixture only; no archives or personal content.
async function realProviderSmoke(){
  const Channel=window.__TAURI__?.core?.Channel;
  if(!Channel)throw Error("Native streaming channel missing");
  const ollama=await invoke("launch_smoke_ollama");
  const provider=ollama?"ollama":"llama_cpp",model=ollama?"qwen3:0.6b":"phipsyche-fixture";
  const label=ollama?"Ollama · ":"llama.cpp · ";
  const inv=await invoke("provider_diagnostics",{provider,model:null});
  if(!inv.model_ids.includes(model))throw Error("Fixture model not advertised");
  const reset=await invoke("dispatch",{action:{kind:"reset",provider,model}});
  if(reset.model!==label+model||reset.history.length!==0)throw Error("Provider reset failed");
  render(reset);
  let sequence=0;
  async function reflection(mode,input,expected){
    const stages=[],chunks=new Map();
    let started=0,invalid=false,deltaCount=0;
    const channel=new Channel();
    channel.onmessage=notice=>{
      if(notice.kind==="started"){
        if(started||stages.length)invalid=true;
        started++;
      }else if(notice.kind==="update"){
        const e=notice.event;
        if(e.kind==="stage"){
          if(started!==1||chunks.has(e.mode))invalid=true;
          stages.push(e.mode);chunks.set(e.mode,"");
        }else if(e.kind==="delta"){
          if(started!==1||stages.at(-1)!==e.mode||typeof e.text!=="string")invalid=true;
          else{chunks.set(e.mode,chunks.get(e.mode)+e.text);deltaCount++;}
        }else invalid=true;
      }else invalid=true;
    };
    const reply=await invoke("stream",{runId:"real-smoke-"+(++sequence),action:{kind:"reflect",mode,input},onEvent:channel});
    const s=reply.state,r=s.last;
    if(!r||r.exchange.mode!==mode||!r.exchange.output.trim())throw Error("Missing completed reflection");
    const matches=()=>JSON.stringify(stages)===JSON.stringify(expected)&&
      chunks.get(mode)===r.exchange.output&&
      (r.perspectives||[]).every(p=>chunks.get(p.mode)===p.text);
    // Allow channel callbacks already queued on the WebView event loop to drain.
    const deadline=Date.now()+3000;
    while(!invalid&&!matches()&&Date.now()<deadline)await new Promise(resolve=>setTimeout(resolve,20));
    if(invalid||started!==1||deltaCount<1||!matches())throw Error("Stream channel mismatch: "+mode);
    render(s);
    if(!$("last").textContent.includes(r.exchange.output))throw Error("Completed reflection did not render");
    return s;
  }
  const chat=await reflection("chat","In one brief sentence, reflect on patience.",["chat"]);
  if(chat.history.length!==1||chat.history[0].mode!=="chat")throw Error("Chat retention failed");
  const before=JSON.stringify(chat.history);
  const dream=await reflection("dream","Imagine a fictional blue river.",["dream"]);
  if(JSON.stringify(dream.history)!==before)throw Error("Dream changed chat history");
  const council=await reflection("council","Briefly consider curiosity and uncertainty.",["depth","flow","novelty","council"]);
  if(council.history.length!==2||council.last.perspectives.length!==3)throw Error("Council retention failed");
  const cleared=await invoke("dispatch",{action:{kind:"clear"}});
  if(cleared.state.history.length||cleared.state.last!==null)throw Error("Final clear failed");
  render(cleared.state);
}

triBindings();
logosBindings();
async function boot(){
  if(!invoke){status("Native Tauri runtime unavailable. This static page cannot run inference.");setBusy(false);return;}
  let smoke=false;
  try{smoke=await invoke("launch_smoke_enabled");}
  catch(e){status("Native startup check failed: "+String(e));return;}
  if(!smoke){await run({kind:"view"},"Ready · local inference only; no automatic saving.");return;}
  let passed=false;
  try{
    const reply=await invoke("dispatch",{action:{kind:"view"}});
    const initial=reply.state||reply;
    if(!Array.isArray(initial.history)||initial.history.length!==0||
       !Array.isArray(initial.entries)||initial.entries.length!==0||initial.last!==null||
       initial.lineage!==null||typeof initial.model!=="string")throw Error("Unexpected initial workspace");
    render(initial);setBusy(false);
    const required=["chat","dream","garden","lineage","archive","resonance","diagnostics","trinity","logos"];
    const tabs=[...document.querySelectorAll("[data-tab]")];
    if(tabs.length!==required.length||!required.every(id=>tabs.some(t=>t.dataset.tab===id)))throw Error("Tab inventory mismatch");
    for(const id of required){
      tabs.find(t=>t.dataset.tab===id).click();
      if(!required.every(other=>$(other).hidden===(other!==id)))throw Error("Tab visibility mismatch: "+id);
      if(!tabs.every(t=>t.getAttribute("aria-selected")===String(t.dataset.tab===id)))throw Error("Tab selection mismatch");
    }
    tabs[0].focus();
    tabs[0].dispatchEvent(new KeyboardEvent("keydown",{key:"End",bubbles:true}));
    if(tabs.at(-1).tabIndex!==0||$("logos").hidden||document.activeElement!==tabs.at(-1))throw Error("End key navigation failed");
    tabs.at(-1).dispatchEvent(new KeyboardEvent("keydown",{key:"ArrowRight",bubbles:true}));
    if(tabs[0].tabIndex!==0||$("chat").hidden)throw Error("Keyboard wrap failed");
    setBusy(true);
    if(tabs.some(t=>t.disabled)||!$("send").disabled)throw Error("Navigation during work failed");
    setBusy(false);
    tabs.find(t=>t.dataset.tab==="chat").click();
    if($("workspace-name").textContent!=="Conversation"||!$("workspace-summary").textContent.includes("0 completed context exchanges"))throw Error("Workspace summary failed");
    if($("chat").hidden||!$("active-provider").textContent.includes(initial.model))throw Error("Chat render failed");
    // Confirm a second real IPC round trip; no model or archive call is made.
    const cleared=await invoke("dispatch",{action:{kind:"clear"}});
    if(cleared.state.history.length||cleared.state.entries.length||cleared.state.last!==null)throw Error("Clear failed");
    // Exercise the new controls and IPC with synthetic data, without exporting.
    const prepared=await invoke("trinity_handoff",{action:{kind:"prepare",content:"Synthetic note",source_ref:"fixture:symbiosis"}});
    triRender(prepared);setBusy(false);
    if(!triPacket||$("tri-save").disabled||!$("tri-buddy").textContent.includes("Synthetic note"))throw Error("Handoff preview failed");
    const inspected=await invoke("trinity_handoff",{action:{kind:"inspect",packet:triPacket}});
    if(inspected.packet!==triPacket)throw Error("Packet inspection mismatch");
    const plan=await invoke("trinity_handoff",{action:{kind:"preview_plan",packet:triPacket,blob:"a".repeat(32),reason:"fixture review"}});
    if(plan.status!=="unapproved"||plan.plan.content!=="Synthetic note")throw Error("Plan preview failed");
    let refused=false;
    try{await invoke("trinity_handoff",{action:{kind:"inspect",packet:triPacket.replace('"none"','"approved"')}});}
    catch(_){refused=true;}
    if(!refused)throw Error("Authority-bearing packet accepted");
    clearTrinity();
    if(triPacket||!$("tri-save").disabled||$("tri-buddy").textContent)throw Error("Handoff clear failed");
    const draft={hypothesis:"Pattern transfers",alternative:"Chance explains pattern",prediction:"Held-out improvement",falsifier:"No advantage over baseline",method:"Seeded held-out comparison",confidence:"undecided",rationale:"No evidence yet",observation:null};
    const research=await invoke("logos_research",{action:{kind:"start",draft}});
    const revised=await invoke("logos_research",{action:{kind:"append",packet:research.packet,parent:1,draft:{...draft,observation:{relation:"contradicts",description:"Control matched",source_ref:"fixture:control"}}}});
    logosRender(revised);setBusy(false);
    if(revised.revisions.length!==2||revised.revisions[1].parent!==1||!$("log-history").textContent.includes("contradicts")||$("log-save").disabled)throw Error("Research ancestry failed");
    let researchRefused=false;
    try{await invoke("logos_research",{action:{kind:"inspect",packet:revised.packet.replace('"authority":"none"','"authority":"approved"')}});}
    catch(_){researchRefused=true;}
    if(!researchRefused)throw Error("Research authority accepted");
    clearLogos();if(logPacket||!$("log-save").disabled)throw Error("Research clear failed");
    if(await invoke("launch_smoke_real_provider"))await realProviderSmoke();
    passed=true;
  }catch(e){console.error("Launch acceptance failed",e);status("Launch smoke failed: "+String(e));}
  await invoke("finish_launch_smoke",{passed});
}
void boot();
