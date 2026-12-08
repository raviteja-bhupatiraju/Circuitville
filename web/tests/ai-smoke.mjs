// Actual compiled Rust assistant + browser fetch bridge, using fake keys only.
import {createServer} from 'node:http';
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
import {install} from './worker-adapter.mjs';
process.on('uncaughtException', error => { console.error(error); process.exit(1); });
install();
globalThis.Window = class { static [Symbol.hasInstance](value) { return value === globalThis; } };
const stored = new Map();
globalThis.localStorage = {getItem:k=>stored.get(k)??null, setItem:(k,v)=>stored.set(k,String(v))};
const requests = [];
let aborted = false;
let retries = 0;
const key = 'fake-session-key-never-persist';
const tool = (name,args) => ({choices:[{message:{content:'A proposed change.',tool_calls:[{id:'call1',type:'function',function:{name,arguments:JSON.stringify(args)}}]}}]});
const server = createServer(async (req,res) => {
    let raw = ''; for await (const chunk of req) raw += chunk;
    const body = raw ? JSON.parse(raw) : null;
    requests.push({url:req.url,headers:req.headers,body});
    res.setHeader('Access-Control-Allow-Origin','*');
    res.setHeader('Access-Control-Allow-Headers','authorization,content-type,x-api-key,anthropic-version,anthropic-dangerous-direct-browser-access');
    res.setHeader('Content-Type','application/json');
    const send = value => res.end(JSON.stringify(value));
    if (req.url.startsWith('/slow/')) {
        res.on('close',()=>{ if (!res.writableEnded) aborted=true; });
        setTimeout(()=>send({choices:[{message:{content:'too late'}}]}),10000).unref();
    } else if (req.url.startsWith('/retry-cancel/')) {
        res.statusCode=429;res.setHeader('Retry-After','5');send({error:{message:'retry later'}});
    } else if (req.url.startsWith('/retry/')) {
        if(retries++===0){res.statusCode=429;res.setHeader('Retry-After','1');send({error:{message:'retry later'}});}
        else send({choices:[{message:{content:'Retry succeeded.'}}]});
    } else if (req.url.startsWith('/reject/')) {
        res.statusCode=401; send({error:{message:`Rejected ${key}`}});
    } else if (req.url.includes('/models')) {
        send({data:[{id:'mock',name:'Mock model'}]});
    } else if (req.url.startsWith('/anthropic/')) {
        send({content:[{type:'text',text:'Anthropic browser request succeeded.'}]});
    } else if (body?.messages.at(-1)?.role==='tool') {
        send({choices:[{message:{content:'Tool round trip complete.'}}]});
    } else if (req.url.startsWith('/cancel-tools/')) {
        send({choices:[{message:{content:'Run then edit.',tool_calls:[
            {id:'run-cancel',type:'function',function:{name:'code_run',arguments:'{"seconds":2}'}},
            {id:'skip-cancel',type:'function',function:{name:'circuit_add',arguments:'{"type":"resistor"}'}}
        ]}}]});
    } else if (req.url.startsWith('/continue/')) {
        send({choices:[{message:{content:'Continued after cancellation.'}}]});
    } else if (req.url.startsWith('/auto/')) {
        send(tool('code_run',{seconds:.02}));
    } else {
        send(tool('circuit_add',{type:'resistor',explain:'A resistor for the circuit.'}));
    }
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const base=`http://127.0.0.1:${server.address().port}`;
try {
    const mod=await import('../../dist/web/pkg/circuitville.js');
    await mod.default({module_or_path:await readFile(new URL('../../dist/web/pkg/circuitville_bg.wasm',import.meta.url))});
    mod.WebTestHost.configure(new URL('./worker-adapter.mjs',import.meta.url).href);
    const host=new mod.WebTestHost();
    const state=()=>JSON.parse(host.ai_snapshot());
    const until=async condition=>{
        const end=Date.now()+10000;
        while(Date.now()<end){const s=state();if(condition(s))return s;await new Promise(r=>setTimeout(r,20));}
        throw new Error('Assistant timed out: '+host.ai_snapshot());
    };
    host.ai_models('custom',base+'/openai/v1',key);
    assert.deepEqual((await until(s=>s.models!==null)).models.ids,['mock']);
    assert.equal(requests.at(-1).headers.authorization,`Bearer ${key}`);
    const initial=state().parts;
    host.ai_start('custom',base+'/openai/v1',` ${key}\n`,'Add a resistor',1);
    let result=await until(s=>!s.busy);
    assert.equal(result.parts,initial+1);
    assert.ok(result.lines.some(l=>l.text==='Tool round trip complete.'));
    assert.ok(requests.some(r=>r.body?.messages.at(-1)?.role==='tool'));
    host.ai_start('custom',base+'/teach/v1',key,'Propose another resistor',0);
    result=await until(s=>!s.busy);
    assert.equal(result.parts,initial+1);
    assert.equal(result.proposals,1);
    host.ai_accept();assert.equal(state().parts,initial+2);
    host.run("print('auto python')\n");
    while(JSON.parse(host.snapshot()).running)await new Promise(r=>setTimeout(r,20));
    host.ai_start('custom',base+'/auto/v1',key,'Run the program',2);
    result=await until(s=>!s.busy);
    assert.ok(requests.some(r=>r.url.startsWith('/auto/')&&r.body.messages.some(m=>m.role==='tool'&&m.content.includes('auto python'))));
    host.ai_start('custom',base+'/retry/v1',key,'Retry busy provider',1);
    result=await until(s=>!s.busy);
    assert.ok(result.lines.some(l=>l.text==='Retry succeeded.'));
    assert.equal(retries,2);
    const backoff=Date.now();
    host.ai_start('custom',base+'/retry-cancel/v1',key,'Cancel retry backoff',1);
    await until(()=>requests.some(r=>r.url.startsWith('/retry-cancel/')));
    host.ai_cancel();await until(s=>!s.busy);
    assert.ok(Date.now()-backoff<1500,'Stop should interrupt retry backoff');
    host.run("from time import sleep\nsleep(5)\n");
    while(!JSON.parse(host.snapshot()).running)await new Promise(r=>setTimeout(r,20));
    const partsBeforeCancel=state().parts;
    host.ai_start('custom',base+'/cancel-tools/v1',key,'Run then add a resistor',1);
    await until(()=>requests.some(r=>r.url.startsWith('/cancel-tools/')));
    await new Promise(r=>setTimeout(r,80));
    const cancelledAt=Date.now();host.ai_cancel();
    result=await until(s=>!s.busy);
    assert.ok(Date.now()-cancelledAt<1000,'Stop must interrupt code_run tool wait');
    assert.equal(result.parts,partsBeforeCancel,'Tools after a cancelled tool must not run');
    host.ai_start('custom',base+'/continue/v1',key,'Continue safely',1);
    await until(s=>!s.busy);
    const continuation=requests.find(r=>r.url.startsWith('/continue/'));
    const resultIds=continuation.body.messages.filter(m=>m.role==='tool').map(m=>m.tool_call_id);
    assert.ok(resultIds.includes('run-cancel')&&resultIds.includes('skip-cancel'),'All cancelled tool ids must receive transcript results');
    host.ai_models('anthropic'  ,base+'/anthropic',key);
    assert.deepEqual((await until(s=>s.models!==null)).models.ids,['mock']);
    host.ai_start('anthropic',base+'/anthropic',key,'Hello',1);
    result=await until(s=>!s.busy);
    assert.ok(result.lines.some(l=>l.text==='Anthropic browser request succeeded.'));
    const anthropic=requests.find(r=>r.url==='/anthropic/v1/messages');
    assert.equal(anthropic.headers['x-api-key'],key);
    assert.equal(anthropic.headers['anthropic-dangerous-direct-browser-access'],'true');
    assert.ok(anthropic.body.tools.some(t=>t.input_schema));
    host.ai_start('custom',base+'/reject/v1',key,'Check authentication',1);
    result=await until(s=>!s.busy);
    assert.ok(result.lines.some(l=>l.kind==='error'&&l.text.includes('401')));
    assert.ok(!JSON.stringify(result).includes(key));
    host.ai_models('custom',base+'/reject/v1',key);
    assert.match((await until(s=>s.models!==null)).models.error,/key/);
    const before=requests.length;
    host.ai_start('openai',base+'/offline','', 'What is a resistor?',0);
    result=await until(s=>!s.busy);
    assert.equal(requests.length,before,'Missing key uses the offline helper');
    const start=Date.now();
    host.ai_start('custom',base+'/slow/v1',key,'Slow request',1);
    await until(()=>requests.some(r=>r.url.startsWith('/slow/')));
    host.ai_cancel();
    result=await until(s=>!s.busy);
    assert.ok(Date.now()-start<1500,'Stop should cancel promptly');
    for(let i=0;i<50&&!aborted;i++)await new Promise(r=>setTimeout(r,20));
    assert.equal(aborted,true,'Browser fetch must be aborted');
    const originalFetch=globalThis.fetch;
    globalThis.fetch=async()=>{throw new TypeError('CORS blocked');};
    host.ai_start('custom',base+'/blocked/v1',key,'Network failure',1);
    result=await until(s=>!s.busy);
    assert.ok(result.lines.some(l=>l.kind==='error'&&l.text.includes('CORS')));
    globalThis.fetch=originalFetch;
    assert.ok(!JSON.stringify([...stored]).includes(key),'Key must not be persisted');
    assert.ok(requests.every(r=>!JSON.stringify(r.body).includes(key)),'Key must not enter model transcripts or tools');
    console.log('WASM assistant: model discovery, BYOK auth, tool edits/proposals, Anthropic, errors, offline helper, cancellation and key privacy passed.');
} finally { server.closeAllConnections(); await new Promise(resolve=>server.close(resolve)); }

