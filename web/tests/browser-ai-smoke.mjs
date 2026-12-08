import {chromium} from 'playwright';
import {createServer} from 'node:http';
import assert from 'node:assert/strict';
const key='fake-browser-session-key';
const server=createServer(async(req,res)=>{
    const blocked=req.url.startsWith('/blocked/');
    if(!blocked){
        res.setHeader('Access-Control-Allow-Origin','*');
        res.setHeader('Access-Control-Allow-Headers','authorization,content-type,x-api-key,anthropic-version,anthropic-dangerous-direct-browser-access');
        res.setHeader('Access-Control-Allow-Methods','GET,POST,OPTIONS');
    }
    if(req.method==='OPTIONS'){res.statusCode=204;res.end();return;}
    if(req.headers.authorization!==`Bearer ${key}`){
        res.statusCode=401;res.end('{"error":{"message":"Missing session key"}}');return;
    }
    let text='';for await(const chunk of req)text+=chunk;
    res.setHeader('Content-Type','application/json');
    if(req.url.includes('/models'))res.end(JSON.stringify({data:[{id:'mock'}]}));
    else res.end(JSON.stringify({choices:[{message:{content:'Browser fetch and authentication succeeded.'}}]}));
});
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
const endpoint=`http://127.0.0.1:${server.address().port}`;
const browser=await chromium.launch({headless:true});
try{
    const page=await browser.newPage();
    await page.goto('http://127.0.0.1:8080/web/');
    await page.locator('#loading').waitFor({state:'hidden',timeout:90000});
    await page.evaluate(async()=>{const m=await import('./pkg/circuitville.js');window.aiHost=new m.WebTestHost();});
    await page.evaluate(({endpoint,key})=>aiHost.ai_models('custom',endpoint+'/v1',key),{endpoint,key});
    await page.waitForFunction(()=>JSON.parse(aiHost.ai_snapshot()).models!==null);
    assert.deepEqual(await page.evaluate(()=>JSON.parse(aiHost.ai_snapshot()).models.ids),['mock']);
    await page.evaluate(({endpoint,key})=>aiHost.ai_start('custom',endpoint+'/v1',key,'Hello',1),{endpoint,key});
    await page.waitForFunction(()=>!JSON.parse(aiHost.ai_snapshot()).busy);
    let result=await page.evaluate(()=>JSON.parse(aiHost.ai_snapshot()));
    assert.ok(result.lines.some(l=>l.text==='Browser fetch and authentication succeeded.'));
    await page.evaluate(({endpoint,key})=>aiHost.ai_start('custom',endpoint+'/blocked/v1',key,'Check CORS',1),{endpoint,key});
    await page.waitForFunction(()=>!JSON.parse(aiHost.ai_snapshot()).busy);
    result=await page.evaluate(()=>JSON.parse(aiHost.ai_snapshot()));
    assert.ok(result.lines.some(l=>l.kind==='error'&&l.text.includes('CORS')));
    assert.equal(await page.evaluate(key=>JSON.stringify(localStorage).includes(key),key),false);
    console.log('Browser assistant CORS success/rejection, session-key auth, models and persistence checks passed.');
}finally{
    await browser.close();server.closeAllConnections();await new Promise(resolve=>server.close(resolve));
}
