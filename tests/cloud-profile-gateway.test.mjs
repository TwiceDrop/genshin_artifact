import test from 'node:test'
import assert from 'node:assert/strict'
import { createLocalServer } from '../server/local.mjs'
import { CloudGateway } from '../server/cloud.mjs'

test('profile sync preserves an upstream upload limit when the proxy returns an HTML error page', async () => {
    const gateway = new CloudGateway({
        credentialStore: {}, sessionStore: { get: async () => ({ url: 'https://synthetic.example.test' }) },
        fetcher: async () => new Response('<html>413 Request Entity Too Large</html>', {status:413}),
    })
    const result = await gateway.handle('/v1/profiles/fixture/revisions', 'PUT', {data:{name:'合成档案'}})
    assert.equal(result.status, 413)
    assert.equal(result.data.error.code, 'BODY_TOO_LARGE')
    assert.equal(result.data.error.message, '云档案过大，请减少同步内容后重试。')
    const history = await gateway.handle('/v1/profiles/fixture/history', 'POST', {})
    assert.equal(history.data.error.message, '请求内容过大（HTTP 413）')
})

test('本机修订上传允许 64 MiB，多一字节返回 JSON 413 且不转发', async t => {
    let forwarded = 0
    const server = createLocalServer({ credentialStore: {}, cloudGateway: { handle: async () => {
        forwarded++
        return { status: 200, data: { ok: true } }
    } } })
    await new Promise(resolve => server.listen(0, '127.0.0.1', resolve))
    t.after(() => new Promise(resolve => server.close(resolve)))
    const upload = bytes => fetch('http://127.0.0.1:' + server.address().port + '/api/cloud/v1/profiles/fixture/revisions', {
        method: 'PUT', headers: { 'x-mona-local': '1', 'content-type': 'application/json' },
        body: '{"data":"' + 'x'.repeat(bytes - 11) + '"}',
    })
    const limit = 64 * 1024 * 1024
    assert.equal((await upload(limit)).status, 200)
    const rejected = await upload(limit + 1)
    assert.equal(rejected.status, 413)
    assert.deepEqual((await rejected.json()).error, { code: 'BODY_TOO_LARGE', message: '云档案过大，请减少同步内容后重试。' })
    assert.equal(forwarded, 1)
})

test('profile gateway binds each upload to its online identity and preserves large UTF-8 data and pagination', async t => {
    let saved = { id:'online',url:'https://synthetic.example.test',user:{id:'user-a'},sessionToken:'synthetic-token' }
    const calls=[]
    const cloudGateway = new CloudGateway({ credentialStore:{},sessionStore:{get:async()=>saved},fetcher:async(url,options)=>{
        calls.push({url,options});return {ok:true,status:200,json:async()=>({accepted:true})}
    } })
    const server=createLocalServer({credentialStore:{},cloudGateway})
    await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve))
    t.after(()=>new Promise(resolve=>server.close(resolve)))
    const base=`http://127.0.0.1:${server.address().port}/api/cloud`
    const headers={'x-mona-local':'1','content-type':'application/json','x-mona-cloud-url':encodeURIComponent(saved.url),'x-mona-cloud-user':'user-a'}
    const data={name:'合成档案',text:'圣遗物与多人轴🍀'.repeat(12000)}
    const response=await fetch(base+'/v1/profiles/fixture/revisions',{method:'PUT',headers,body:JSON.stringify({data})})
    assert.equal(response.status,200);assert.deepEqual(JSON.parse(calls.at(-1).options.body),{data})
    await fetch(base+'/v1/profiles/fixture/history?after=42&limit=20',{headers})
    assert.equal(calls.at(-1).url,'https://synthetic.example.test/v1/profiles/fixture/history?after=42&limit=20')
    const sent=calls.length
    saved={...saved,user:{id:'user-b'}}
    const blocked=await fetch(base+'/v1/profiles',{method:'POST',headers,body:JSON.stringify({data})})
    assert.equal(blocked.status,409);assert.equal((await blocked.json()).error.code,'CLOUD_CONTEXT_CHANGED');assert.equal(calls.length,sent)
    saved={...saved,url:'https://different.example.test',user:{id:'user-a'}}
    const moved=await fetch(base+'/v1/profiles',{method:'POST',headers,body:'{}'})
    assert.equal(moved.status,409);assert.equal(calls.length,sent)
})
