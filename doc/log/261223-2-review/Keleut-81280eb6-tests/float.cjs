const fs=require('fs')
const bytes=fs.readFileSync(process.argv[2])
const rt=new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports
const off=rt.krt_scratch()
const tests=fs.readFileSync(0,'utf8').trim().split('\n')
const dec=new TextDecoder()
for (const line of tests) {
 const [b,s]=line.split(' ')
 const n=rt.krt_f64_show_bits(BigInt(b),off)
 const t=dec.decode(new Uint8Array(rt.memory.buffer,off,n))
 if(t!==s)throw Error([b,s,t].join(' '))
}
console.log('rt.wasm f64',tests.length,'passed')
