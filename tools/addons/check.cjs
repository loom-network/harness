const fs = require("node:fs");
const path = require("node:path");
const {spawnSync} = require("node:child_process");

const directory=path.resolve(process.argv[2] ?? "extensions");
const compiler=process.env.HARNESS_TSC ?? require.resolve("typescript/bin/tsc");
const projects=fs.readdirSync(directory,{withFileTypes:true})
  .filter(item=>item.isDirectory() && fs.existsSync(path.join(directory,item.name,"tsconfig.json")));
for(const project of projects) {
  const target=path.join(directory,project.name);
  const result=spawnSync(process.execPath,[compiler,"-p",target,"--noEmit"],{stdio:"inherit"});
  if(result.status!==0) process.exitCode=1;
  else console.log(project.name+" passed");
}
