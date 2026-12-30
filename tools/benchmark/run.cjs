const fs=require('node:fs');
const path=require('node:path');
const { spawn }=require('node:child_process');
const { once }=require('node:events');
const { run,boot }=require('./server.cjs');
const { trial,position }=require('./workload.cjs');
const { delay,connect }=require('../integration/client.cjs');

function processStats(pid) {
  const script='while ($p = Get-Process -Id '+pid+' -ErrorAction SilentlyContinue) { '+
    '[Console]::WriteLine(("{0} {1} {2}" -f [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds(),'+
    '$p.TotalProcessorTime.TotalMilliseconds,$p.WorkingSet64)); Start-Sleep -Milliseconds 500 }';
  const child=spawn('powershell.exe',['-NoProfile','-NonInteractive','-Command',script]);
  const points=[];
  require('node:readline').createInterface({input:child.stdout}).on('line',line=>{
    const [time,cpu,bytes]=line.split(' ').map(Number);
    if(Number.isFinite(cpu) && Number.isFinite(bytes)) points.push({time,cpu,bytes});
  });
  return {child,points};
}

function tickSamples(server,offset) {
  const text=fs.readFileSync(path.join(server.dir,'console.log'),'utf8').slice(offset);
  return Array.from(text.matchAll(/World loop \| ([\d.]+) mean \/ ([\d.]+) p95/g),
    match=>({mean:Number(match[1]),p95:Number(match[2])}));
}

function percentile(values,p) {
  const sorted=values.slice().sort((a,b)=>a-b);
  return sorted[Math.ceil(sorted.length*p)-1] || 0;
}

async function sample(context,count,tag,host) {
  const {servers,proxy}=context;
  const offsets=servers.map(s=>fs.readFileSync(path.join(s.dir,'console.log'),'utf8').length);
  const stats=processStats(proxy.pid);
  const tick=()=>servers.forEach(s=>s.child.stdin.write('engine mspt\n'));
  const timer=setInterval(tick,1000);
  try {
    await delay(800);
    const result=await trial(count,tag,host);
    tick();
    await delay(600);
    const ticks=servers.map((s,i)=>tickSamples(s,offsets[i]));
    const points=stats.points;
    if(points.length<2 || ticks.some(samples=>!samples.length))throw Error('Missing telemetry');
    const first=points[0],last=points.at(-1);
    return {count,tag,host,...result,ticks,
      peakMiB:Math.max(...points.map(p=>p.bytes))/1048576,
      cpuPercent:100*(last.cpu-first.cpu)/(last.time-first.time),
      seconds:(last.time-first.time)/1000};
  } finally {
    clearInterval(timer);
    stats.child.kill();
  }
}

async function restart(context) {
  const {servers}=context;
  const results=[];
  for(const server of servers) {
    const client=connect('Rolling'+server.id,'hub.test',25600,true);
    try {
      await position(client);
      if(server.id==='hub') await position(client,'server survival');
      await delay(500);
      const start=Date.now();
      await require('../integration/fixture.cjs').stop(server);
      await boot(server);
      await delay(1200);
      const ms=await position(client,'server '+server.id);
      results.push({server:server.id,offlineSeconds:(Date.now()-start)/1000,switchMs:ms});
    } finally {client.end();}
  }
  return results;
}

async function execute(context) {
  const {mode,meta,dir,servers}=context;
  const report={meta,rows:[],restarts:[]};
  const out=path.join(dir,'results.json');
  const save=()=>fs.writeFileSync(out,JSON.stringify(report,null,2));
  const counts=process.env.BENCH_COUNTS?.split(',').map(Number)||[4,12,32,40,48,56,64];
  const repeats=Number(process.env.BENCH_REPEATS||2);
  await trial(4,'warm');
  await delay(10000);
  let index=0;
  for(const count of counts) {
    let limit=false;
    for(let r=0;r<(count<=32?repeats:1);r++){
      const row=await sample(context,count,String(index++),'hub.test');
      report.rows.push(row);
      save();
      console.log(mode,count,r,'logins',row.logins.length,'switches',row.switches.length,
        'p95',Math.round(percentile(row.switches,.95)),'ms', 'RSS',Math.round(row.peakMiB));
      limit ||= row.failedLogins+row.failedSwitches+row.disconnects>0 || percentile(row.switches,.95)>5000
        || percentile(row.logins,.95)>10000 || row.ticks.some(t=>percentile(t.map(v=>v.p95),.95)>50);
      await delay(10100);
    }
    if(limit && count>32)break;
  }
  if(process.env.BENCH_SHORT==='1')return;
  servers[1].child.stdin.write('tick rate 5\n');
  await delay(20000);
  report.rows.push(await sample(context,4,'pressure',mode==='harness'?'network.test':'hub.test'));
  servers[1].child.stdin.write('tick rate 20\n');
  await delay(10000);
  save();
  report.restarts=await restart(context);
  save();
  console.log('Completed',out);
}

run(process.argv[2],execute).catch(error=>{console.error(error);process.exitCode=1;});
