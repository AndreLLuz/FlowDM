const http=require('http'),fs=require('fs');
const server=http.createServer((req,res)=>{
 const slow=req.url.includes('slow');const total=slow?4*1024*1024:128*1024;
 const m=/bytes=(\d+)-(\d*)/.exec(req.headers.range||'');
 const start=m?+m[1]:0,end=m&&m[2]?Math.min(+m[2],total-1):total-1;
 fs.appendFileSync(process.argv[2]+".requests",JSON.stringify({url:req.url,range:req.headers.range||"",start,end})+"\n"); const headers={'Content-Length':end-start+1,'Content-Type':'application/octet-stream','Accept-Ranges':'bytes','ETag':'"chat-review-v1"','Content-Disposition':'attachment; filename="7z2606-x64.exe"'};
 if(m)headers['Content-Range']=`bytes ${start}-${end}/${total}`;
 res.writeHead(m?206:200,headers);
 if(!slow||end-start<65536){res.end(Buffer.alloc(end-start+1,0x46));return}
 let left=end-start+1;const timer=setInterval(()=>{const n=Math.min(left,32768);res.write(Buffer.alloc(n,0x46));left-=n;if(!left){clearInterval(timer);res.end()}},100);
 res.on('close',()=>clearInterval(timer));
});server.listen(0,'127.0.0.1',()=>fs.writeFileSync(process.argv[2],String(server.address().port)));
