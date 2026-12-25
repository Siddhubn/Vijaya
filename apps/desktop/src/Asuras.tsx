import React,{useEffect,useState} from 'react';
import {invoke} from '@tauri-apps/api/core';
import AsuraAvatar,{avatarChoices} from './AsuraAvatar';
import AsuraPages from './AsuraPages';
import AsuraTemplates from './AsuraTemplates';
import AsuraConnections from './AsuraConnections';

type Row=Record<string,any>;
const reportFormats=['markdown','text','json','csv','diff','python','rust','typescript','javascript','sql'];
type Profile={brief:string;language:string;tone:string;boundaries:string;model_mode:string;variant_id:string|null;starters:string[];color:string;avatar:string};
const blank:Profile={brief:'Assist with local tasks. Cite observed sources and ask when uncertain.',language:'English',tone:'Clear',boundaries:'Use only explicitly granted resources.',model_mode:'inherit',variant_id:null,starters:[],color:'red',avatar:'spark'};
const templates:Record<string,string>={
 'Blank':blank.brief,
 'Sutradhar · Coordinator':'Organize bounded work with approved specialists and report verified results.',
 'Vichara · Research':'Summarize permitted sources and cite their locations.',
 'Yantra · Developer':'Review permitted source files and produce evidence-based technical reports.',
 'Niriksha · QA':'Inspect permitted artifacts and report defects with evidence.',
 'Lekhaka · Writer':'Draft clear, source-grounded documents from permitted files.',
 'Samaya · Planner':'Plan work and propose routines for user review.',
 'Lekha · Data analyst':'Analyze permitted local data and clearly report limitations.'
};
const api=(operation:string,payload:Row={})=>invoke<any>('perform',{action:'asuras',data:{operation,payload}});
const confirmPreviousUrls=(raw:string):boolean=>{let urls:string[]=[];try{urls=JSON.parse(raw||'[]')}catch{return false}return !urls.length||confirm('Allow fetching these URLs again?\n'+urls.join('\n'))};
const parse=(s:string):Profile=>{try{return {...blank,...JSON.parse(s)}}catch{return {...blank}}};
export default function Asuras({models}:{models:{id:string;name:string}[]}){
 const [status,setStatus]=useState<Row>({}),[tab,setTab]=useState('Agents'),[agents,setAgents]=useState<Row[]>([]),[selected,setSelected]=useState(''),[details,setDetails]=useState<Row|null>(null);
 const [error,setError]=useState(''),[notice,setNotice]=useState(''),[busy,setBusy]=useState(false);
 const [name,setName]=useState(''),[profile,setProfile]=useState<Profile>({...blank}),[template,setTemplate]=useState('Blank'),[editing,setEditing]=useState(false);
 const [resources,setResources]=useState<Row[]>([]),[chosen,setChosen]=useState<string[]>([]),[path,setPath]=useState('');
 const [image,setImage]=useState(''),[reply,setReply]=useState(''),[threadQuery,setThreadQuery]=useState('');
 const [objective,setObjective]=useState(''),[message,setMessage]=useState(''),[chat,setChat]=useState<Row[]>([]),[cid,setCid]=useState('');
 const [threads,setThreads]=useState<Row[]>([]),[items,setItems]=useState<Row[]>([]),[detail,setDetail]=useState<any>(null);
 const [body,setBody]=useState(''),[source,setSource]=useState('User reviewed'),[itemName,setItemName]=useState(''),[kind,setKind]=useState('interval'),[seconds,setSeconds]=useState(3600);
 const [availableArtifacts,setAvailableArtifacts]=useState<Row[]>([]),[taskArtifacts,setTaskArtifacts]=useState<string[]>([]);
 const [customTools,setCustomTools]=useState<Row[]>([]),[taskTools,setTaskTools]=useState<string[]>([]);
 const [toolPolicy,setToolPolicy]=useState<Row|null>(null),[policyTools,setPolicyTools]=useState<string[]>([]);
 const [mcpPath,setMcpPath]=useState(''),[mcpPreview,setMcpPreview]=useState<Row|null>(null),[mcpInspection,setMcpInspection]=useState<Row|null>(null),[mcpTools,setMcpTools]=useState<Row[]>([]);
 const [toolName,setToolName]=useState(''),[toolBase,setToolBase]=useState('fs.stat'),[toolDescription,setToolDescription]=useState(''),[toolFixture,setToolFixture]=useState('{"args":{"text":"hello"},"expected":5}');
 const [pruneBefore,setPruneBefore]=useState(()=>new Date(Date.now()-30*86400000).toISOString()),[prunePreview,setPrunePreview]=useState<Row|null>(null);
 const [expiry,setExpiry]=useState('');
 const [criteria,setCriteria]=useState(''),[modelInfo,setModelInfo]=useState<Row|null>(null);
 const [format,setFormat]=useState('markdown'),[shared,setShared]=useState<Row[]>([]),[audit,setAudit]=useState<Row|null>(null);
 const [mode,setMode]=useState('live'),[urls,setUrls]=useState(''),[skillId,setSkillId]=useState(''),[delegates,setDelegates]=useState<string[]>([]),[skills,setSkills]=useState<Row[]>([]);
 const [starterSkills,setStarterSkills]=useState<Row[]>([]);
 const [skillPackage,setSkillPackage]=useState<Row|null>(null);
 const [chatRoutines,setChatRoutines]=useState<Row[]>([]);
 const [chatDocs,setChatDocs]=useState<Row[]>([]),[mentions,setMentions]=useState<string[]>([]);
 const [documents,setDocuments]=useState<Row[]>([]),[docIds,setDocIds]=useState<string[]>([]),[draft,setDraft]=useState('');
 const [schedule,setSchedule]=useState('0 18 * * 1-5'),[zone,setZone]=useState('UTC');
 const [routineSkill,setRoutineSkill]=useState(''),[routineLimit,setRoutineLimit]=useState(10),[routineFormat,setRoutineFormat]=useState('markdown');
 const [editingRoutine,setEditingRoutine]=useState<Row|null>(null),[routineResource,setRoutineResource]=useState('');
 const [quiet,setQuiet]=useState<Row|null>(null),[attention,setAttention]=useState(0);
 const [desktopNotify,setDesktopNotify]=useState<boolean|null>(null);
 const [focusedRun,setFocusedRun]=useState('');
 const [suggestions,setSuggestions]=useState<Row[]|null>(null),[suggestionsMuted,setSuggestionsMuted]=useState(false);
 const [history,setHistory]=useState<Row[]>([]),[artifactDraft,setArtifactDraft]=useState<string|null>(null),[artifactDiff,setArtifactDiff]=useState('');
 const [exportPath,setExportPath]=useState(''),[exportId,setExportId]=useState(''),[running,setRunning]=useState('');
 async function guard(fn:()=>Promise<void>){setError('');setNotice('');setBusy(true);try{await fn()}catch(e){setError(String(e))}finally{setBusy(false)}}
 async function refresh(){const st=await api('status');setStatus(st);if(st.enabled){const a=await api('agents');setAgents(a);if(!selected&&a.length)setSelected(a.find((x:Row)=>x.is_primary&&x.status==='active')?.id||a[0].id)}}
 async function loadAgent(id:string){if(!id){setDetails(null);return}const a=await api('agent',{id});setDetails(a);setSuggestions(null);setMcpPreview(null);setMcpInspection(null);setMcpTools(a.status==='active'?await api('mcp.list',{agent_id:id}):[]);setChatRoutines(a.status==='active'?(await api('routine.list',{agent_id:id})).filter((r:Row)=>r.agent_id===id):[]);setResources(a.status==='active'?await api('resources',{agent_id:id}):[]);setThreads(a.status==='active'?await api('threads',{agent_id:id}):[]);setSkills(a.status==='active'?await api('skill.list',{agent_id:id}):[]);setCustomTools(a.status==='active'?await api('custom-tool.list',{agent_id:id}):[]);setTaskTools([]);setModelInfo(null);setAvailableArtifacts(a.status==='active'?await api('artifact.available',{agent_id:id}):[]);setChatDocs(a.status==='active'?await api('knowledge.available',{agent_id:id}):[]);setMentions([]);setTaskArtifacts([]);setSkillId('');setDelegates([]);setDocIds([]);if(a.status==='active')setDocuments(await api('knowledge.documents'));setChosen([]);setCid('');setChat([]);setReply('')}
 async function loadTab(t:string,id=selected){setDetail(null);setItems([]);setHistory([]);setArtifactDraft(null);setArtifactDiff('');if(!status.enabled)return;
  const ops:Record<string,string>={'Runs':'runs','Approvals':'approvals','Artifacts':'artifacts','Routines':'routine.list','Memory':'memory.all','Skills':'skill.list','Inbox':'notifications'};
  if(ops[t]&&(!['Memory','Skills'].includes(t)||id))setItems(await api(ops[t],{agent_id:id}));
  if(t==='Memory'&&id)setShared(await api('shared-memory.list',{agent_id:id}));
  if(t==='Audit')setAudit(await api('audit.export',{after:0}));
  if(t==='Inbox')setDesktopNotify((await api('notification.desktop')).enabled);
  if(t==='Tools'){setToolPolicy(null);if(id&&agents.some(a=>a.id===id&&a.status==='active')){setToolPolicy(await api('policy.get',{agent_id:id}));setPolicyTools([...(await api('tools.list')).map((x:Row)=>x.name),'fs.apply','artifact.export','test.run'])}}
 }
 useEffect(()=>{void guard(refresh)},[]);
 useEffect(()=>{if(!status.enabled)return;let live=true;
  const poll=async()=>{try{const q=await api('notification.quiet');if(live){setAttention(q.attention_count);setQuiet((old:Row|null)=>old||q.settings)}}catch{}};
  void poll();const timer=window.setInterval(()=>void poll(),30000);
  return ()=>{live=false;window.clearInterval(timer)};
 },[status.enabled]);
 useEffect(()=>{if(status.enabled&&selected)void guard(async()=>{await loadAgent(selected);await loadTab(tab,selected)})},[selected,status.enabled]);
 useEffect(()=>{if(status.enabled)void guard(async()=>{await loadTab(tab);if(tab==='Runs'&&focusedRun){setDetail(await api('run',{id:focusedRun}));setFocusedRun('')}})},[tab]);
 async function mutate(op:string,p:Row){await api(op,p);await refresh();if(selected)await loadAgent(selected);await loadTab(tab);setNotice('Saved.')}
 async function save(){const payload={name,profile,description:profile.brief.slice(0,160)};
  if(editing&&details)await api('update',{...payload,id:details.id,revision:details.revision});else {const a=await api('create',payload);setSelected(a.id)}
  setEditing(false);setName('');setProfile({...blank});await refresh();setNotice('Agent profile saved.');
 }
 function edit(){if(!details)return;setName(details.name);setProfile(parse(details.profile_json));setEditing(true)}
 async function run(id:string){setRunning(id);try{const result=await api('execute',{id});setNotice(result.approval?'Plan requires approval in Approvals.':'Run status · '+result.status)}catch(e){setError(String(e))}finally{setRunning('');await loadTab('Runs')}}
 return <div className="asuras">
  <p>Persistent local teammates using your installed Vijaya models.</p>
  {error&&<div role="alert" className="alert">{error}</div>}{notice&&<div role="status" className="notice">{notice}</div>}
  {!status.enabled?<section><h3>Enable Asuras</h3><p>Asuras is optional. Tasks stay local. Review capabilities before granting access to a directory.</p><button className="primary" disabled={busy} onClick={()=>void guard(async()=>{await api('enable',{enabled:true,confirm:true});await refresh()})}>Enable Asuras</button></section>:<>
  <div className="actions" aria-label="Asuras sections">{['Agents','Desk','Runs','Approvals','Artifacts','Pages','Memory','Skills','Tools','Connections','Routines','Inbox','Audit'].map(t=><button key={t} className={tab===t?'selected':''} aria-pressed={tab===t} onClick={()=>setTab(t)}>{t}{t==='Inbox'&&attention>0?' ('+attention+')':''}</button>)}</div>
  <section><div className="inline"><label>Active agent <select value={selected} onChange={e=>{setSelected(e.target.value);setEditing(false)}}><option value="">Select agent</option>{agents.map(a=><option key={a.id} value={a.id}>{a.name} · {a.status}{a.is_primary?' · Primary':''}</option>)}</select></label><button onClick={()=>void guard(async()=>{await refresh();await loadAgent(selected);await loadTab(tab)})}>Refresh</button></div></section>
  {tab==='Agents'&&<>
   <AsuraTemplates agent={details?.status==='active'?selected:''} onImport={async id=>{await refresh();setSelected(id)}}/>
   <section><h3>{editing?'Edit profile':'Create an Asura'}</h3>
    {!editing&&<><label>Describe an agent for a local model to draft<textarea value={draft} onChange={e=>setDraft(e.target.value)}/></label><button disabled={busy||!draft.trim()} onClick={()=>void guard(async()=>{const d=await api('agent.draft',{description:draft});setName(d.name);setProfile(d.profile);setNotice('Draft ready for review.')})}>Draft profile</button></>}
    <label>Starter template<select value={template} onChange={e=>{const t=e.target.value;setTemplate(t);setProfile({...profile,brief:templates[t],avatar:({'Sutradhar':'compass','Vichara':'eye','Yantra':'code','Niriksha':'shield','Lekhaka':'pen','Samaya':'clock','Lekha':'chart'} as Record<string,string>)[t.split(' · ')[0]]||'spark'});if(t!=='Blank')setName(t.split(' · ')[0])}}>{Object.keys(templates).map(t=><option key={t}>{t}</option>)}</select></label>
    <label>Name<input value={name} maxLength={100} onChange={e=>setName(e.target.value)}/></label>
    <label>Standing brief<textarea value={profile.brief} onChange={e=>setProfile({...profile,brief:e.target.value})}/></label>
    <label>Boundaries<textarea value={profile.boundaries} onChange={e=>setProfile({...profile,boundaries:e.target.value})}/></label>
    <div className="inline"><label>Language<input value={profile.language} onChange={e=>setProfile({...profile,language:e.target.value})}/></label><label>Tone<input value={profile.tone} onChange={e=>setProfile({...profile,tone:e.target.value})}/></label></div>
    <div className="inline"><AsuraAvatar avatar={profile.avatar} color={profile.color} size={56}/><label>Avatar symbol<select value={profile.avatar} onChange={e=>setProfile({...profile,avatar:e.target.value})}>{avatarChoices.map(a=><option key={a}>{a}</option>)}</select></label></div>
    <label>Avatar color<select value={profile.color} onChange={e=>setProfile({...profile,color:e.target.value})}>{['red','blue','green','purple','amber'].map(c=><option key={c}>{c}</option>)}</select></label>
    <label>Starter requests, one per line<textarea value={profile.starters.join('\n')} onChange={e=>setProfile({...profile,starters:e.target.value.split('\n')})}/></label>
    <label>Model<select value={profile.model_mode==='pinned'?profile.variant_id||'':profile.model_mode} onChange={e=>setProfile({...profile,model_mode:['inherit','auto'].includes(e.target.value)?e.target.value:'pinned',variant_id:['inherit','auto'].includes(e.target.value)?null:e.target.value})}><option value="inherit">Inherit active model</option><option value="auto">Automatically select a probed model</option>{models.map(m=><option key={m.id} value={m.id}>{m.name}</option>)}</select></label>
    <div className="actions"><button className="primary" disabled={busy||!name.trim()||!profile.brief.trim()} onClick={()=>void guard(save)}>{editing?'Save revision':'Create agent'}</button>{editing&&<button onClick={()=>{setEditing(false);setName('');setProfile({...blank})}}>Cancel edit</button>}</div>
   </section>
   {details&&<section><div className="inline"><AsuraAvatar avatar={parse(details.profile_json).avatar} color={parse(details.profile_json).color}/><h3>{details.name}</h3></div><p>{parse(details.profile_json).brief}</p><p>Revision {details.revision} · {details.status}</p><div className="actions">
    {details.status==='active'&&<><button onClick={edit}>Edit</button><button onClick={()=>void guard(async()=>{const n=prompt('Name for the duplicate');if(n)await mutate('duplicate',{id:selected,name:n})})}>Duplicate</button><button onClick={()=>void guard(()=>mutate('primary',{id:selected,revision:details.revision}))}>Set primary</button></>}
    <button onClick={()=>{if(confirm(details.status==='active'?'Archive this agent and disable its routines?':'Restore this agent?'))void guard(()=>mutate(details.status==='active'?'archive':'restore',{id:selected,revision:details.revision}))}}>{details.status==='active'?'Archive':'Restore'}</button>
    {details.status==='archived'&&<button className="danger" onClick={()=>void guard(async()=>{const p=await api('delete.preview',{id:selected});if(confirm('Permanently delete this agent and its local data? Workspace files are preserved.\n'+JSON.stringify(p.preview.counts))) {await api('delete',{id:selected,token:p.token,confirm:true});setSelected('');setDetails(null);await refresh()}})}>Delete permanently</button>}
   </div></section>}
  </>}
  {tab==='Desk'&&selected&&details?.status==='active'&&<>
   <section><h3>Model selection</h3><button disabled={busy} onClick={()=>void guard(async()=>setModelInfo(await api('model.resolve',{agent_id:selected})))}>Inspect model selection</button>{modelInfo&&<pre>{JSON.stringify(modelInfo,null,2)}</pre>}</section>
   <section><h3>Portable workspace</h3><p>Create or reconnect this agent’s private workspace on the portable drive. Files are preserved when the agent is deleted.</p>
    <button disabled={busy||!status.filesystem} onClick={()=>void guard(async()=>{const w=await api('workspace.status',{agent_id:selected});setNotice('Workspace: '+w.path);if(confirm('Grant this agent access to '+w.path+'?')){const r=await api('workspace.initialize',{agent_id:selected,confirm:true});await loadAgent(selected);setChosen([r.resource_id]);setNotice('Workspace connected and selected for tasks.')}})}>Review and connect workspace</button>
   </section>
   <section><h3>Directory grants</h3><p>Grant read-only access to one specific directory for this agent. Hidden files and unsafe paths are excluded.</p>
    {!status.filesystem&&<p>Filesystem tools are unavailable on this host.</p>}
    <div className="inline"><input aria-label="Directory path" placeholder="Absolute directory path" value={path} onChange={e=>setPath(e.target.value)}/><button disabled={busy||!path||!status.filesystem} onClick={()=>{if(confirm('Grant this agent read access to '+path+'?'))void guard(async()=>{await mutate('grant',{agent_id:selected,path,confirm:true});setPath('')})}}>Grant read access</button></div>
    {resources.map(r=><div className="item" key={r.id}><label className="check"><input type="checkbox" disabled={!!r.revoked} checked={chosen.includes(r.id)} onChange={e=>setChosen(c=>e.target.checked?[...c,r.id]:c.filter(x=>x!==r.id))}/>{r.path} {r.revoked?'· Revoked':''}</label>{!r.revoked&&<button onClick={()=>{if(confirm('Revoke this grant?'))void guard(()=>mutate('revoke',{id:r.id,confirm:true}))}}>Revoke</button>}</div>)}
   </section>
   <section><h3>Local knowledge grants</h3><p>Grant existing indexed documents to this agent, then select them for a task.</p>
    {documents.map(d=><div className="item" key={d.id}><strong>{d.name}</strong><button onClick={()=>{if(confirm('Grant this agent access to '+d.name+'?'))void guard(()=>mutate('knowledge.grant',{agent_id:selected,document_id:d.id,confirm:true}))}}>Grant</button><button onClick={()=>{if(confirm('Revoke document access?'))void guard(()=>mutate('knowledge.revoke',{agent_id:selected,document_id:d.id,confirm:true}))}}>Revoke</button>
     <label className="check"><input type="checkbox" checked={docIds.includes(d.id)} onChange={e=>setDocIds(x=>e.target.checked?[...x,d.id]:x.filter(id=>id!==d.id))}/> Include in task</label></div>)}
   </section>
   <section><h3>Research network access</h3><p>Strict offline is the default. Online requests are limited to the exact HTTPS URLs you approve for each task.</p>
    <label className="check"><input type="checkbox" checked={!!status.network} onChange={e=>{const on=e.target.checked;if(confirm('Change Asuras online access?'))void guard(async()=>{await api('network',{enabled:on,confirm:true});await refresh()})}}/> Allow opt-in web research</label>
   </section>
   <section><h3>Assign a task</h3><p>Select the directory grants this task may read and the report format.</p>
    <textarea aria-label="Task objective" placeholder="Review the selected files and write a report…" value={objective} onChange={e=>setObjective(e.target.value)}/>
    <label>Mode<select value={mode} onChange={e=>setMode(e.target.value)}><option value="live">Execute</option><option value="plan">Plan only</option><option value="dry_run">Dry run</option></select></label>
    {customTools.some(t=>t.status==='approved')&&<label>Reviewed custom tools<select multiple value={taskTools} onChange={e=>setTaskTools(Array.from(e.target.selectedOptions,o=>o.value))}>{customTools.filter(t=>t.status==='approved').map(t=><option key={t.id} value={t.id}>{t.name} · v{t.revision}</option>)}</select></label>}
    <label>Input artifacts<select multiple value={taskArtifacts} onChange={e=>setTaskArtifacts(Array.from(e.target.selectedOptions,o=>o.value))}>{availableArtifacts.map(a=><option key={a.id} value={a.id}>{a.title} · {a.id}</option>)}</select></label>
    <label>Acceptance criteria (optional JSON)<textarea placeholder='{"required_text":["Summary"],"required_tools":["fs.read_text"]}' value={criteria} onChange={e=>setCriteria(e.target.value)}/></label>
    <label>Report format<select value={format} onChange={e=>setFormat(e.target.value)}>{reportFormats.map(f=><option key={f}>{f}</option>)}</select></label>
    <label>Approved skill<select value={skillId} onChange={e=>setSkillId(e.target.value)}><option value="">None</option>{skills.filter(s=>s.status==='approved').map(s=><option key={s.id} value={s.id}>{s.name} v{s.revision}</option>)}</select></label>
    <label>Delegates<select multiple value={delegates} onChange={e=>setDelegates(Array.from(e.target.selectedOptions,o=>o.value))}>{agents.filter(a=>a.id!==selected&&a.status==='active').map(a=><option key={a.id} value={a.id}>{a.name}</option>)}</select></label>
    {status.network&&<label>Approved HTTPS URLs, one per line<textarea value={urls} onChange={e=>setUrls(e.target.value)}/></label>}
    <button className="primary" disabled={busy||!objective.trim()} onClick={()=>void guard(async()=>{const links=status.network?urls.split(/\s+/).filter(Boolean):[];if(links.length&&!confirm('Allow fetching exactly these URLs?\n'+links.join('\n')))return;const r=await api('submit',{agent_id:selected,objective,resources:chosen,documents:docIds,delegates,skill_id:skillId||undefined,mode,format,criteria:criteria.trim()?JSON.parse(criteria):{},artifacts:taskArtifacts,custom_tools:taskTools,urls:links,web_confirm:!!links.length,idempotency_key:crypto.randomUUID()});setObjective('');setTab('Runs');setNotice('Task queued: '+r.run_id)})}>Queue task</button>
   </section>
   <section><h3>Agent chat</h3><div className="inline"><select aria-label="Conversation" value={cid} onChange={e=>{const id=e.target.value;setCid(id);if(!id)setChat([]);else void guard(async()=>setChat(await api('thread',{agent_id:selected,conversation_id:id})))}}><option value="">New conversation</option>{threads.map(t=><option key={t.conversation_id} value={t.conversation_id}>{t.title}</option>)}</select></div>
    <div className="messages">{chat.map((m,i)=><div className={'message '+m.role} key={i}><div className="eyebrow">{m.role}</div><div style={{whiteSpace:'pre-wrap'}}>{m.content}</div>{m.id&&<button onClick={()=>setReply(m.id)}>Reply</button>}</div>)}</div>
    {reply&&<button onClick={()=>setReply('')}>Remove reply reference</button>}
    <label>Attach a local text file<input type="file" accept=".txt,.md,.rs,.py,.json,.csv,.sql,.log" onChange={async e=>{const f=e.target.files?.[0];if(!f)return;if(f.size>12000){setError('Text attachment exceeds 12 KB');return}const text=await f.text();setMessage(m=>m+'\n--- '+f.name+' ---\n'+text)}}/></label>
    <label>Reference agents, skills, routines and files<select multiple value={mentions} onChange={e=>setMentions(Array.from(e.target.selectedOptions,o=>o.value))}>{agents.filter(a=>a.id!==selected&&a.status==='active').map(a=><option key={'agent:'+a.id} value={'agent:'+a.id}>Agent · {a.name}</option>)}{skills.filter(s=>s.status==='approved').map(s=><option key={'skill:'+s.id} value={'skill:'+s.id}>Skill · {s.name} v{s.revision}</option>)}{chatRoutines.map(r=><option key={'routine:'+r.id} value={'routine:'+r.id}>Routine · {r.name}</option>)}{chatDocs.map(d=><option key={'document:'+d.id} value={'document:'+d.id}>Document · {d.name}</option>)}{availableArtifacts.map(a=><option key={'artifact:'+a.id} value={'artifact:'+a.id}>Artifact · {a.title} · {a.id}</option>)}</select></label>
    <label>Attach a vision image<input type="file" accept="image/png,image/jpeg" onChange={e=>{const f=e.target.files?.[0];if(!f)return;if(f.size>4000000){setError('Image exceeds 4 MB');return}const reader=new FileReader();reader.onload=()=>setImage(String(reader.result));reader.readAsDataURL(f)}}/></label>
    {image&&<button onClick={()=>setImage('')}>Remove image</button>}
    <button disabled={!cid} onClick={()=>void guard(async()=>{const data=await api('thread.export',{agent_id:selected,conversation_id:cid});const url=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='vijaya-thread.json';a.click();URL.revokeObjectURL(url)})}>Export conversation</button>
    <textarea aria-label="Chat message" value={message} onChange={e=>setMessage(e.target.value)}/><button className="primary" disabled={busy||!message.trim()} onClick={()=>void guard(async()=>{const m=message;const r=await api('chat',{agent_id:selected,message:m,mentions:mentions.map(x=>({type:x.split(':')[0],id:x.split(':')[1]})),conversation_id:cid||undefined,image:image||undefined,reply_to:reply||undefined});setCid(r.conversation_id);setChat(c=>[...c,{role:'user',content:m},{role:'assistant',content:r.content}]);setMessage('');setImage('');setMentions([]);setReply('');await loadThreads()})}>Send</button><button disabled={busy||!cid} onClick={()=>void guard(async()=>{await api('chat',{agent_id:selected,conversation_id:cid,regenerate:true});setChat(await api('thread',{agent_id:selected,conversation_id:cid}))})}>Regenerate</button>
   </section>
  </>}
  {tab==='Connections'&&<AsuraConnections/>}
  {tab==='Pages'&&<AsuraPages key={selected} agent={selected}/>}
  {tab==='Runs'&&<section><h3>Task runs</h3><button className="danger" onClick={()=>{if(confirm('Stop all Asura work and disable routines?'))void guard(()=>mutate('stop-all',{confirm:true}))}}>Stop all</button>
   {items.map(r=><div className="item" key={r.id}><div><strong>{r.objective}</strong><small>{r.status} · {r.id}</small></div><div className="actions">
    <button onClick={()=>void guard(async()=>setDetail(await api('run',{id:r.id})))}>Inspect</button>
    {r.status==='queued'&&<button onClick={()=>{void run(r.id)}}>Run</button>}
    {['queued','preparing','running','paused','blocked','interrupted'].includes(r.status)&&<button onClick={()=>void guard(()=>mutate('cancel',{id:r.id}))}>Cancel</button>}
    {r.status==='running'&&<button onClick={()=>void guard(()=>mutate('pause',{id:r.id}))}>Pause</button>}
    {['queued','preparing','planning','running','paused','planned'].includes(r.status)&&<button onClick={()=>void guard(async()=>{const goal=prompt('Revised objective',r.objective);if(!goal)return;const d=await api('run',{id:r.id});await api('steer',{id:r.id,objective:goal,expected_updated_at:d.run.updated_at,web_confirm:confirmPreviousUrls(d.run.urls_json)});await loadTab('Runs')})}>Revise objective</button>}
    {r.status==='awaiting_clarification'&&<button onClick={()=>void guard(async()=>{const d=await api('run',{id:r.id});const e=d.events.filter((x:Row)=>x.kind==='clarification.requested').at(-1);const question=e?JSON.parse(e.payload).question:'Clarification required';const answer=prompt(question);if(answer?.trim()){await api('steer',{id:r.id,expected_updated_at:d.run.updated_at,objective:d.run.objective+'\nClarification: '+answer,web_confirm:confirmPreviousUrls(d.run.urls_json)});await loadTab('Runs')}})}>Answer question</button>}
    {r.status==='planned'&&<button onClick={()=>{if(confirm('Execute the reviewed plan?'))void guard(()=>mutate('start',{id:r.id}))}}>Start plan</button>}
    {r.status==='succeeded'&&<button onClick={()=>void guard(async()=>{const d=await api('run',{id:r.id});setSelected(d.run.agent_id);setEditingRoutine(null);setItemName('');setObjective(d.run.objective);setKind('interval');setRoutineSkill(d.run.skill_id||'');setRoutineFormat('markdown');setRoutineLimit(10);setTab('Routines');setNotice('Review the draft and choose a schedule before creating it.')})}>Draft routine</button>}
    {r.status==='succeeded'&&<button onClick={()=>void guard(async()=>{const n=prompt('Skill name');if(n)await api('skill.from-run',{run_id:r.id,name:n,confirm:true})})}>Save as skill</button>}
    {r.status==='paused'&&<button onClick={()=>void guard(()=>mutate('resume',{id:r.id}))}>Resume</button>}
    {['blocked','interrupted','cancelled'].includes(r.status)&&<button onClick={()=>void guard(async()=>{const d=await api('run',{id:r.id});const web_confirm=confirmPreviousUrls(d.run.urls_json);await mutate('retry',{id:r.id,web_confirm})})}>Retry as new run</button>}
    {['preparing','running','verifying'].includes(r.status)&&<button onClick={()=>void guard(()=>mutate('recover',{id:r.id}))}>Recover stopped run</button>}
   </div></div>)}
   {running&&<p role="status">Executing {running}</p>}{detail&&<>
    {(detail.children||[]).map((child:Row)=><div className="item" key={child.id}><div>{child.objective}<small>{child.status}{child.error?' · '+child.error:''}</small></div><button onClick={()=>void guard(async()=>setDetail(await api('run',{id:child.id})))}>Inspect child</button></div>)}
    {detail.budget&&<p>Shared budget · {detail.budget.tool_calls}/{detail.budget.max_tool_calls} tool calls · {detail.budget.children}/{detail.budget.max_children} children</p>}
    <pre>{JSON.stringify(detail,null,2)}</pre>
    {(detail.stages||[]).map((s:Row)=><div className="item" key={s.id}><strong>{s.relative_path}</strong><button onClick={()=>void guard(async()=>{setDetail({...detail,preview:await api('stage.preview',{id:s.id})})})}>Preview change</button><button onClick={()=>{if(confirm('Request approval for this staged change?'))void guard(async()=>{await api('apply.request',{stage_id:s.id,confirm:true});setNotice('Review in Approvals.')})}}>Request apply approval</button></div>)}
    {detail.preview&&<pre>{detail.preview.diff}</pre>}
    {status.sandboxed_commands&&chosen.length>0&&<button onClick={()=>{if(confirm('Copy the selected directory into an isolated Python test workspace?'))void guard(async()=>{await api('test.request',{run_id:detail.run.id,resource_id:chosen[0],confirm:true});setNotice('Review the test request in Approvals.')})}}>Request isolated test</button>}
   </>}
  </section>}
  {tab==='Memory'&&selected&&<section><h3>Private memory</h3><label>Memory<textarea value={body} onChange={e=>setBody(e.target.value)}/></label><label>Source<input value={source} onChange={e=>setSource(e.target.value)}/></label>
   <label>Expires at (optional)<input type="datetime-local" value={expiry} onChange={e=>setExpiry(e.target.value)}/></label>
   <button onClick={()=>void guard(async()=>{const data=await api('memory.export',{agent_id:selected});const url=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='vijaya-memory.json';a.click();URL.revokeObjectURL(url)})}>Export memory</button>
   <button onClick={()=>{if(confirm('Delete all private memory for this agent?'))void guard(()=>mutate('memory.reset',{agent_id:selected,confirm:true}))}}>Reset private memory</button>
   <button disabled={!body.trim()} onClick={()=>{if(confirm('Approve this memory for this agent?'))void guard(async()=>{await mutate('memory.add',{agent_id:selected,body,source,expires_at:expiry?new Date(expiry).toISOString():undefined,confirm:true});setBody('');setExpiry('')})}}>Approve memory</button>
   {items.map(m=><div className="item" key={m.id}><div>{m.body}<small>{m.source} · {m.status}</small></div>
    {m.status==='suggested'&&['approve','reject'].map(decision=><button key={decision} onClick={()=>void guard(()=>mutate('memory.'+decision,{id:m.id,confirm:true}))}>{decision}</button>)}
    {m.status==='approved'&&<button onClick={()=>{const text=prompt('Correct memory',m.body);if(text)void guard(()=>mutate('memory.correct',{id:m.id,body:text,confirm:true}))}}>Correct</button>}<button onClick={()=>{if(confirm('Forget this memory?'))void guard(()=>mutate('memory.forget',{id:m.id,confirm:true}))}}>Forget</button></div>)}
   <h3>Shared memory</h3><p>Shared facts are available only to agents you explicitly grant access.</p>
   <button disabled={!body.trim()} onClick={()=>{if(confirm('Save this fact to shared memory?'))void guard(async()=>{await mutate('shared-memory.add',{body,source,expires_at:expiry?new Date(expiry).toISOString():undefined,confirm:true});setBody('');setExpiry('')})}}>Save shared fact</button>
   {shared.map(m=><div className="item" key={m.id}><div>{m.body}<small>{m.source}{m.expires_at?' · Expires '+m.expires_at:''}</small></div>
    <button onClick={()=>{if(confirm('Change access for this agent?'))void guard(()=>mutate(m.granted?'shared-memory.revoke':'shared-memory.grant',{id:m.id,agent_id:selected,confirm:true}))}}>{m.granted?'Revoke access':'Grant access'}</button>
    <button onClick={()=>{if(confirm('Remove this fact for all agents?'))void guard(()=>mutate('shared-memory.forget',{id:m.id,confirm:true}))}}>Forget</button></div>)}
  </section>}
  {tab==='Tools'&&selected&&toolPolicy&&<section><h3>Tool restrictions</h3>
   <p>Require plan approval or block individual tools. Built-in effect approvals always remain in force.</p>
   {policyTools.filter(t=>t!=='user.clarify').map(t=><label key={t}>{t}<select value={toolPolicy.denied.includes(t)?'deny':(toolPolicy.ask||[]).includes(t)?'ask':'allow'} onChange={e=>setToolPolicy({...toolPolicy,denied:[...toolPolicy.denied.filter((x:string)=>x!==t),...(e.target.value==='deny'?[t]:[])],ask:[...(toolPolicy.ask||[]).filter((x:string)=>x!==t),...(e.target.value==='ask'?[t]:[])]})}><option value="allow">Built-in policy</option><option value="ask" disabled={['fs.apply','artifact.export','test.run'].includes(t)}>Ask for plan approval</option><option value="deny">Block</option></select></label>)}
   <button onClick={()=>{if(confirm('Save tool restrictions? Existing effect approvals will need to be requested again.'))void guard(async()=>{setToolPolicy(await api('policy.set',{agent_id:selected,expected_revision:toolPolicy.revision,denied:toolPolicy.denied,ask:toolPolicy.ask||[],confirm:true}));setNotice('Tool restrictions saved.')})}}>Save restrictions</button>
   <button onClick={()=>void guard(async()=>setToolPolicy(await api('policy.get',{agent_id:selected})))}>Reload restrictions</button>
  </section>}
  {tab==='Tools'&&selected&&<section><h3>Custom tools</h3>
   <p>Define a reviewed tool using an existing read-only operation. Each revision needs a synthetic fixture and approval.</p>
   <label>Name<input value={toolName} onChange={e=>setToolName(e.target.value)}/></label>
   <label>Base operation<select value={toolBase} onChange={e=>setToolBase(e.target.value)}>{['fs.read_text','fs.stat','fs.checksum','math.calculate'].map(b=><option key={b}>{b}</option>)}</select></label>
   <label>Description<textarea value={toolDescription} onChange={e=>setToolDescription(e.target.value)}/></label>
   <label>Synthetic fixture JSON<textarea value={toolFixture} onChange={e=>setToolFixture(e.target.value)}/></label>
   <button disabled={busy||!toolName.trim()||!toolDescription.trim()} onClick={()=>void guard(async()=>{
     await api('custom-tool.create',{agent_id:selected,name:toolName,base_tool:toolBase,description:toolDescription,fixture:JSON.parse(toolFixture)});
     setToolName('');setToolDescription('');await loadAgent(selected);setNotice('Tool draft created.')
   })}>Create draft</button>
   {customTools.filter(t=>t.base_tool!=='mcp.call').map(t=><div className="item" key={t.id}><div><strong>{t.name} v{t.revision}</strong><small>{t.base_tool} · {t.status}</small><p>{t.description}</p></div>
    {t.status==='draft'&&<button onClick={()=>void guard(async()=>{await api('custom-tool.test',{agent_id:selected,id:t.id});await loadAgent(selected);setNotice('Fixture passed.')})}>Test fixture</button>}
    {t.status==='tested'&&<button onClick={()=>{if(confirm('Approve this read-only tool revision?'))void guard(async()=>{await api('custom-tool.approve',{agent_id:selected,id:t.id,confirm:true});await loadAgent(selected)})}}>Approve</button>}
    {t.status==='approved'&&<button onClick={()=>{if(confirm('Revoke this tool revision?'))void guard(async()=>{await api('custom-tool.revoke',{agent_id:selected,id:t.id,confirm:true});await loadAgent(selected)})}}>Revoke</button>}
   </div>)}
  </section>}
  {tab==='Tools'&&selected&&<section><h3>Local MCP tools</h3>
   <p>Review a Python stdio server. Execution requires the Linux isolation sandbox and has no network or workspace access.</p>
   {!status.sandboxed_commands&&<p>Isolation is unavailable on this host. MCP execution is disabled.</p>}
   <label>Absolute Python server path<input value={mcpPath} onChange={e=>{setMcpPath(e.target.value);setMcpPreview(null);setMcpInspection(null)}}/></label>
   <button disabled={!mcpPath||busy} onClick={()=>void guard(async()=>{setMcpPreview(await api('mcp.preview',{agent_id:selected,path:mcpPath}));setMcpInspection(null)})}>Review checksum</button>
   {mcpPreview&&<><p>SHA-256 {mcpPreview.sha256} · {mcpPreview.bytes} bytes</p><details><summary>Review server source</summary><pre>{mcpPreview.source}</pre></details><button disabled={!mcpPreview.sandbox_available||busy} onClick={()=>{if(confirm('Run this exact server in the isolated sandbox to list tools?'))void guard(async()=>setMcpInspection(await api('mcp.inspect',{agent_id:selected,path:mcpPath,sha256:mcpPreview.sha256,confirm:true})))}}>Inspect isolated server</button></>}
   {mcpInspection?.tools?.map((t:Row)=><div className="item" key={t.sha256}><div><strong>{t.descriptor.name}</strong><pre>{JSON.stringify(t.descriptor,null,2)}</pre></div>
    <button onClick={()=>{if(confirm('Create a draft for this exact tool?'))void guard(async()=>{await api('mcp.install',{agent_id:selected,path:mcpPath,sha256:mcpPreview?.sha256,descriptor:t.descriptor,descriptor_sha256:t.sha256,confirm:true});await loadAgent(selected);setNotice('MCP draft installed for testing.')})}}>Create draft</button></div>)}
   {mcpTools.map(t=><div className="item" key={t.id}><div><strong>{t.name}</strong><small>{t.status}</small><pre>{t.fixture_json}</pre></div>
    {t.status==='draft'&&<button onClick={()=>{const raw=prompt('Enter fixture JSON with arguments and expected result','{"arguments":{},"expected":{"content":[]}}');if(raw&&confirm('Run this fixture in the isolated sandbox?'))void guard(async()=>{await api('mcp.test',{...JSON.parse(raw),agent_id:selected,id:t.id,confirm:true});await loadAgent(selected);setNotice('MCP fixture passed.')})}}>Test fixture</button>}
    {t.status==='tested'&&<button onClick={()=>{const evidence=JSON.parse(t.test_result);if(confirm('Approve this tested MCP tool?'))void guard(async()=>{await api('mcp.approve',{agent_id:selected,id:t.id,descriptor_sha256:evidence.descriptor_sha256,confirm:true});await loadAgent(selected)})}}>Approve</button>}
    {t.status==='approved'&&<button onClick={()=>{if(confirm('Revoke this MCP tool?'))void guard(async()=>{await api('mcp.revoke',{agent_id:selected,id:t.id,confirm:true});await loadAgent(selected)})}}>Revoke</button>}</div>)}
  </section>}
  {tab==='Skills'&&selected&&<section><h3>Procedures</h3>
   <label>Review a skill package<input type="file" accept=".json,application/json" onChange={e=>{const f=e.target.files?.[0];setSkillPackage(null);if(f)void guard(async()=>{if(f.size>65536)throw new Error('Skill package exceeds 64 KB');const p=JSON.parse(await f.text());if(p.manifest?.schema!=='asuras.skill-package/v1'||typeof p.sha256!=='string')throw new Error('Invalid skill package');setSkillPackage(p)})}}/></label>
   {skillPackage&&<div><p>{skillPackage.manifest.name} · {skillPackage.manifest.license}</p><pre>{JSON.stringify(skillPackage,null,2)}</pre>
    <button onClick={()=>{if(confirm('Import this package as an unapproved draft?'))void guard(async()=>{await api('skill.import',{agent_id:selected,manifest:skillPackage.manifest,sha256:skillPackage.sha256,confirm:true});setSkillPackage(null);await loadTab('Skills');setNotice('Package imported as a draft.')})}}>Import draft</button>
    <button onClick={()=>setSkillPackage(null)}>Dismiss</button></div>}
   <button onClick={()=>void guard(async()=>setStarterSkills(await api('skill.templates')))}>Browse starter skills</button>
   {starterSkills.length>0&&<label>Starter skill<select defaultValue="" onChange={e=>{const t=starterSkills.find(x=>x.id===e.target.value);if(t){setItemName(t.name);setBody(JSON.stringify(t.manifest,null,2));setNotice('Starter copied to the draft form for review.')}}}><option value="">Select a template</option>{starterSkills.map(t=><option key={t.id} value={t.id}>{t.name} · {t.license}</option>)}</select></label>}<label>Name<input value={itemName} onChange={e=>setItemName(e.target.value)}/></label><label>Procedure<textarea value={body} onChange={e=>setBody(e.target.value)}/></label>
   <button disabled={!itemName||!body} onClick={()=>void guard(async()=>{await mutate('skill.create',{agent_id:selected,name:itemName,body});setBody('');setItemName('')})}>Create draft</button>
   {items.map(s=><div className="item" key={s.id}><div><strong>{s.name} v{s.revision}</strong><small>{s.status}</small><p>{s.body}</p></div><button onClick={()=>void guard(async()=>setDetail(await api('skill.preview',{id:s.id})))}>Review version</button>{s.status==='draft'&&<button onClick={()=>void guard(()=>mutate('skill.test',{id:s.id}))}>Validate text</button>}{s.status==='approved'&&<button onClick={()=>{if(confirm('Create a new draft from this revision?'))void guard(()=>mutate('skill.rollback',{id:s.id,agent_id:selected,confirm:true}))}}>Copy revision</button>}{s.status==='approved'&&<button onClick={()=>{const target=prompt('Destination agent ID: '+agents.filter(a=>a.id!==selected&&a.status==='active').map(a=>a.name+' '+a.id).join(', '));if(target)void guard(()=>mutate('skill.assign',{id:s.id,agent_id:target,confirm:true}))}}>Assign to agent</button>}{s.status==='tested'&&<button onClick={()=>{if(confirm('Approve this procedure?'))void guard(()=>mutate('skill.approve',{id:s.id,confirm:true}))}}>Approve</button>}</div>)}
   {items.filter(s=>s.status==='approved').map(s=><button key={'export-'+s.id} onClick={()=>void guard(async()=>{const p=await api('skill.export',{id:s.id});const url=URL.createObjectURL(new Blob([JSON.stringify(p,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='vijaya-skill-'+s.id+'.json';a.click();URL.revokeObjectURL(url)})}>Export {s.name} v{s.revision}</button>)}
   {detail&&<><h4>Version review</h4><pre>{detail.diff}</pre><pre>{JSON.stringify(detail.manifest,null,2)}</pre></>}
  </section>}
  {tab==='Routines'&&<section><h3>Local routines</h3><p>Background work runs only while Vijaya is open or its local API is running and the drive is connected.</p>
   {selected&&<div><button onClick={()=>void guard(async()=>{const s=await api('suggestion.list',{agent_id:selected});setSuggestions(s.suggestions);setSuggestionsMuted(s.muted)})}>Review routine suggestions</button>
    {suggestions!==null&&<><p>{suggestionsMuted?'Suggestions muted.':suggestions.length?'Suggestions use repeated completed tasks from the last 30 days.':'No suggestions from recent task history.'}</p>
     <button onClick={()=>void guard(async()=>{const r=await api('suggestion.mute',{agent_id:selected,muted:!suggestionsMuted,confirm:true});setSuggestionsMuted(r.muted);setSuggestions([])})}>{suggestionsMuted?'Unmute suggestions':'Mute suggestions'}</button>
     {suggestions.map(s=><div className="item" key={s.key}><div><strong>{s.objective}</strong><small>{s.reason}</small></div><button onClick={()=>{setEditingRoutine(null);setItemName('');setObjective(s.objective);setKind('interval');setRoutineSkill('');setRoutineResource('');setNotice('Draft populated. Review the schedule before creating a disabled routine.')}}>Draft routine</button><button onClick={()=>void guard(async()=>{await api('suggestion.dismiss',{agent_id:selected,key:s.key,confirm:true});setSuggestions(suggestions.filter(x=>x.key!==s.key))})}>Dismiss for 30 days</button></div>)}</>}
   </div>}
   <label className="check"><input type="checkbox" checked={!!status.background} onChange={e=>{const on=e.target.checked;if(confirm('Change background runner setting?'))void guard(async()=>{await api('background',{enabled:on,confirm:true});await refresh()})}}/> Enable background runner</label>
   <label>Name<input value={itemName} onChange={e=>setItemName(e.target.value)}/></label><label>Objective<textarea value={objective} onChange={e=>setObjective(e.target.value)}/></label>
   <label>Trigger<select value={kind} onChange={e=>setKind(e.target.value)}><option value="interval">Interval</option><option value="once">Once</option><option value="cron">Calendar</option>{status.filesystem&&<option value="file">Directory change</option>}</select></label>
   {kind==='cron'&&<><label>Cron expression<input value={schedule} onChange={e=>setSchedule(e.target.value)}/></label><label>IANA time zone<input value={zone} onChange={e=>setZone(e.target.value)}/></label></>}
   <label>Pinned skill<select value={routineSkill} onChange={e=>setRoutineSkill(e.target.value)}><option value="">None</option>{skills.filter(s=>s.status==='approved').map(s=><option key={s.id} value={s.id}>{s.name} v{s.revision}</option>)}</select></label>
   <label>Daily run limit<input type="number" min={1} max={100} value={routineLimit} onChange={e=>setRoutineLimit(Number(e.target.value))}/></label>
   <label>Output format<select value={routineFormat} onChange={e=>setRoutineFormat(e.target.value)}>{reportFormats.map(f=><option key={f}>{f}</option>)}</select></label>
   <label>Interval in seconds<input type="number" min={30} value={seconds} onChange={e=>setSeconds(Number(e.target.value))}/></label>
   {kind==='file'&&<label>Granted directory<select value={routineResource} onChange={e=>setRoutineResource(e.target.value)}><option value="">Select grant</option>{resources.filter(r=>!r.revoked).map(r=><option key={r.id} value={r.id}>{r.path}</option>)}</select></label>}
   <button disabled={!selected||!itemName||!objective||(kind==='file'&&!routineResource)} onClick={()=>void guard(async()=>{await mutate(editingRoutine?'routine.update':'routine.create',{id:editingRoutine?.id,expected_revision:editingRoutine?.revision,confirm:true,agent_id:selected,name:itemName,objective,kind,interval_seconds:seconds,schedule,timezone:zone,skill_id:routineSkill||undefined,daily_limit:routineLimit,format:routineFormat,resource_id:kind==='file'?routineResource:undefined});setEditingRoutine(null);setItemName('');setObjective('')})}>{editingRoutine?'Save disabled revision':'Create disabled routine'}</button>
   {editingRoutine&&<button onClick={()=>{setEditingRoutine(null);setItemName('');setObjective('')}}>Cancel edit</button>}
   {items.map(r=><div className="item" key={r.id}><div><strong>{r.name}</strong><small>{r.kind} · {r.enabled?'Enabled':'Disabled'}</small></div><button onClick={()=>void guard(async()=>{setSelected(r.agent_id);setEditingRoutine(r);setItemName(r.name);setObjective(r.objective);setKind(r.kind);setSeconds(r.interval_seconds);setSchedule(r.schedule||'0 18 * * 1-5');setZone(r.timezone||'UTC');setRoutineResource(r.resource_id||'');setRoutineSkill(r.skill_id||'');setRoutineLimit(r.daily_limit||10);setRoutineFormat(r.output_format||'markdown')})}>Edit</button><button onClick={()=>{if(confirm('Queue this routine now?'))void guard(async()=>{const job=await api('routine.run',{id:r.id,confirm:true});setNotice('Queued '+job.run_id)})}}>Run now</button><button onClick={()=>void guard(async()=>setDetail(await api('routine.test',{id:r.id})))}>Preview</button><button onClick={()=>{if(confirm('Change routine activation?'))void guard(()=>mutate('routine.enable',{id:r.id,enabled:!r.enabled,confirm:true}))}}>{r.enabled?'Pause':'Enable'}</button><button onClick={()=>void guard(async()=>setDetail(await api('routine.history',{id:r.id})))}>History</button><button onClick={()=>{if(confirm('Delete this routine? Its history will be kept.'))void guard(()=>mutate('routine.delete',{id:r.id,expected_revision:r.revision,confirm:true}))}}>Delete</button></div>)}
   {detail&&<pre>{JSON.stringify(detail,null,2)}</pre>}
  </section>}
  {tab==='Audit'&&<section><h3>Redacted audit log</h3><p>Exports omit prompts, memory and tool output.</p>
   <button disabled={busy} onClick={()=>void guard(async()=>{const data=await api('diagnostics.export');const url=URL.createObjectURL(new Blob([JSON.stringify(data,null,2)],{type:'application/json'}));const a=document.createElement('a');a.href=url;a.download='vijaya-diagnostics.json';a.click();URL.revokeObjectURL(url);setNotice('Redacted diagnostics saved.')})}>Save support diagnostics</button>
   <label>Remove telemetry before (RFC 3339)<input value={pruneBefore} onChange={e=>{setPruneBefore(e.target.value);setPrunePreview(null)}}/></label>
   <button disabled={busy} onClick={()=>void guard(async()=>setPrunePreview(await api('diagnostics.prune.preview',{before:pruneBefore})))}>Preview telemetry removal</button>
   {prunePreview&&<><p>{prunePreview.count} telemetry events eligible. Decisions and transcripts are retained.</p><button className="danger" onClick={()=>{if(confirm('Remove the previewed telemetry?'))void guard(async()=>{await api('diagnostics.prune',{before:pruneBefore,token:prunePreview.token,confirm:true});setPrunePreview(null);setNotice('Telemetry removed.')})}}>Remove previewed telemetry</button></>}
   {audit&&<><pre>{JSON.stringify(audit.entries,null,2)}</pre><button disabled={!audit.entries?.length} onClick={()=>void guard(async()=>setAudit(await api('audit.export',{after:audit.next})))}>Next page</button><button onClick={()=>{const blob=new Blob([JSON.stringify(audit,null,2)],{type:'application/json'});const url=URL.createObjectURL(blob);const a=document.createElement('a');a.href=url;a.download='vijaya-audit-page.json';a.click();URL.revokeObjectURL(url)}}>Save this page</button></>}
  </section>}
  {tab==='Artifacts'&&<section><h3>Reports</h3>{items.map(a=><div className="item" key={a.id}><div><strong>{a.title}</strong><small>{a.sha256}</small></div><button onClick={()=>void guard(async()=>{setDetail(await api('artifact',{id:a.id}));setExportId(a.id);setHistory([]);setArtifactDraft(null);setArtifactDiff('')})}>Preview</button>{a.agent_id===selected&&<button onClick={()=>{const target=prompt('Share with agent ID: '+agents.filter(x=>x.id!==selected&&x.status==='active').map(x=>x.name+' '+x.id).join(', '));if(target&&confirm('Grant this agent access to the artifact?'))void guard(async()=>{await api('artifact.grant',{id:a.id,owner_id:selected,agent_id:target,confirm:true});setNotice('Artifact shared.')})}}>Share</button>}</div>)}
    {detail&&<>{items.some(a=>a.id===exportId&&a.agent_id===selected)&&<div className="actions"><button onClick={()=>void guard(async()=>{setHistory(await api('artifact.revisions',{agent_id:selected,id:exportId}))})}>Revision history</button><button onClick={()=>setArtifactDraft(detail.text)}>Edit revision</button></div>}
    {history.map(r=><div className="item" key={r.id}><span>Revision {r.revision} · {r.created_at}</span><button onClick={()=>void guard(async()=>{const c=await api('artifact.compare',{agent_id:selected,id:exportId,other_id:r.id});setArtifactDiff(c.diff)})}>Compare</button><button onClick={()=>void guard(async()=>{const old=await api('artifact',{id:r.id});setArtifactDraft(old.text)})}>Use as draft</button></div>)}
    {artifactDiff&&<pre>{artifactDiff}</pre>}
    {artifactDraft!==null&&<div><label>Revision content<textarea value={artifactDraft} onChange={e=>setArtifactDraft(e.target.value)}/></label><button disabled={busy} onClick={()=>{if(confirm('Save this as a new immutable revision?'))void guard(async()=>{const next=await api('artifact.revise',{agent_id:selected,id:exportId,expected_sha256:detail.sha256,content:artifactDraft,confirm:true});await loadTab('Artifacts');setDetail(await api('artifact',{id:next.id}));setExportId(next.id);setNotice('Revision saved.')})}}>Save revision</button><button onClick={()=>setArtifactDraft(null)}>Cancel edit</button></div>}
    <p>{detail.format} · SHA-256 {detail.sha256}</p><pre>{detail.text}</pre>{detail.sources?.length>0&&<ul>{detail.sources.map((s:string,i:number)=><li key={i}>{s}</li>)}</ul>}<label>New absolute export path<input value={exportPath} onChange={e=>setExportPath(e.target.value)}/></label><button disabled={!exportPath} onClick={()=>{if(confirm('Request export to '+exportPath+'?'))void guard(async()=>{await api('export.request',{artifact_id:exportId,path:exportPath,confirm:true});setNotice('Review the request in Approvals.');setExportPath('')})}}>Request export approval</button></>}
  </section>}
  {tab==='Approvals'&&<section><h3>Action approvals</h3>{items.map(a=><div className="item" key={a.id}><div><strong>{a.state}</strong><pre>{a.action_json}</pre><small>Expires {a.expires_at}</small></div><div className="actions">
    {a.state==='pending'&&['approve_once','deny'].map(decision=><button key={decision} onClick={()=>{if(confirm(decision==='approve_once'?'Approve this exact action once?':'Deny this action?'))void guard(()=>mutate('approval.decide',{id:a.id,digest:a.digest,decision}))}}>{decision==='approve_once'?'Approve once':'Deny'}</button>)}
    {a.state==='approved'&&(JSON.parse(a.action_json).kind==='tool.plan'?<button onClick={()=>{if(confirm('Run this approved plan once?'))void guard(async()=>{await api('start',{id:a.run_id});const result=await api('execute',{id:a.run_id});setNotice('Run status · '+result.status);await loadTab('Approvals')})}}>Run approved plan</button>:<button onClick={()=>{if(confirm('Execute this approved action once?'))void guard(()=>mutate(JSON.parse(a.action_json).kind==='fs.apply'?'approval.execute':JSON.parse(a.action_json).kind==='test.run'?'test.execute':'export.execute',{id:a.id,digest:a.digest}))}}>Execute approved action</button>)}</div></div>)}</section>}
  {tab==='Inbox'&&<section><h3>Local notifications</h3>
   {desktopNotify!==null&&<label className="check"><input type="checkbox" checked={desktopNotify} onChange={e=>{const enabled=e.target.checked;if(confirm('Change native desktop notifications?'))void guard(async()=>{const result=await api('notification.desktop.set',{enabled,confirm:true});setDesktopNotify(result.enabled);setNotice('Desktop notification setting saved.')})}}/> Enable native desktop notifications</label>}
   {quiet&&<div><label className="check"><input type="checkbox" checked={!!quiet.enabled} onChange={e=>setQuiet({...quiet,enabled:e.target.checked})}/> Suppress inbox attention during quiet hours</label>
    <div className="inline"><label>Start<input type="time" value={quiet.start} onChange={e=>setQuiet({...quiet,start:e.target.value})}/></label><label>End<input type="time" value={quiet.end} onChange={e=>setQuiet({...quiet,end:e.target.value})}/></label><label>Time zone<input value={quiet.timezone} onChange={e=>setQuiet({...quiet,timezone:e.target.value})}/></label></div>
    <button onClick={()=>{if(confirm('Save quiet hours?'))void guard(async()=>{await api('notification.quiet.set',{...quiet,confirm:true});const q=await api('notification.quiet');setQuiet(q.settings);setAttention(q.attention_count);setNotice('Quiet hours saved.')})}}>Save quiet hours</button>
    <p>Notifications remain available in the inbox during quiet hours.</p></div>}{items.map(n=><div className="item" key={n.id}><div>{n.body}<small>{n.created_at}</small></div><div className="actions">{n.run_id&&<button onClick={()=>{setFocusedRun(n.run_id);setTab('Runs')}}>View run</button>}{!n.seen&&<button onClick={()=>void guard(()=>mutate('notification.read',{id:n.id}))}>Mark read</button>}</div></div>)}</section>}
  <section><button onClick={()=>{if(confirm('Disable Asuras and stop background admission?'))void guard(async()=>{await api('stop-all',{confirm:true});await api('enable',{enabled:false,confirm:true});await refresh()})}}>Disable Asuras</button></section>
  </>}
 </div>;
 async function loadThreads(){setThreads(await api('threads',{agent_id:selected}))}
}
